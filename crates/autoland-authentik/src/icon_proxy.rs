use std::sync::Arc;
use std::time::{Duration, Instant};

use autoland_config::AppConfig;
use autoland_health::ssrf::{SsrfPolicy, validate_ip, validate_url_literal_ip};
use dashmap::DashMap;
use futures::StreamExt;
use reqwest::Client;
use reqwest::header::CONTENT_TYPE;
use reqwest::redirect::Policy;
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
    http: Client,
    cache: Arc<DashMap<String, CachedIcon>>,
}

impl IconProxy {
    pub fn new(timeout_ms: u64) -> Result<Self, AuthentikError> {
        let http = Client::builder()
            .timeout(Duration::from_millis(timeout_ms.max(500)))
            .redirect(Policy::none())
            .build()?;
        Ok(Self {
            http,
            cache: Arc::new(DashMap::new()),
        })
    }

    /// Fetches, validates, caches, and returns an icon asset for `raw_icon`.
    pub async fn fetch_icon(
        &self,
        raw_icon: &str,
        theme: &str,
        cfg: &AppConfig,
    ) -> Result<IconAsset, AuthentikError> {
        let proxy_cfg = &cfg.authentik.icon_proxy;
        if !proxy_cfg.enabled {
            return Err(AuthentikError::Icon {
                status: 404,
                message: "icon proxy is disabled".to_string(),
            });
        }

        let clean_theme = match theme.trim().to_ascii_lowercase().as_str() {
            "light" => "light",
            _ => "dark",
        };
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

        // Enforce SSRF policy for external icon hosts (outside configured Authentik origins)
        if !matches_authentik_origin(&resolved_url, cfg) {
            let policy =
                SsrfPolicy::from_config(&cfg.health.ssrf).map_err(|e| AuthentikError::Icon {
                    status: 500,
                    message: e.to_string(),
                })?;
            validate_url_literal_ip(&resolved_url, &policy).map_err(|e| AuthentikError::Icon {
                status: 403,
                message: e.to_string(),
            })?;
            if let Some(host) = resolved_url.host_str() {
                let port = resolved_url.port_or_known_default().unwrap_or(80);
                if let Ok(addrs) = tokio::net::lookup_host((host, port)).await {
                    for addr in addrs {
                        validate_ip(addr.ip(), &policy).map_err(|e| AuthentikError::Icon {
                            status: 403,
                            message: e.to_string(),
                        })?;
                    }
                }
            }
        }

        let cache_key = resolved_url.to_string();
        if proxy_cfg.cache_ttl_secs > 0
            && let Some(entry) = self.cache.get(&cache_key)
            && entry.expires_at > Instant::now()
        {
            return Ok(entry.asset.clone());
        }

        let resp = self
            .http
            .get(resolved_url)
            .send()
            .await
            .map_err(|e| AuthentikError::Icon {
                status: 502,
                message: format!("failed to fetch upstream icon: {e}"),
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
            .map(|ct| {
                ct.split(';')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_ascii_lowercase()
            })
            .unwrap_or_default();

        if !is_allowed_image_mime(&content_type) {
            return Err(AuthentikError::Icon {
                status: 415,
                message: format!("unsupported icon MIME type '{content_type}'"),
            });
        }

        if let Some(len) = resp.content_length()
            && len as usize > proxy_cfg.max_size_bytes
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

/// Resolves relative `/media/...` paths against Authentik and substitutes `%(theme)s`.
pub fn resolve_icon_url(raw: &str, theme: &str, cfg: &AppConfig) -> Result<Url, AuthentikError> {
    let substituted = raw.trim().replace("%(theme)s", theme);
    if substituted.starts_with("http://") || substituted.starts_with("https://") {
        return Url::parse(&substituted).map_err(|e| AuthentikError::Icon {
            status: 400,
            message: format!("invalid icon URL: {e}"),
        });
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

fn matches_authentik_origin(target: &Url, cfg: &AppConfig) -> bool {
    let Some(target_host) = target.host_str().map(str::to_ascii_lowercase) else {
        return false;
    };
    let target_port = target.port_or_known_default();

    for allowed in [
        cfg.authentik.internal_url.as_str(),
        cfg.authentik.public_url.as_str(),
    ] {
        if let Ok(base) = Url::parse(allowed)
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

fn is_allowed_icon_origin(target: &Url, cfg: &AppConfig) -> bool {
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
