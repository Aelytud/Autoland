use std::collections::HashSet;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use autoland_core::{APPLICATIONS_SCOPE, Config};
use dashmap::DashMap;
use futures::stream::{self, StreamExt};
use kronos_auth::{AuthMethod, Principal};
use metrics::{counter, histogram};
use reqwest::Client;
use reqwest::redirect::Policy;
use thiserror::Error;
use tracing::warn;
use url::Url;

use crate::types::{
    ApplicationClaims, AuthentikApplication, AuthentikUser, CheckAccessResponse, PaginatedResponse,
};

const MAX_PAGES: u64 = 25;
const USER_PK_CACHE_TTL_SECS: u64 = 300;
const MAX_USER_PK_CACHE_ENTRIES: usize = 1024;
const MAX_CATALOG_CACHE_ENTRIES: usize = 64;
const MAX_USER_ACCESS_CACHE_ENTRIES: usize = 1024;
const MAX_ERROR_BODY_CHARS: usize = 200;

#[derive(Debug, Error)]
pub enum AuthentikError {
    #[error("missing or expired Authentik credentials: {0}")]
    MissingCredentials(String),
    #[error("Authentik denied access: {0}")]
    Forbidden(String),
    #[error("invalid Authentik configuration: {0}")]
    Configuration(String),
    #[error("Authentik HTTP request failed: {0}")]
    Http(#[from] reqwest::Error),
    #[error("Authentik API returned unexpected status {status}: {body}")]
    ApiStatus { status: u16, body: String },
    #[error("icon proxy error ({status}): {message}")]
    Icon { status: u16, message: String },
}

#[derive(Clone)]
struct CachedEntry<T> {
    value: T,
    expires_at: Instant,
}

/// Asynchronous Authentik v3 client supporting user-scoped OIDC (`applications` or `goauthentik.io/api`),
/// service-token `trusted-proxy` (`check_access`), and offline `dev` fixtures.
#[derive(Clone)]
pub struct AuthentikClient {
    http: Client,
    user_pk_cache: std::sync::Arc<DashMap<String, CachedEntry<u64>>>,
    catalog_cache: std::sync::Arc<DashMap<String, CachedEntry<Vec<AuthentikApplication>>>>,
    user_access_cache: std::sync::Arc<DashMap<String, CachedEntry<Vec<AuthentikApplication>>>>,
}

impl AuthentikClient {
    /// Constructs a hardened HTTP client without automatic cross-origin redirects.
    pub fn new(timeout_ms: u64) -> Result<Self, AuthentikError> {
        let http = Client::builder()
            .timeout(Duration::from_millis(timeout_ms.max(500)))
            .redirect(Policy::none())
            .build()?;
        Ok(Self {
            http,
            user_pk_cache: std::sync::Arc::new(DashMap::new()),
            catalog_cache: std::sync::Arc::new(DashMap::new()),
            user_access_cache: std::sync::Arc::new(DashMap::new()),
        })
    }

    /// Clears all cached user PKs, catalogs, and per-user application lists.
    pub fn clear_caches(&self) {
        self.user_pk_cache.clear();
        self.catalog_cache.clear();
        self.user_access_cache.clear();
    }

    /// Fetches all applications visible to `user` according to the active [`AuthMode`].
    pub async fn fetch_user_applications(
        &self,
        principal: &Principal,
        access_token: Option<&str>,
        cfg: &Config,
        force_refresh: bool,
    ) -> Result<Vec<AuthentikApplication>, AuthentikError> {
        match (principal.method, access_token) {
            // Development: fixture applications, no Authentik required.
            (AuthMethod::Dev, _) => Ok(build_dev_applications(cfg, principal)),
            // OIDC users must authenticate with their own Authentik access token.
            (AuthMethod::Oidc, None) => Err(AuthentikError::MissingCredentials(
                "OIDC access token is missing or expired; sign in again".to_string(),
            )),
            // OIDC login (or token-backed request): list the applications with the user's own Authentik token.
            (_, Some(token)) => {
                self.fetch_oidc_applications(principal, token, cfg, force_refresh)
                    .await
            }
            // Forward auth, local accounts, API tokens: service token + per-app check_access.
            _ => {
                self.fetch_trusted_proxy_applications(principal, cfg, force_refresh)
                    .await
            }
        }
    }

