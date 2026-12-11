use std::sync::Arc;
use std::time::{Duration, Instant};

use autoland_core::{Config, ConfigStore};
use autoland_health::ssrf::{SsrfPolicy, SsrfSafeResolver, validate_url_literal_ip};
use dashmap::DashMap;
use futures::StreamExt;
use reqwest::Client;
use reqwest::header::CONTENT_TYPE;
use reqwest::redirect::Policy;
use tracing::warn;
use url::Url;

use crate::client::AuthentikError;

/// Validated image asset fetched and cached by [`IconProxy`].
#[derive(Debug, Clone)]
pub struct IconAsset {
    pub bytes: Vec<u8>,
    pub content_type: String,
    pub is_svg: bool,
}

#[derive(Clone)]
struct CachedIcon {
    asset: IconAsset,
    expires_at: Instant,
    inserted_at: Instant,
}

/// Hardened reverse proxy & cache for Authentik application icons (`meta_icon`).
#[derive(Clone)]
pub struct IconProxy {
    authentik_http: Client,
    external_http: Client,
    cache: Arc<DashMap<String, CachedIcon>>,
}

impl IconProxy {
    pub fn new(timeout_ms: u64, config_store: ConfigStore) -> Result<Self, AuthentikError> {
        let timeout = Duration::from_millis(timeout_ms.max(500));
        let redirect_store = config_store.clone();
        let authentik_redirect = Policy::custom(move |attempt| {
            if attempt.previous().len() >= 3 {
                return attempt.stop();
            }
            let cfg = redirect_store.get();
            if matches_authentik_origin(attempt.url(), &cfg) {
                attempt.follow()
            } else {
                attempt.error("authentik icon redirect left configured Authentik origins")
            }
        });
        let authentik_http = Client::builder()
            .timeout(timeout)
            .redirect(authentik_redirect)
            .build()?;

        let resolver = Arc::new(SsrfSafeResolver::new(config_store));
        let external_http = Client::builder()
            .timeout(timeout)
            .redirect(Policy::none())
            .dns_resolver(resolver)
            .build()?;

        Ok(Self {
            authentik_http,
            external_http,
            cache: Arc::new(DashMap::new()),
        })
    }

    /// Clears all cached icon assets.
    pub fn clear_cache(&self) {
        self.cache.clear();
    }

    /// Returns a fresh cached icon asset if `raw_icon` is permitted and cached, without hitting upstream.
    #[must_use]
    pub fn get_cached(&self, raw_icon: &str, theme: &str, cfg: &Config) -> Option<IconAsset> {
        let proxy_cfg = &cfg.authentik.icon_proxy;
        if !proxy_cfg.enabled || proxy_cfg.cache_ttl_secs == 0 {
            return None;
        }
        let clean_theme = normalize_theme(theme);
        let resolved_url = resolve_icon_url(raw_icon, clean_theme, cfg).ok()?;
        if !is_allowed_icon_origin(&resolved_url, cfg) {
            return None;
        }
        let cache_key = resolved_url.to_string();
        self.cache
            .get(&cache_key)
            .filter(|entry| entry.expires_at > Instant::now())
            .map(|entry| entry.asset.clone())
    }

