use std::path::Path;

use crate::model::{AppConfig, AuthMode};
use crate::validation::ConfigError;

impl AppConfig {
    /// Reads YAML from `path`, applies process environment secret overrides, and validates.
    pub fn load_from_file(path: &Path) -> Result<Self, ConfigError> {
        let raw = std::fs::read_to_string(path).map_err(|source| ConfigError::Io {
            path: path.display().to_string(),
            source,
        })?;
        let mut config = Self::from_yaml_str(&raw)?;
        config.apply_env_overrides()?;
        config.validate()?;
        Ok(config)
    }

    /// Parses a YAML string without applying env overrides or validation.
    pub fn from_yaml_str(raw: &str) -> Result<Self, ConfigError> {
        if raw.trim().is_empty() {
            return Ok(Self::default());
        }
        Ok(serde_yaml_ng::from_str(raw)?)
    }

    /// Applies overrides from process environment variables (`AUTOLAND_*`).
    pub fn apply_env_overrides(&mut self) -> Result<(), ConfigError> {
        self.apply_env_overrides_with(|key| std::env::var(key).ok())
    }

    /// Applies overrides using a caller-supplied lookup function (safe for parallel tests).
    pub fn apply_env_overrides_with<F>(&mut self, lookup: F) -> Result<(), ConfigError>
    where
        F: Fn(&str) -> Option<String>,
    {
        if let Some(val) = non_empty(&lookup("AUTOLAND_BIND_ADDR")) {
            self.server.bind_addr = val;
        }
        if let Some(val) = non_empty(&lookup("AUTOLAND_PUBLIC_URL")) {
            self.server.public_url = Some(val);
        }
        if let Some(val) = non_empty(&lookup("AUTOLAND_AUTH_MODE")) {
            self.auth.mode = parse_auth_mode(&val)?;
        }
        if let Some(val) = non_empty(&lookup("AUTOLAND_SESSION_SECRET")) {
            self.auth.session_secret = Some(val);
        }
        if let Some(val) = non_empty(&lookup("AUTOLAND_OIDC_CLIENT_SECRET")) {
            self.auth.oidc.client_secret = Some(val);
        }
        if let Some(val) = non_empty(&lookup("AUTOLAND_AUTHENTIK_API_TOKEN")) {
            self.authentik.api_token = Some(val);
        }
        if let Some(val) = non_empty(&lookup("AUTOLAND_PROXY_SHARED_SECRET")) {
            self.auth.trusted_proxy.shared_secret_value = Some(val);
        }
        if let Some(val) = non_empty(&lookup("AUTOLAND_KETO_PROXY_SECRET")) {
            self.widgets.keto.trusted_proxy_header_secret_value = Some(val);
        }
        Ok(())
    }
}

fn non_empty(value: &Option<String>) -> Option<String> {
    value
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
}

fn parse_auth_mode(raw: &str) -> Result<AuthMode, ConfigError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "oidc" => Ok(AuthMode::Oidc),
        "trusted-proxy" | "trusted_proxy" => Ok(AuthMode::TrustedProxy),
        "dev" => Ok(AuthMode::Dev),
        other => Err(ConfigError::InvalidValue(format!(
            "invalid AUTOLAND_AUTH_MODE '{other}'; expected one of: oidc, trusted-proxy, dev"
        ))),
    }
}