    async fn fetch_oidc_applications(
        &self,
        principal: &Principal,
        access_token: &str,
        cfg: &Config,
        force_refresh: bool,
    ) -> Result<Vec<AuthentikApplication>, AuthentikError> {
        let base = resolve_api_base(cfg)?;
        let cache_key = format!("oidc:{base}::{}", principal.subject);
        let ttl = cfg.authentik.user_access_cache_ttl_secs;
        if !force_refresh
            && ttl > 0
            && let Some(entry) = self.user_access_cache.get(&cache_key)
            && entry.expires_at > Instant::now()
        {
            return Ok(entry.value.clone());
        }

        let apps = if cfg.has_oidc_scope(APPLICATIONS_SCOPE) {
            self.fetch_claimed_apps(&base, access_token).await?
        } else {
            self.fetch_paginated_apps(&base, access_token, false)
                .await?
        };
        let filtered: Vec<AuthentikApplication> = apps
            .into_iter()
            .filter(|app| has_valid_launch_url(app.launch_url.as_deref()))
            .collect();

        if ttl > 0 {
            insert_bounded(
                &self.user_access_cache,
                cache_key,
                filtered.clone(),
                Duration::from_secs(ttl),
                MAX_USER_ACCESS_CACHE_ENTRIES,
            );
        }

        Ok(filtered)
    }

    async fn fetch_trusted_proxy_applications(
        &self,
        principal: &Principal,
        cfg: &Config,
        force_refresh: bool,
    ) -> Result<Vec<AuthentikApplication>, AuthentikError> {
        let token = cfg
            .authentik
            .api_token
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                AuthentikError::Configuration(
                    "authentik.apiToken is required in trusted-proxy mode".to_string(),
                )
            })?;
        let base = resolve_api_base(cfg)?;
        let access_key = format!("tp:{base}::{}", principal.username);
        let user_ttl = cfg.authentik.user_access_cache_ttl_secs;
        if !force_refresh
            && user_ttl > 0
            && let Some(entry) = self.user_access_cache.get(&access_key)
            && entry.expires_at > Instant::now()
        {
            return Ok(entry.value.clone());
        }

        let user_pk = self
            .resolve_user_pk(&base, token, &principal.username)
            .await?;

        let catalog_key = base.to_string();
        let catalog_ttl = cfg.authentik.catalog_cache_ttl_secs;
        let all_apps = if !force_refresh
            && catalog_ttl > 0
            && let Some(entry) = self.catalog_cache.get(&catalog_key)
            && entry.expires_at > Instant::now()
        {
            entry.value.clone()
        } else {
            let fetched = self.fetch_paginated_apps(&base, token, true).await?;
            let valid: Vec<AuthentikApplication> = fetched
                .into_iter()
                .filter(|app| has_valid_launch_url(app.launch_url.as_deref()))
                .collect();
            if catalog_ttl > 0 {
                insert_bounded(
                    &self.catalog_cache,
                    catalog_key,
                    valid.clone(),
                    Duration::from_secs(catalog_ttl),
                    MAX_CATALOG_CACHE_ENTRIES,
                );
            }
            valid
        };

        let concurrency = cfg.authentik.check_access_concurrency.max(1);
        let had_error = std::sync::Arc::new(AtomicBool::new(false));
        let results: Vec<Option<AuthentikApplication>> = stream::iter(all_apps)
            .map(|mut app| {
                let base_url = base.clone();
                let auth_token = token.to_string();
                let client = self.http.clone();
                let principal_clone = principal.clone();
                let had_error_flag = std::sync::Arc::clone(&had_error);
                async move {
                    match check_app_access(&client, &base_url, &auth_token, &app.slug, user_pk)
                        .await
                    {
                        Ok(true) => {
                            expand_app_placeholders(&mut app, &principal_clone);
                            Some(app)
                        }
                        Ok(false) => None,
                        Err(err) => {
                            had_error_flag.store(true, Ordering::Relaxed);
                            warn!(slug = %app.slug, error = %err, "check_access failed; hiding application fail-closed");
                            None
                        }
                    }
                }
            })
            .buffer_unordered(concurrency)
            .collect()
            .await;

