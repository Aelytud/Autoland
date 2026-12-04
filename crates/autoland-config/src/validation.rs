use std::collections::HashSet;
use std::net::SocketAddr;

use ipnet::IpNet;
use thiserror::Error;
use url::Url;

use crate::model::{AppConfig, AuthMode, KetoWidgetMode};

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("failed to read config file '{path}': {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to parse YAML configuration: {0}")]
    Yaml(#[from] serde_yaml_ng::Error),
    #[error("invalid configuration value: {0}")]
    InvalidValue(String),
    #[error("configuration validation failed:\n- {}", .0.join("\n- "))]
    Validation(Vec<String>),
}

impl AppConfig {
    /// Performs full semantic and structural validation of the loaded configuration.
    pub fn validate(&self) -> Result<(), ConfigError> {
        let mut errors = Vec::new();

        if self.server.bind_addr.parse::<SocketAddr>().is_err() {
            errors.push(format!(
                "server.bindAddr '{}' is not a valid socket address",
                self.server.bind_addr
            ));
        }

        if let Some(ref public_url) = self.server.public_url
            && !public_url.trim().is_empty()
        {
            validate_http_url("server.publicUrl", public_url, &mut errors);
        }

        if let Some(ref settings_url) = self.portal.authentik_user_settings_url
            && !settings_url.trim().is_empty()
        {
            validate_http_url("portal.authentikUserSettingsUrl", settings_url, &mut errors);
        }
        if let Some(ref admin_url) = self.portal.authentik_admin_url
            && !admin_url.trim().is_empty()
        {
            validate_http_url("portal.authentikAdminUrl", admin_url, &mut errors);
        }

        if self.auth.session_cookie_name.trim().is_empty() {
            errors.push("auth.sessionCookieName must not be empty".to_string());
        }
        if self.auth.session_ttl_secs == 0 {
            errors.push("auth.sessionTtlSecs must be greater than 0".to_string());
        }

        if self.authentik.request_timeout_ms == 0 {
            errors.push("authentik.requestTimeoutMs must be greater than 0".to_string());
        }
        if self.authentik.check_access_concurrency == 0 {
            errors.push("authentik.checkAccessConcurrency must be greater than 0".to_string());
        }
        if self.authentik.icon_proxy.max_size_bytes == 0 {
            errors.push("authentik.iconProxy.maxSizeBytes must be greater than 0".to_string());
        }

        if !self.authentik.internal_url.trim().is_empty() {
            validate_http_url(
                "authentik.internalUrl",
                &self.authentik.internal_url,
                &mut errors,
            );
        }
        if !self.authentik.public_url.trim().is_empty() {
            validate_http_url(
                "authentik.publicUrl",
                &self.authentik.public_url,
                &mut errors,
            );
        }

        match self.auth.mode {
            AuthMode::Oidc => {
                if self
                    .auth
                    .session_secret
                    .as_deref()
                    .map(str::trim)
                    .is_none_or(str::is_empty)
                {
                    errors.push(
                        "auth.sessionSecret (or AUTOLAND_SESSION_SECRET) is required in oidc mode"
                            .to_string(),
                    );
                }
                if self.auth.oidc.issuer_url.trim().is_empty() {
                    errors.push("auth.oidc.issuerUrl must not be empty in oidc mode".to_string());
                } else {
                    validate_http_url(
                        "auth.oidc.issuerUrl",
                        &self.auth.oidc.issuer_url,
                        &mut errors,
                    );
                }
                if self.auth.oidc.client_id.trim().is_empty() {
                    errors.push("auth.oidc.clientId must not be empty in oidc mode".to_string());
                }
                if self.auth.oidc.redirect_url.trim().is_empty() {
                    errors.push("auth.oidc.redirectUrl must not be empty in oidc mode".to_string());
                } else {
                    validate_http_url(
                        "auth.oidc.redirectUrl",
                        &self.auth.oidc.redirect_url,
                        &mut errors,
                    );
                }
                if self.authentik.internal_url.trim().is_empty()
                    && self.authentik.public_url.trim().is_empty()
                {
                    errors.push(
                        "authentik.internalUrl or authentik.publicUrl must be configured in oidc mode"
                            .to_string(),
                    );
                }
            }
            AuthMode::TrustedProxy => {
                if self.auth.trusted_proxy.trusted_cidrs.is_empty() {
                    errors.push(
                        "auth.trustedProxy.trustedCidrs must contain at least one CIDR in trusted-proxy mode"
                            .to_string(),
                    );
                }
                for cidr in &self.auth.trusted_proxy.trusted_cidrs {
                    if cidr.parse::<IpNet>().is_err() {
                        errors.push(format!(
                            "auth.trustedProxy.trustedCidrs contains invalid CIDR '{cidr}'"
                        ));
                    }
                }
                let has_header = self
                    .auth
                    .trusted_proxy
                    .shared_secret_header
                    .as_deref()
                    .is_some_and(|s| !s.trim().is_empty());
                let has_secret = self
                    .auth
                    .trusted_proxy
                    .shared_secret_value
                    .as_deref()
                    .is_some_and(|s| !s.trim().is_empty());
                if has_header != has_secret {
                    errors.push(
                        "auth.trustedProxy.sharedSecretHeader and sharedSecretValue (or AUTOLAND_PROXY_SHARED_SECRET) must both be set together"
                            .to_string(),
                    );
                }
                if self.authentik.internal_url.trim().is_empty()
                    && self.authentik.public_url.trim().is_empty()
                {
                    errors.push(
                        "authentik.internalUrl or authentik.publicUrl must be configured in trusted-proxy mode"
                            .to_string(),
                    );
                }
                if self
                    .authentik
                    .api_token
                    .as_deref()
                    .map(str::trim)
                    .is_none_or(str::is_empty)
                {
                    errors.push(
                        "authentik.apiToken (or AUTOLAND_AUTHENTIK_API_TOKEN) is required in trusted-proxy mode"
                            .to_string(),
                    );
                }
            }
            AuthMode::Dev => {
                if self.auth.dev.username.trim().is_empty() {
                    errors.push("auth.dev.username must not be empty in dev mode".to_string());
                }
                for (idx, app) in self.auth.dev.dev_apps.iter().enumerate() {
                    if app.slug.trim().is_empty() {
                        errors.push(format!("auth.dev.devApps[{idx}].slug must not be empty"));
                    }
                    if app.name.trim().is_empty() {
                        errors.push(format!("auth.dev.devApps[{idx}].name must not be empty"));
                    }
                    validate_http_url(
                        &format!("auth.dev.devApps[{idx}].launchUrl"),
                        &app.launch_url,
                        &mut errors,
                    );
                }
            }
        }

        // Validate overrides probe URLs
        for (slug, app) in &self.overrides.apps {
            if let Some(ref probe_url) = app.probe_url
                && !probe_url.trim().is_empty()
            {
                validate_http_url(
                    &format!("overrides.apps.{slug}.probeUrl"),
                    probe_url,
                    &mut errors,
                );
            }
        }

        // Validate bookmarks and uniqueness
        let mut seen_bookmark_ids = HashSet::new();
        for (idx, bm) in self.bookmarks.iter().enumerate() {
            if bm.id.trim().is_empty() {
                errors.push(format!("bookmarks[{idx}].id must not be empty"));
            } else if !seen_bookmark_ids.insert(bm.id.clone()) {
                errors.push(format!("duplicate bookmark id '{}'", bm.id));
            }
            if bm.name.trim().is_empty() {
                errors.push(format!("bookmarks[{idx}].name must not be empty"));
            }
            validate_http_url(&format!("bookmarks[{idx}].url"), &bm.url, &mut errors);
            if let Some(ref probe_url) = bm.probe_url
                && !probe_url.trim().is_empty()
            {
                validate_http_url(
                    &format!("bookmarks[{idx}].probeUrl"),
                    probe_url,
                    &mut errors,
                );
            }
        }

        // Validate health & SSRF CIDRs
        if self.health.enabled {
            if self.health.interval_secs == 0 {
                errors.push("health.intervalSecs must be greater than 0".to_string());
            }
            if self.health.timeout_ms == 0 {
                errors.push("health.timeoutMs must be greater than 0".to_string());
            }
            if self.health.concurrency == 0 {
                errors.push("health.concurrency must be greater than 0".to_string());
            }
        }
        for cidr in &self.health.ssrf.blocked_cidrs {
            if cidr.parse::<IpNet>().is_err() {
                errors.push(format!(
                    "health.ssrf.blockedCidrs contains invalid CIDR '{cidr}'"
                ));
            }
        }

        // Validate Keto widget config
        if self.widgets.keto.enabled {
            if self.widgets.keto.timeout_ms == 0 {
                errors.push("widgets.keto.timeoutMs must be greater than 0".to_string());
            }
            if self.widgets.keto.mode == KetoWidgetMode::ServerProxy {
                match self.widgets.keto.base_url.as_deref().map(str::trim) {
                    Some(url) if !url.is_empty() => {
                        validate_http_url("widgets.keto.baseUrl", url, &mut errors);
                    }
                    _ => {
                        errors.push(
                            "widgets.keto.baseUrl must be set when widgets.keto.enabled is true in server-proxy mode"
                                .to_string(),
                        );
                    }
                }
            }
            if let Some(ref pub_url) = self.widgets.keto.public_url
                && !pub_url.trim().is_empty()
            {
                validate_http_url("widgets.keto.publicUrl", pub_url, &mut errors);
            }
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(ConfigError::Validation(errors))
        }
    }
}

fn validate_http_url(field: &str, raw: &str, errors: &mut Vec<String>) {
    match Url::parse(raw) {
        Ok(url) if matches!(url.scheme(), "http" | "https") && url.has_host() => {}
        Ok(url) => errors.push(format!(
            "{field} must use http/https with a valid host (got '{url}')"
        )),
        Err(err) => errors.push(format!("{field} is not a valid URL '{raw}': {err}")),
    }
}
