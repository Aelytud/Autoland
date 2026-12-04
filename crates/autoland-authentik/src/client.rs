use std::collections::HashSet;
use std::time::{Duration, Instant};

use autoland_auth::{AuthenticatedUser, Principal};
use autoland_config::{AppConfig, AuthMode};
use dashmap::DashMap;
use futures::stream::{self, StreamExt};
use metrics::{counter, histogram};
use reqwest::Client;
use reqwest::redirect::Policy;
use thiserror::Error;
use tracing::warn;
use url::Url;

use crate::types::{AuthentikApplication, AuthentikUser, CheckAccessResponse, PaginatedResponse};

const MAX_PAGES: u64 = 25;
const USER_PK_CACHE_TTL_SECS: u64 = 300;

#[derive(Debug, Error)]
pub enum AuthentikError {
    #[error("missing or expired Authentik credentials: {0}")]
    MissingCredentials(String),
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

/// Asynchronous Authentik v3 client supporting user-scoped OIDC (`goauthentik.io/api`),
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

    /// Fetches all applications visible to `user` according to the active [`AuthMode`].
    pub async fn fetch_user_applications(
        &self,
        user: &AuthenticatedUser,
        cfg: &AppConfig,
        force_refresh: bool,
    ) -> Result<Vec<AuthentikApplication>, AuthentikError> {
        match user.auth_mode {
            AuthMode::Dev => Ok(build_dev_applications(cfg, &user.principal)),
            AuthMode::Oidc => {
                let tokens = user.oidc_tokens.as_ref().ok_or_else(|| {
                    AuthentikError::MissingCredentials(
                        "OIDC access token missing from session".to_string(),
                    )
                })?;
                self.fetch_oidc_applications(
                    &user.principal,
                    &tokens.access_token,
                    cfg,
                    force_refresh,
                )
                .await
            }
            AuthMode::TrustedProxy => {
                self.fetch_trusted_proxy_applications(&user.principal, cfg, force_refresh)
                    .await
            }
        }
    }

    async fn fetch_oidc_applications(
        &self,
        principal: &Principal,
        access_token: &str,
        cfg: &AppConfig,
        force_refresh: bool,
    ) -> Result<Vec<AuthentikApplication>, AuthentikError> {
        let cache_key = format!("oidc:{}", principal.uid);
        let ttl = cfg.authentik.user_access_cache_ttl_secs;
        if !force_refresh
            && ttl > 0
            && let Some(entry) = self.user_access_cache.get(&cache_key)
            && entry.expires_at > Instant::now()
        {
            return Ok(entry.value.clone());
        }

        let base = resolve_api_base(cfg)?;
        let apps = self
            .fetch_paginated_apps(&base, access_token, false)
            .await?;
        let filtered: Vec<AuthentikApplication> = apps
            .into_iter()
            .filter(|app| has_valid_launch_url(app.launch_url.as_deref()))
            .collect();

        if ttl > 0 {
            self.user_access_cache.insert(
                cache_key,
                CachedEntry {
                    value: filtered.clone(),
                    expires_at: Instant::now() + Duration::from_secs(ttl),
                },
            );
        }

        Ok(filtered)
    }