        let allowed: Vec<AuthentikApplication> = results.into_iter().flatten().collect();

        if user_ttl > 0 && !had_error.load(Ordering::Relaxed) {
            insert_bounded(
                &self.user_access_cache,
                access_key,
                allowed.clone(),
                Duration::from_secs(user_ttl),
                MAX_USER_ACCESS_CACHE_ENTRIES,
            );
        }

        Ok(allowed)
    }

    async fn resolve_user_pk(
        &self,
        base: &Url,
        token: &str,
        username: &str,
    ) -> Result<u64, AuthentikError> {
        let cache_key = format!("{base}::{username}");
        if let Some(entry) = self.user_pk_cache.get(&cache_key)
            && entry.expires_at > Instant::now()
        {
            return Ok(entry.value);
        }

        let mut url = base
            .join("api/v3/core/users/")
            .map_err(|e| AuthentikError::Configuration(e.to_string()))?;
        url.query_pairs_mut().append_pair("username", username);

        let started = Instant::now();
        let resp = self.http.get(url).bearer_auth(token).send().await?;
        let status = resp.status();
        counter!("autoland_authentik_requests_total", "endpoint" => "users", "status" => status.as_u16().to_string()).increment(1);
        histogram!("autoland_authentik_request_duration_seconds", "endpoint" => "users")
            .record(started.elapsed().as_secs_f64());
        if !status.is_success() {
            let raw_body = resp.text().await.unwrap_or_default();
            warn!(status = status.as_u16(), body = %raw_body, "Authentik users lookup failed");
            return Err(AuthentikError::ApiStatus {
                status: status.as_u16(),
                body: truncate_error_body(&raw_body),
            });
        }

        let page: PaginatedResponse<AuthentikUser> = resp.json().await?;
        let user = page
            .results
            .into_iter()
            .find(|u| u.username == username)
            .ok_or_else(|| {
                AuthentikError::Forbidden(format!("Authentik user '{username}' not found"))
            })?;

        insert_bounded(
            &self.user_pk_cache,
            cache_key,
            user.pk,
            Duration::from_secs(USER_PK_CACHE_TTL_SECS),
            MAX_USER_PK_CACHE_ENTRIES,
        );
        Ok(user.pk)
    }

    /// Reads the `applications` claim of userinfo. The token needs no access to the Authentik API.
    async fn fetch_claimed_apps(
        &self,
        base: &Url,
        access_token: &str,
    ) -> Result<Vec<AuthentikApplication>, AuthentikError> {
        let url = base
            .join("application/o/userinfo/")
            .map_err(|e| AuthentikError::Configuration(e.to_string()))?;
        let started = Instant::now();
        let resp = self.http.get(url).bearer_auth(access_token).send().await?;
        let status = resp.status();
        counter!("autoland_authentik_requests_total", "endpoint" => "userinfo", "status" => status.as_u16().to_string()).increment(1);
        histogram!("autoland_authentik_request_duration_seconds", "endpoint" => "userinfo")
            .record(started.elapsed().as_secs_f64());
        if !status.is_success() {
            let raw_body = resp.text().await.unwrap_or_default();
            warn!(status = status.as_u16(), body = %raw_body, "Authentik userinfo request failed");
            return Err(match status.as_u16() {
                401 => AuthentikError::MissingCredentials(
                    "Authentik credentials expired or invalid".to_string(),
                ),
                403 => AuthentikError::Forbidden(
                    "Authentik denied access to the application catalog".to_string(),
                ),
                code => AuthentikError::ApiStatus {
                    status: code,
                    body: truncate_error_body(&raw_body),
                },
            });
        }
        let claims: ApplicationClaims = resp.json().await?;
        // Without the claim the login is older than the scope: a new one brings it.
        claims.applications.ok_or_else(|| {
            AuthentikError::MissingCredentials(
                "the login does not carry the application list; sign in again".to_string(),
            )
        })
    }

    async fn fetch_paginated_apps(
        &self,
        base: &Url,
        bearer_token: &str,
        superuser_full_list: bool,
    ) -> Result<Vec<AuthentikApplication>, AuthentikError> {
        let mut all = Vec::new();
        let mut page = 1_u64;
        let mut truncated_at_page = None;

        for step in 0..MAX_PAGES {
            let mut url = base
                .join("api/v3/core/applications/")
                .map_err(|e| AuthentikError::Configuration(e.to_string()))?;
            {
                let mut pairs = url.query_pairs_mut();
                pairs.append_pair("only_with_launch_url", "true");
                pairs.append_pair("page_size", "100");
                pairs.append_pair("page", &page.to_string());
                if superuser_full_list {
                    pairs.append_pair("superuser_full_list", "true");
                }
            }

            let started = Instant::now();
            let resp = self.http.get(url).bearer_auth(bearer_token).send().await?;
            let status = resp.status();
            counter!("autoland_authentik_requests_total", "endpoint" => "applications", "status" => status.as_u16().to_string()).increment(1);
            histogram!("autoland_authentik_request_duration_seconds", "endpoint" => "applications")
                .record(started.elapsed().as_secs_f64());
            if status.as_u16() == 401 {
                let raw_body = resp.text().await.unwrap_or_default();
                warn!(status = 401, body = %raw_body, "Authentik rejected credentials");
                if superuser_full_list {
                    return Err(AuthentikError::ApiStatus {
                        status: 401,
                        body: truncate_error_body(&raw_body),
                    });
                }
                return Err(AuthentikError::MissingCredentials(
                    "Authentik credentials expired or invalid".to_string(),
                ));
            }
            if status.as_u16() == 403 {
                let raw_body = resp.text().await.unwrap_or_default();
                warn!(status = 403, body = %raw_body, "Authentik denied catalog access");
                return Err(AuthentikError::Forbidden(
                    "Authentik denied access to the application catalog".to_string(),
                ));
            }
            if !status.is_success() {
                let raw_body = resp.text().await.unwrap_or_default();
                warn!(status = status.as_u16(), body = %raw_body, "Authentik applications request failed");
                return Err(AuthentikError::ApiStatus {
                    status: status.as_u16(),
                    body: truncate_error_body(&raw_body),
                });
            }

            let parsed: PaginatedResponse<AuthentikApplication> = resp.json().await?;
            all.extend(parsed.results);

            match parsed.pagination.and_then(|p| p.next) {
                Some(next_page) if next_page > page => {
                    if step + 1 == MAX_PAGES {
                        truncated_at_page = Some(next_page);
                        break;
                    }
                    page = next_page;
                }
                _ => break,
            }
        }

        if let Some(next_page) = truncated_at_page {
            warn!(
                max_pages = MAX_PAGES,
                next_page, "Authentik application catalog exceeded MAX_PAGES; results truncated"
            );
        }

        Ok(all)
    }
}

