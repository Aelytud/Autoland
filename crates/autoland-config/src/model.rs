use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Root configuration structure loaded from `autoland.yaml`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct AppConfig {
    pub server: ServerConfig,
    pub logging: LoggingConfig,
    pub portal: PortalConfig,
    pub auth: AuthConfig,
    pub authentik: AuthentikConfig,
    pub overrides: OverridesConfig,
    pub bookmarks: Vec<BookmarkConfig>,
    pub health: HealthConfig,
    pub widgets: WidgetsConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct ServerConfig {
    /// Socket address for the HTTP server (`0.0.0.0:8080`).
    pub bind_addr: String,
    /// Public base URL used for origin checks on mutating auth requests.
    pub public_url: Option<String>,
    /// Allowed CORS origins if browser requests originate from a separate origin.
    pub cors_origins: Vec<String>,
    /// Max forced catalog refreshes (`?refresh=true`) per user per minute.
    pub refresh_rate_limit_per_min: u32,
    /// Max icon proxy requests per user per minute.
    pub icon_rate_limit_per_min: u32,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            bind_addr: "0.0.0.0:8080".to_string(),
            public_url: None,
            cors_origins: Vec::new(),
            refresh_rate_limit_per_min: 12,
            icon_rate_limit_per_min: 120,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum LogFormat {
    #[default]
    Json,
    Pretty,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct LoggingConfig {
    pub format: LogFormat,
    pub level: String,
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            format: LogFormat::Json,
            level: "info".to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DensityMode {
    #[default]
    Grid,
    Compact,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct PortalConfig {
    pub title: String,
    pub subtitle: String,
    pub default_density: DensityMode,
    pub open_links_in_new_tab_default: bool,
    pub authentik_user_settings_url: Option<String>,
    pub authentik_admin_url: Option<String>,
}

impl Default for PortalConfig {
    fn default() -> Self {
        Self {
            title: "Autoland".to_string(),
            subtitle: "Application Portal".to_string(),
            default_density: DensityMode::Grid,
            open_links_in_new_tab_default: true,
            authentik_user_settings_url: None,
            authentik_admin_url: None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum AuthMode {
    #[default]
    Oidc,
    TrustedProxy,
    Dev,
}

impl std::fmt::Display for AuthMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Oidc => write!(f, "oidc"),
            Self::TrustedProxy => write!(f, "trusted-proxy"),
            Self::Dev => write!(f, "dev"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct AuthConfig {
    pub mode: AuthMode,
    pub admin_groups: Vec<String>,
    pub session_cookie_name: String,
    pub session_ttl_secs: u64,
    pub token_refresh_skew_secs: u64,
    pub cookie_secure: bool,
    pub cookie_domain: Option<String>,
    pub session_secret: Option<String>,
    pub oidc: OidcConfig,
    pub trusted_proxy: TrustedProxyConfig,
    pub dev: DevAuthConfig,
}

impl Default for AuthConfig {
    fn default() -> Self {
        Self {
            mode: AuthMode::Oidc,
            admin_groups: vec!["admins".to_string(), "autoland-admins".to_string()],
            session_cookie_name: "autoland_session".to_string(),
            session_ttl_secs: 28_800,
            token_refresh_skew_secs: 60,
            cookie_secure: true,
            cookie_domain: None,
            session_secret: None,
            oidc: OidcConfig::default(),
            trusted_proxy: TrustedProxyConfig::default(),
            dev: DevAuthConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct OidcConfig {
    pub issuer_url: String,
    pub client_id: String,
    pub client_secret: Option<String>,
    pub redirect_url: String,
    pub scopes: Vec<String>,
    pub groups_claim: String,
    pub post_login_redirect: String,
    pub end_session_url: Option<String>,
}

impl Default for OidcConfig {
    fn default() -> Self {
        Self {
            issuer_url: String::new(),
            client_id: String::new(),
            client_secret: None,
            redirect_url: String::new(),
            scopes: vec![
                "openid".to_string(),
                "profile".to_string(),
                "email".to_string(),
                "groups".to_string(),
                "goauthentik.io/api".to_string(),
                "offline_access".to_string(),
            ],
            groups_claim: "groups".to_string(),
            post_login_redirect: "/".to_string(),
            end_session_url: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct TrustedProxyConfig {
    pub trusted_cidrs: Vec<String>,
    pub shared_secret_header: Option<String>,
    pub shared_secret_value: Option<String>,
    pub username_header: String,
    pub uid_header: String,
    pub email_header: String,
    pub groups_header: String,
    pub groups_separator: String,
}

impl Default for TrustedProxyConfig {
    fn default() -> Self {
        Self {
            trusted_cidrs: vec![
                "10.0.0.0/8".to_string(),
                "172.16.0.0/12".to_string(),
                "192.168.0.0/16".to_string(),
            ],
            shared_secret_header: None,
            shared_secret_value: None,
            username_header: "X-authentik-username".to_string(),
            uid_header: "X-authentik-uid".to_string(),
            email_header: "X-authentik-email".to_string(),
            groups_header: "X-authentik-groups".to_string(),
            groups_separator: "|".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct DevAuthConfig {
    pub uid: String,
    pub username: String,
    pub email: Option<String>,
    pub groups: Vec<String>,
    pub dev_apps: Vec<DevAppFixture>,
}

impl Default for DevAuthConfig {
    fn default() -> Self {
        Self {
            uid: "dev-user-1".to_string(),
            username: "alex".to_string(),
            email: Some("alex@homelab.local".to_string()),
            groups: vec!["users".to_string(), "admins".to_string()],
            dev_apps: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct DevAppFixture {
    pub name: String,
    pub slug: String,
    pub group: String,
    pub launch_url: String,
    pub open_in_new_tab: bool,
    pub icon: Option<String>,
    pub description: Option<String>,
    pub publisher: Option<String>,
    pub allowed_groups: Vec<String>,
}

impl Default for DevAppFixture {
    fn default() -> Self {
        Self {
            name: String::new(),
            slug: String::new(),
            group: "Applications".to_string(),
            launch_url: String::new(),
            open_in_new_tab: true,
            icon: None,
            description: None,
            publisher: None,
            allowed_groups: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct AuthentikConfig {
    pub internal_url: String,
    pub public_url: String,
    pub api_token: Option<String>,
    pub request_timeout_ms: u64,
    pub catalog_cache_ttl_secs: u64,
    pub user_access_cache_ttl_secs: u64,
    pub check_access_concurrency: usize,
    pub icon_proxy: IconProxyConfig,
}

impl Default for AuthentikConfig {
    fn default() -> Self {
        Self {
            internal_url: String::new(),
            public_url: String::new(),
            api_token: None,
            request_timeout_ms: 5000,
            catalog_cache_ttl_secs: 60,
            user_access_cache_ttl_secs: 30,
            check_access_concurrency: 10,
            icon_proxy: IconProxyConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct IconProxyConfig {
    pub enabled: bool,
    pub allow_external_hosts: bool,
    pub allowed_hosts: Vec<String>,
    pub max_size_bytes: usize,
    pub cache_ttl_secs: u64,
    pub max_cache_entries: usize,
}

impl Default for IconProxyConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            allow_external_hosts: false,
            allowed_hosts: Vec::new(),
            max_size_bytes: 524_288,
            cache_ttl_secs: 600,
            max_cache_entries: 256,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct OverridesConfig {
    pub hidden_slugs: Vec<String>,
    pub group_order: Vec<String>,
    pub groups: BTreeMap<String, GroupOverride>,
    pub apps: BTreeMap<String, AppOverride>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct GroupOverride {
    pub title: Option<String>,
    pub icon: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct AppOverride {
    pub name: Option<String>,
    pub group: Option<String>,
    pub sort_order: Option<i32>,
    pub icon: Option<String>,
    pub description: Option<String>,
    pub tags: Vec<String>,
    pub badge: Option<String>,
    pub open_in_new_tab: Option<bool>,
    pub probe_url: Option<String>,
    pub probe_expected_status: Option<Vec<u16>>,
    pub probe_disabled: Option<bool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct BookmarkConfig {
    pub id: String,
    pub name: String,
    pub group: String,
    pub url: String,
    pub icon: Option<String>,
    pub description: Option<String>,
    pub tags: Vec<String>,
    pub badge: Option<String>,
    pub open_in_new_tab: Option<bool>,
    pub sort_order: Option<i32>,
    pub allowed_groups: Vec<String>,
    pub probe_url: Option<String>,
    pub probe_expected_status: Option<Vec<u16>>,
    pub probe_disabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct HealthConfig {
    pub enabled: bool,
    pub interval_secs: u64,
    pub timeout_ms: u64,
    pub concurrency: usize,
    pub degraded_threshold_ms: u64,
    pub stale_target_ttl_secs: u64,
    pub follow_redirects: bool,
    pub expected_statuses: Vec<u16>,
    pub allow_tls_insecure: bool,
    pub ssrf: SsrfConfig,
}

impl Default for HealthConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            interval_secs: 30,
            timeout_ms: 2500,
            concurrency: 12,
            degraded_threshold_ms: 1200,
            stale_target_ttl_secs: 900,
            follow_redirects: false,
            expected_statuses: vec![200, 204, 301, 302, 303, 307, 308, 401],
            allow_tls_insecure: false,
            ssrf: SsrfConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct SsrfConfig {
    pub block_loopback: bool,
    pub block_link_local: bool,
    pub blocked_cidrs: Vec<String>,
}

impl Default for SsrfConfig {
    fn default() -> Self {
        Self {
            block_loopback: true,
            block_link_local: true,
            blocked_cidrs: vec![
                "169.254.169.254/32".to_string(),
                "100.100.100.200/32".to_string(),
                "fe80::/10".to_string(),
            ],
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct WidgetsConfig {
    pub greeting: GreetingWidgetConfig,
    pub keto: KetoWidgetConfig,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
pub enum ClockFormat {
    #[default]
    #[serde(rename = "24h")]
    H24,
    #[serde(rename = "12h")]
    H12,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct GreetingWidgetConfig {
    pub enabled: bool,
    pub clock_format: ClockFormat,
    pub show_stats_summary: bool,
}

impl Default for GreetingWidgetConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            clock_format: ClockFormat::H24,
            show_stats_summary: true,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum KetoWidgetMode {
    #[default]
    ServerProxy,
    BrowserDirect,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct KetoWidgetConfig {
    pub enabled: bool,
    pub mode: KetoWidgetMode,
    pub base_url: Option<String>,
    pub public_url: Option<String>,
    pub timeout_ms: u64,
    pub trusted_proxy_header_secret_name: Option<String>,
    pub trusted_proxy_header_secret_value: Option<String>,
}

impl Default for KetoWidgetConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: KetoWidgetMode::ServerProxy,
            base_url: None,
            public_url: None,
            timeout_ms: 2000,
            trusted_proxy_header_secret_name: None,
            trusted_proxy_header_secret_value: None,
        }
    }
}