    /// Fetches, validates, caches, and returns an icon asset for `raw_icon`.
    pub async fn fetch_icon(
        &self,
        raw_icon: &str,
        theme: &str,
        cfg: &Config,
    ) -> Result<IconAsset, AuthentikError> {
        let proxy_cfg = &cfg.authentik.icon_proxy;
        if !proxy_cfg.enabled {
            return Err(AuthentikError::Icon {
                status: 404,
                message: "icon proxy is disabled".to_string(),
            });
        }

        let clean_theme = normalize_theme(theme);
        let resolved_url = resolve_icon_url(raw_icon, clean_theme, cfg)?;

        if !is_allowed_icon_origin(&resolved_url, cfg) {
            return Err(AuthentikError::Icon {
                status: 403,
                message: format!(
                    "icon host '{}' is not permitted by iconProxy policy",
                    resolved_url.host_str().unwrap_or_default()
                ),
            });
        }

        let is_authentik_origin = matches_authentik_origin(&resolved_url, cfg);
        // Enforce SSRF policy for external icon hosts (outside configured Authentik origins)
        if !is_authentik_origin {
            let policy =
                SsrfPolicy::from_config(&cfg.health.ssrf).map_err(|e| AuthentikError::Icon {
                    status: 500,
                    message: format!("invalid SSRF configuration: {e}"),
                })?;
            validate_url_literal_ip(&resolved_url, &policy).map_err(|e| {
                warn!(url = %resolved_url, error = %e, "blocked icon URL by SSRF literal policy");
                AuthentikError::Icon {
                    status: 403,
                    message: "icon blocked by SSRF policy".to_string(),
                }
            })?;
        }

        let cache_key = resolved_url.to_string();
        if proxy_cfg.cache_ttl_secs > 0
            && let Some(entry) = self.cache.get(&cache_key)
            && entry.expires_at > Instant::now()
        {
            return Ok(entry.asset.clone());
        }

        let client = if is_authentik_origin {
            &self.authentik_http
        } else {
            &self.external_http
        };

        let resp = client.get(resolved_url).send().await.map_err(|e| {
            let msg = e.to_string();
            let ssrf_blocked =
                msg.contains("SSRF") || msg.contains("blocked") || msg.contains("DnsLookup");
            warn!(error = %e, ssrf_blocked, "failed to fetch upstream icon");
            if ssrf_blocked && !is_authentik_origin {
                AuthentikError::Icon {
                    status: 403,
                    message: "icon blocked by SSRF policy".to_string(),
                }
            } else {
                AuthentikError::Icon {
                    status: 502,
                    message: "failed to fetch upstream icon".to_string(),
                }
            }
        })?;

        if !resp.status().is_success() {
            return Err(AuthentikError::Icon {
                status: 502,
                message: format!("upstream icon returned HTTP {}", resp.status().as_u16()),
            });
        }

        let content_type = resp
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map_or_default(|ct| {
                ct.split(';')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_ascii_lowercase()
            });

        if !is_allowed_image_mime(&content_type) {
            return Err(AuthentikError::Icon {
                status: 415,
                message: format!("unsupported icon MIME type '{content_type}'"),
            });
        }

        if let Some(len) = resp.content_length()
            && usize::try_from(len).map_or(true, |len| len > proxy_cfg.max_size_bytes)
        {
            return Err(AuthentikError::Icon {
                status: 413,
                message: format!(
                    "upstream icon exceeds {} bytes limit",
                    proxy_cfg.max_size_bytes
                ),
            });
        }

        let mut body_stream = resp.bytes_stream();
        let mut bytes = Vec::with_capacity(proxy_cfg.max_size_bytes.min(65_536));
        while let Some(chunk_res) = body_stream.next().await {
            let chunk = chunk_res.map_err(|e| AuthentikError::Icon {
                status: 502,
                message: format!("failed reading icon body: {e}"),
            })?;
            if bytes.len().saturating_add(chunk.len()) > proxy_cfg.max_size_bytes {
                return Err(AuthentikError::Icon {
                    status: 413,
                    message: format!(
                        "upstream icon exceeds {} bytes limit",
                        proxy_cfg.max_size_bytes
                    ),
                });
            }
            bytes.extend_from_slice(&chunk);
        }

        let asset = IconAsset {
            bytes,
            is_svg: content_type == "image/svg+xml",
            content_type,
        };

        if proxy_cfg.cache_ttl_secs > 0 && proxy_cfg.max_cache_entries > 0 {
            self.evict_if_needed(proxy_cfg.max_cache_entries);
            self.cache.insert(
                cache_key,
                CachedIcon {
                    asset: asset.clone(),
                    expires_at: Instant::now() + Duration::from_secs(proxy_cfg.cache_ttl_secs),
                    inserted_at: Instant::now(),
                },
            );
        }

        Ok(asset)
    }

    fn evict_if_needed(&self, max_entries: usize) {
        let now = Instant::now();
        self.cache.retain(|_, v| v.expires_at > now);
        while self.cache.len() >= max_entries {
            let oldest_key = self
                .cache
                .iter()
                .min_by_key(|entry| entry.value().inserted_at)
                .map(|entry| entry.key().clone());
            if let Some(key) = oldest_key {
                self.cache.remove(&key);
            } else {
                break;
            }
        }
    }
}

fn normalize_theme(theme: &str) -> &'static str {
    match theme.trim().to_ascii_lowercase().as_str() {
        "light" => "light",
        _ => "dark",
    }
}