async fn check_app_access(
    client: &Client,
    base: &Url,
    token: &str,
    slug: &str,
    user_pk: u64,
) -> Result<bool, AuthentikError> {
    let encoded_slug = percent_encode_path_segment(slug);
    let mut url = base
        .join(&format!(
            "api/v3/core/applications/{encoded_slug}/check_access/"
        ))
        .map_err(|e| AuthentikError::Configuration(e.to_string()))?;
    url.query_pairs_mut()
        .append_pair("for_user", &user_pk.to_string());

    let started = Instant::now();
    let resp = client.get(url).bearer_auth(token).send().await?;
    let status = resp.status();
    counter!("autoland_authentik_requests_total", "endpoint" => "check_access", "status" => status.as_u16().to_string()).increment(1);
    histogram!("autoland_authentik_request_duration_seconds", "endpoint" => "check_access")
        .record(started.elapsed().as_secs_f64());
    if status.as_u16() == 403 || status.as_u16() == 404 {
        return Ok(false);
    }
    if !status.is_success() {
        let raw_body = resp.text().await.unwrap_or_default();
        warn!(status = status.as_u16(), slug = %slug, body = %raw_body, "Authentik check_access request failed");
        return Err(AuthentikError::ApiStatus {
            status: status.as_u16(),
            body: truncate_error_body(&raw_body),
        });
    }

    let check: CheckAccessResponse = resp.json().await?;
    Ok(check.passing)
}