    async fn fetch_trusted_proxy_applications(
        &self,
        principal: &Principal,
        cfg: &AppConfig,
        force_refresh: bool,
    ) -> Result<Vec<AuthentikApplication>, AuthentikError> {
        let access_key = format!("tp:{}", principal.username);
        let user_ttl = cfg.authentik.user_access_cache_ttl_secs;
        if !force_refresh
            && user_ttl > 0
            && let Some(entry) = self.user_access_cache.get(&access_key)
            && entry.expires_at > Instant::now()
        {
            return Ok(entry.value.clone());
        }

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
                self.catalog_cache.insert(
                    catalog_key,
                    CachedEntry {
                        value: valid.clone(),
                        expires_at: Instant::now() + Duration::from_secs(catalog_ttl),
                    },
                );
            }
            valid
        };

        let concurrency = cfg.authentik.check_access_concurrency.max(1);
        let results: Vec<Option<AuthentikApplication>> = stream::iter(all_apps)
            .map(|mut app| {
                let base_url = base.clone();
                let auth_token = token.to_string();
                let client = self.http.clone();
                let principal_clone = principal.clone();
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

        if user_ttl > 0 {
            self.user_access_cache.insert(
                access_key,
                CachedEntry {
                    value: allowed.clone(),
                    expires_at: Instant::now() + Duration::from_secs(user_ttl),
                },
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
            let body = resp.text().await.unwrap_or_default();
            return Err(AuthentikError::ApiStatus {
                status: status.as_u16(),
                body,
            });
        }

        let page: PaginatedResponse<AuthentikUser> = resp.json().await?;
        let user = page
            .results
            .into_iter()
            .find(|u| u.username == username)
            .ok_or_else(|| {
                AuthentikError::MissingCredentials(format!("Authentik user '{username}' not found"))
            })?;

        self.user_pk_cache.insert(
            cache_key,
            CachedEntry {
                value: user.pk,
                expires_at: Instant::now() + Duration::from_secs(USER_PK_CACHE_TTL_SECS),
            },
        );
        Ok(user.pk)
    }

    async fn fetch_paginated_apps(
        &self,
        base: &Url,
        bearer_token: &str,
        superuser_full_list: bool,
    ) -> Result<Vec<AuthentikApplication>, AuthentikError> {
        let mut all = Vec::new();
        let mut page = 1_u64;

        for _ in 0..MAX_PAGES {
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
            if status.as_u16() == 401 || status.as_u16() == 403 {
                let body = resp.text().await.unwrap_or_default();
                return Err(AuthentikError::MissingCredentials(format!(
                    "Authentik rejected credentials ({status}): {body}"
                )));
            }
            if !status.is_success() {
                let body = resp.text().await.unwrap_or_default();
                return Err(AuthentikError::ApiStatus {
                    status: status.as_u16(),
                    body,
                });
            }

            let parsed: PaginatedResponse<AuthentikApplication> = resp.json().await?;
            all.extend(parsed.results);

            match parsed.pagination.and_then(|p| p.next) {
                Some(next_page) if next_page > page => {
                    page = next_page;
                }
                _ => break,
            }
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
    let encoded_slug: String = url::form_urlencoded::byte_serialize(slug.as_bytes()).collect();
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
        let body = resp.text().await.unwrap_or_default();
        return Err(AuthentikError::ApiStatus {
            status: status.as_u16(),
            body,
        });
    }

    let check: CheckAccessResponse = resp.json().await?;
    Ok(check.passing)
}

/// Resolves the Authentik base URL (preferring `internalUrl`, falling back to `publicUrl`).
pub fn resolve_api_base(cfg: &AppConfig) -> Result<Url, AuthentikError> {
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
    url.starts_with("https://") || url.starts_with("http://") || url.starts_with('/')
}

fn expand_app_placeholders(app: &mut AuthentikApplication, principal: &Principal) {
    let email = principal.email.as_deref().unwrap_or("");
    if let Some(ref mut url) = app.launch_url {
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

/// Builds fixture applications for `auth.mode = dev`.
#[must_use]
pub fn build_dev_applications(cfg: &AppConfig, principal: &Principal) -> Vec<AuthentikApplication> {
    if !cfg.auth.dev.dev_apps.is_empty() {
        let allowed_groups: HashSet<&str> = principal.groups.iter().map(String::as_str).collect();
        return cfg
            .auth
            .dev
            .dev_apps
            .iter()
            .filter(|f| {
                f.allowed_groups.is_empty()
                    || principal.is_admin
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
                open_in_new_tab: f.open_in_new_tab,
                meta_icon: f.icon.clone(),
                meta_description: f.description.clone().unwrap_or_default(),
                meta_publisher: f.publisher.clone().unwrap_or_default(),
            })
            .collect();
    }

    default_dev_apps()
}

fn default_dev_apps() -> Vec<AuthentikApplication> {
    vec![
        AuthentikApplication {
            pk: "dev-keto".to_string(),
            name: "Keto Workspaces".to_string(),
            slug: "keto".to_string(),
            group: "Platform".to_string(),
            launch_url: Some("https://keto.homelab.local".to_string()),
            open_in_new_tab: true,
            meta_icon: Some("i-lucide-monitor-play".to_string()),
            meta_description: "Kubernetes-native Linux desktop & app streaming via Selkies 2.x"
                .to_string(),
            meta_publisher: "Aelytud".to_string(),
        },
        AuthentikApplication {
            pk: "dev-authentik".to_string(),
            name: "Authentik".to_string(),
            slug: "authentik".to_string(),
            group: "Platform".to_string(),
            launch_url: Some("https://auth.homelab.local".to_string()),
            open_in_new_tab: true,
            meta_icon: Some("i-lucide-shield-check".to_string()),
            meta_description: "Identity provider, SSO policies, and directory management"
                .to_string(),
            meta_publisher: "Authentik Security".to_string(),
        },
        AuthentikApplication {
            pk: "dev-forgejo".to_string(),
            name: "Forgejo".to_string(),
            slug: "forgejo".to_string(),
            group: "Productivity".to_string(),
            launch_url: Some("https://git.homelab.local".to_string()),
            open_in_new_tab: true,
            meta_icon: Some("i-lucide-git-branch".to_string()),
            meta_description: "Self-hosted Git repositories, pull requests, and CI runners"
                .to_string(),
            meta_publisher: "Forgejo".to_string(),
        },
        AuthentikApplication {
            pk: "dev-seafile".to_string(),
            name: "Seafile".to_string(),
            slug: "seafile".to_string(),
            group: "Productivity".to_string(),
            launch_url: Some("https://files.homelab.local".to_string()),
            open_in_new_tab: true,
            meta_icon: Some("i-lucide-hard-drive".to_string()),
            meta_description: "Encrypted cloud file sync and document library".to_string(),
            meta_publisher: "Seafile".to_string(),
        },
        AuthentikApplication {
            pk: "dev-immich".to_string(),
            name: "Immich".to_string(),
            slug: "immich".to_string(),
            group: "Media".to_string(),
            launch_url: Some("https://photos.homelab.local".to_string()),
            open_in_new_tab: true,
            meta_icon: Some("i-lucide-images".to_string()),
            meta_description: "High-performance self-hosted photo and video library".to_string(),
            meta_publisher: "Immich".to_string(),
        },
        AuthentikApplication {
            pk: "dev-grafana".to_string(),
            name: "Grafana".to_string(),
            slug: "grafana".to_string(),
            group: "Infrastructure".to_string(),
            launch_url: Some("https://grafana.homelab.local".to_string()),
            open_in_new_tab: true,
            meta_icon: Some("i-lucide-activity".to_string()),
            meta_description: "Cluster metrics, logs, and Prometheus alerting dashboards"
                .to_string(),
            meta_publisher: "Grafana Labs".to_string(),
        },
    ]
}