/// Resolves relative `/media/...` paths against Authentik, rewrites `public_url` -> `internal_url`,
/// and substitutes `%(theme)s`.
pub fn resolve_icon_url(raw: &str, theme: &str, cfg: &Config) -> Result<Url, AuthentikError> {
    let substituted = raw.trim().replace("%(theme)s", theme);
    if substituted.starts_with("http://") || substituted.starts_with("https://") {
        let mut parsed = Url::parse(&substituted).map_err(|e| AuthentikError::Icon {
            status: 400,
            message: format!("invalid icon URL: {e}"),
        })?;
        rewrite_public_to_internal(&mut parsed, cfg);
        return Ok(parsed);
    }

    let base_raw = if !cfg.authentik.internal_url.trim().is_empty() {
        cfg.authentik.internal_url.trim()
    } else if !cfg.authentik.public_url.trim().is_empty() {
        cfg.authentik.public_url.trim()
    } else {
        return Err(AuthentikError::Icon {
            status: 404,
            message: "cannot resolve relative icon path without authentik URL".to_string(),
        });
    };

    let base_norm = if base_raw.ends_with('/') {
        base_raw.to_string()
    } else {
        format!("{base_raw}/")
    };
    let base = Url::parse(&base_norm).map_err(|e| AuthentikError::Icon {
        status: 500,
        message: format!("invalid authentik base URL: {e}"),
    })?;
    base.join(substituted.trim_start_matches('/'))
        .map_err(|e| AuthentikError::Icon {
            status: 400,
            message: format!("failed to resolve relative icon path: {e}"),
        })
}

fn rewrite_public_to_internal(url: &mut Url, cfg: &Config) {
    let public_raw = cfg.authentik.public_url.trim();
    let internal_raw = cfg.authentik.internal_url.trim();
    if public_raw.is_empty() || internal_raw.is_empty() {
        return;
    }
    let (Ok(public_base), Ok(internal_base)) = (Url::parse(public_raw), Url::parse(internal_raw))
    else {
        return;
    };
    if !same_origin(url, &public_base) {
        return;
    }
    let Some(internal_host) = internal_base.host_str() else {
        return;
    };
    let _ = url.set_scheme(internal_base.scheme());
    let _ = url.set_host(Some(internal_host));
    let _ = url.set_port(internal_base.port());
}

fn same_origin(a: &Url, b: &Url) -> bool {
    let (Some(ha), Some(hb)) = (a.host_str(), b.host_str()) else {
        return false;
    };
    a.scheme() == b.scheme()
        && ha.eq_ignore_ascii_case(hb)
        && a.port_or_known_default() == b.port_or_known_default()
}

fn matches_authentik_origin(target: &Url, cfg: &Config) -> bool {
    let Some(target_host) = target.host_str().map(str::to_ascii_lowercase) else {
        return false;
    };
    let target_port = target.port_or_known_default();

    for allowed in [
        cfg.authentik.internal_url.as_str(),
        cfg.authentik.public_url.as_str(),
    ] {
        let trimmed = allowed.trim();
        if !trimmed.is_empty()
            && let Ok(base) = Url::parse(trimmed)
            && base.scheme() == target.scheme()
            && base
                .host_str()
                .is_some_and(|h| h.eq_ignore_ascii_case(&target_host))
            && base.port_or_known_default() == target_port
        {
            return true;
        }
    }
    false
}

fn is_allowed_icon_origin(target: &Url, cfg: &Config) -> bool {
    if !matches!(target.scheme(), "http" | "https") || !target.has_host() {
        return false;
    }
    if cfg.authentik.icon_proxy.allow_external_hosts || matches_authentik_origin(target, cfg) {
        return true;
    }

    let Some(target_host) = target.host_str().map(str::to_ascii_lowercase) else {
        return false;
    };
    cfg.authentik
        .icon_proxy
        .allowed_hosts
        .iter()
        .any(|h| h.trim().eq_ignore_ascii_case(&target_host))
}

fn is_allowed_image_mime(mime: &str) -> bool {
    matches!(
        mime,
        "image/png"
            | "image/jpeg"
            | "image/webp"
            | "image/svg+xml"
            | "image/x-icon"
            | "image/vnd.microsoft.icon"
            | "image/avif"
            | "image/gif"
    )
}