pub(crate) fn percent_encode_path_segment(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(*byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

fn truncate_error_body(raw: &str) -> String {
    let mut chars = raw.chars();
    let truncated: String = chars.by_ref().take(MAX_ERROR_BODY_CHARS).collect();
    if chars.next().is_some() {
        format!("{truncated}...")
    } else {
        truncated
    }
}

fn insert_bounded<T: Clone>(
    cache: &DashMap<String, CachedEntry<T>>,
    key: String,
    value: T,
    ttl: Duration,
    max_entries: usize,
) {
    let now = Instant::now();
    if !cache.contains_key(&key) && cache.len() >= max_entries {
        cache.retain(|_, v| v.expires_at > now);
        while cache.len() >= max_entries {
            let oldest = cache
                .iter()
                .min_by_key(|entry| entry.value().expires_at)
                .map(|entry| entry.key().clone());
            if let Some(evict_key) = oldest {
                cache.remove(&evict_key);
            } else {
                break;
            }
        }
    }
    cache.insert(
        key,
        CachedEntry {
            value,
            expires_at: now + ttl,
        },
    );
}

/// Resolves the Authentik base URL (preferring `internalUrl`, falling back to `publicUrl`).
pub fn resolve_api_base(cfg: &Config) -> Result<Url, AuthentikError> {
    let raw = if !cfg.authentik.internal_url.trim().is_empty() {
        cfg.authentik.internal_url.trim()
    } else if !cfg.authentik.public_url.trim().is_empty() {
        cfg.authentik.public_url.trim()
    } else {
        return Err(AuthentikError::Configuration(
            "authentik.internalUrl or authentik.publicUrl must be set".to_string(),
        ));
    };
    let normalized = if raw.ends_with('/') {
        raw.to_string()
    } else {
        format!("{raw}/")
    };
    Url::parse(&normalized).map_err(|e| AuthentikError::Configuration(e.to_string()))
}

fn has_valid_launch_url(raw: Option<&str>) -> bool {
    let Some(url) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return false;
    };
    url.starts_with("https://")
        || url.starts_with("http://")
        || (url.starts_with('/') && !url.starts_with("//"))
}

fn expand_app_placeholders(app: &mut AuthentikApplication, principal: &Principal) {
    let email = principal.email.as_deref().unwrap_or("");
    if let Some(ref mut url) = app.launch_url {
        if url.contains("%(username)s") || url.contains("%(email)s") {
            app.has_user_placeholder = true;
        }
        *url = url
            .replace("%(username)s", &principal.username)
            .replace("%(email)s", email);
    }
    if let Some(ref mut icon) = app.meta_icon {
        *icon = icon
            .replace("%(username)s", &principal.username)
            .replace("%(email)s", email);
    }
}

/// Builds fixture applications for `auth.dev` users (`authentik.dev_apps`).
#[must_use]
pub fn build_dev_applications(cfg: &Config, principal: &Principal) -> Vec<AuthentikApplication> {
    if cfg.authentik.dev_apps.is_empty() {
        return Vec::new();
    }
    let allowed_groups: HashSet<&str> = principal.groups.iter().map(String::as_str).collect();
    cfg.authentik
        .dev_apps
        .iter()
        .filter(|f| {
            f.allowed_groups.is_empty()
                || principal.is_admin()
                || f.allowed_groups
                    .iter()
                    .any(|g| allowed_groups.contains(g.as_str()))
        })
        .map(|f| AuthentikApplication {
            pk: f.slug.clone(),
            name: f.name.clone(),
            slug: f.slug.clone(),
            group: f.group.clone(),
            launch_url: Some(f.launch_url.clone()),
            open_in_new_tab: Some(f.open_in_new_tab),
            meta_icon: f.icon.clone(),
            meta_description: f.description.clone().unwrap_or_default(),
            meta_publisher: f.publisher.clone().unwrap_or_default(),
            has_user_placeholder: false,
        })
        .collect()
}
