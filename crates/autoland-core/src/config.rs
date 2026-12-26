use std::collections::BTreeMap;
use std::path::PathBuf;

use ipnet::IpNet;
use kronos_auth::AuthConfig;
use kronos_config::Validator;
use kronos_http::ServerConfig;
use kronos_rbac::RbacConfig;
use kronos_telemetry::TelemetryConfig;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use url::Url;

/// Root configuration (`autoland.yaml`). See `docs/configuration.md`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub server: ServerConfig,
    pub auth: AuthConfig,
    #[serde(default = "crate::rbac::default_rbac_config")]
    pub rbac: RbacConfig,
    pub rbac_store_path: Option<PathBuf>,
    pub guides_store_path: Option<PathBuf>,
    pub guides: Vec<GuideConfig>,
    pub telemetry: TelemetryConfig,
    pub limits: LimitsConfig,
    pub portal: PortalConfig,
    pub authentik: AuthentikConfig,
    pub overrides: OverridesConfig,
    pub bookmarks: Vec<BookmarkConfig>,
    pub health: HealthConfig,
    pub widgets: WidgetsConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            server: ServerConfig::default(),
            auth: AuthConfig::default(),
            rbac: crate::rbac::default_rbac_config(),
            rbac_store_path: None,
            guides_store_path: None,
            guides: Vec::new(),
            telemetry: TelemetryConfig::default(),
            limits: LimitsConfig::default(),
            portal: PortalConfig::default(),
            authentik: AuthentikConfig::default(),
            overrides: OverridesConfig::default(),
            bookmarks: Vec::new(),
            health: HealthConfig::default(),
            widgets: WidgetsConfig::default(),
        }
    }
}

/// Per-user request limits.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct LimitsConfig {
    /// Forced catalog refreshes (`/api/v1/portal?refresh=true`) per user and minute.
    pub portal_refresh_per_min: u32,
    /// Icon requests per user and minute.
    pub icons_per_min: u32,
}

impl Default for LimitsConfig {
    fn default() -> Self {
        Self {
            portal_refresh_per_min: 12,
            icons_per_min: 120,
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
#[serde(default, deny_unknown_fields)]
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

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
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
#[serde(default, deny_unknown_fields)]
pub struct AuthentikConfig {
    pub internal_url: String,
    pub public_url: String,
    pub api_token: Option<String>,
    pub request_timeout_ms: u64,
    pub catalog_cache_ttl_secs: u64,
    pub user_access_cache_ttl_secs: u64,
    pub check_access_concurrency: usize,
    pub icon_proxy: IconProxyConfig,
    /// Fixture applications used instead of the Authentik API for `auth.dev` users.
    pub dev_apps: Vec<DevAppFixture>,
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
            dev_apps: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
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
#[serde(default, deny_unknown_fields)]
pub struct OverridesConfig {
    pub hidden_slugs: Vec<String>,
    pub group_order: Vec<String>,
    pub groups: BTreeMap<String, GroupOverride>,
    pub apps: BTreeMap<String, AppOverride>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct GroupOverride {
    pub title: Option<String>,
    pub icon: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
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
#[serde(default, deny_unknown_fields)]
pub struct GuideConfig {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    pub app_slug: Option<String>,
    pub destination_name: String,
    pub url: Option<String>,
    pub badge: Option<String>,
    pub groups: Vec<String>,
    pub sort_order: i32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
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
#[serde(default, deny_unknown_fields)]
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
#[serde(default, deny_unknown_fields)]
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
#[serde(default, deny_unknown_fields)]
pub struct WidgetsConfig {
    pub greeting: GreetingWidgetConfig,
    pub keto: KetoWidgetConfig,
    pub weather: WeatherWidgetConfig,
    pub feeds: FeedsWidgetConfig,
    pub cluster: ClusterWidgetConfig,
}

/// Weather from Open-Meteo or a server with the same API. The server asks, not the browser.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct WeatherWidgetConfig {
    pub enabled: bool,
    pub forecast_url: String,
    pub places_url: String,
}

impl Default for WeatherWidgetConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            forecast_url: "https://api.open-meteo.com/v1/forecast".to_string(),
            places_url: "https://geocoding-api.open-meteo.com/v1/search".to_string(),
        }
    }
}

/// Headlines of news feeds on the internet, read by the server.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct FeedsWidgetConfig {
    pub enabled: bool,
}

impl Default for FeedsWidgetConfig {
    fn default() -> Self {
        Self { enabled: true }
    }
}

/// State of the Kubernetes nodes, for admins.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct ClusterWidgetConfig {
    /// Prometheus or `VictoriaMetrics` with node exporter and kube-state-metrics.
    pub metrics_url: Option<String>,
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
#[serde(default, deny_unknown_fields)]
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
#[serde(rename_all = "snake_case")]
pub enum KetoWidgetMode {
    #[default]
    ServerProxy,
    BrowserDirect,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct KetoWidgetConfig {
    pub enabled: bool,
    pub mode: KetoWidgetMode,
    pub base_url: Option<String>,
    pub public_url: Option<String>,
    pub timeout_ms: u64,
    /// Header carrying the shared secret Keto's forward auth expects (Kronos default).
    pub shared_secret_header: String,
    /// Shared secret for Keto's forward auth (`AUTOLAND_WIDGETS__KETO__SHARED_SECRET`).
    pub shared_secret: Option<String>,
}

impl Default for KetoWidgetConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: KetoWidgetMode::ServerProxy,
            base_url: None,
            public_url: None,
            timeout_ms: 2000,
            shared_secret_header: "x-kronos-proxy-secret".to_string(),
            shared_secret: None,
        }
    }
}

/// Scope whose mapping in Authentik puts the applications of the user into userinfo.
pub const APPLICATIONS_SCOPE: &str = "applications";

impl Config {
    /// Whether the OIDC login asks for `scope`.
    #[must_use]
    pub fn has_oidc_scope(&self, scope: &str) -> bool {
        self.auth.oidc.scopes.iter().any(|s| s.trim() == scope)
    }
}

impl kronos_config::AppConfig for Config {
    const APP: &'static str = "autoland";

    fn validate(&self, v: &mut Validator) {
        v.section("server", |v| self.server.validate(v));
        v.section("auth", |v| {
            self.auth.validate(v, self.server.public_url.is_some());
            if self.auth.oidc.enabled {
                v.check(
                    self.auth.oidc.keep_tokens,
                    "oidc.keep_tokens",
                    "must be true: Autoland lists applications with the user's Authentik token",
                );
                v.check(
                    self.has_oidc_scope(APPLICATIONS_SCOPE)
                        || self.has_oidc_scope("goauthentik.io/api"),
                    "oidc.scopes",
                    "must include 'applications' (own scope mapping) or 'goauthentik.io/api' so Autoland can list Authentik applications",
                );
            }
        });

        let real_users =
            self.auth.oidc.enabled || self.auth.forward_auth.enabled || self.auth.local.enabled;
        v.section("authentik", |v| {
            let a = &self.authentik;
            if real_users {
                v.check(
                    !a.internal_url.trim().is_empty() || !a.public_url.trim().is_empty(),
                    "internal_url",
                    "internal_url or public_url is required unless only auth.dev is enabled",
                );
            }
            if self.auth.forward_auth.enabled || self.auth.local.enabled {
                v.check(
                    a.api_token.as_deref().is_some_and(|t| !t.trim().is_empty()),
                    "api_token",
                    "required for forward_auth/local users (set AUTOLAND_AUTHENTIK__API_TOKEN)",
                );
            }
            if !a.internal_url.trim().is_empty() {
                check_url(v, "internal_url", &a.internal_url);
            }
            if !a.public_url.trim().is_empty() {
                check_url(v, "public_url", &a.public_url);
            }
            v.check(
                a.request_timeout_ms > 0,
                "request_timeout_ms",
                "must be > 0",
            );
            v.check(
                a.check_access_concurrency > 0,
                "check_access_concurrency",
                "must be > 0",
            );
            v.check(
                a.icon_proxy.max_size_bytes > 0,
                "icon_proxy.max_size_bytes",
                "must be > 0",
            );
            for (i, host) in a.icon_proxy.allowed_hosts.iter().enumerate() {
                v.check(
                    is_bare_hostname(host),
                    &format!("icon_proxy.allowed_hosts[{i}]"),
                    format!("must be a bare hostname without scheme, port, or path (got '{host}')"),
                );
            }
            for (i, app) in a.dev_apps.iter().enumerate() {
                v.check(
                    !app.slug.trim().is_empty(),
                    &format!("dev_apps[{i}].slug"),
                    "must not be empty",
                );
                v.check(
                    !app.name.trim().is_empty(),
                    &format!("dev_apps[{i}].name"),
                    "must not be empty",
                );
                check_url(v, &format!("dev_apps[{i}].launch_url"), &app.launch_url);
            }
        });

        v.section("portal", |v| {
            for (field, url) in [
                (
                    "authentik_user_settings_url",
                    &self.portal.authentik_user_settings_url,
                ),
                ("authentik_admin_url", &self.portal.authentik_admin_url),
            ] {
                if let Some(url) = url.as_deref().filter(|u| !u.trim().is_empty()) {
                    check_url(v, field, url);
                }
            }
        });

        v.section("overrides", |v| {
            for (slug, app) in &self.overrides.apps {
                if let Some(url) = app.probe_url.as_deref().filter(|u| !u.trim().is_empty()) {
                    check_url(v, &format!("apps.{slug}.probe_url"), url);
                }
            }
        });

        let mut seen = std::collections::HashSet::new();
        v.section("bookmarks", |v| {
            for (i, bm) in self.bookmarks.iter().enumerate() {
                if bm.id.trim().is_empty() {
                    v.error(&format!("[{i}].id"), "must not be empty");
                } else {
                    v.check(
                        is_url_safe_id(&bm.id),
                        &format!("[{i}].id"),
                        "must be URL-safe (1-128 ASCII alphanumeric, '-', '_', or '.' characters, without '..')",
                    );
                    if !seen.insert(bm.id.as_str()) {
                        v.error(&format!("[{i}].id"), format!("duplicate id '{}'", bm.id));
                    }
                }
                v.check(
                    !bm.name.trim().is_empty(),
                    &format!("[{i}].name"),
                    "must not be empty",
                );
                check_url(v, &format!("[{i}].url"), &bm.url);
                if let Some(url) = bm.probe_url.as_deref().filter(|u| !u.trim().is_empty()) {
                    check_url(v, &format!("[{i}].probe_url"), url);
                }
            }
        });

        v.section("health", |v| {
            let h = &self.health;
            if h.enabled {
                v.check(h.interval_secs > 0, "interval_secs", "must be > 0");
                v.check(h.timeout_ms > 0, "timeout_ms", "must be > 0");
                v.check(h.concurrency > 0, "concurrency", "must be > 0");
                v.check(
                    !h.expected_statuses.is_empty(),
                    "expected_statuses",
                    "must not be empty",
                );
            }
            for (i, &code) in h.expected_statuses.iter().enumerate() {
                v.check(
                    (100..=599).contains(&code),
                    &format!("expected_statuses[{i}]"),
                    format!("must be a valid HTTP status code (100..=599), got {code}"),
                );
            }
            for cidr in &h.ssrf.blocked_cidrs {
                v.check(
                    cidr.parse::<IpNet>().is_ok(),
                    "ssrf.blocked_cidrs",
                    format!("invalid CIDR '{cidr}'"),
                );
            }
        });

        v.section("widgets.keto", |v| {
            let k = &self.widgets.keto;
            if !k.enabled {
                return;
            }
            v.check(k.timeout_ms > 0, "timeout_ms", "must be > 0");
            if k.mode == KetoWidgetMode::ServerProxy {
                match k.base_url.as_deref().map(str::trim) {
                    Some(url) if !url.is_empty() => check_url(v, "base_url", url),
                    _ => v.error("base_url", "required in server_proxy mode"),
                }
            }
            if let Some(url) = k.public_url.as_deref().filter(|u| !u.trim().is_empty()) {
                check_url(v, "public_url", url);
            }
        });
        v.section("widgets.weather", |v| {
            let w = &self.widgets.weather;
            if w.enabled {
                check_url(v, "forecast_url", &w.forecast_url);
                check_url(v, "places_url", &w.places_url);
            }
        });
        v.section("widgets.cluster", |v| {
            if let Some(url) = self.widgets.cluster.metrics_url.as_deref() {
                check_url(v, "metrics_url", url);
            }
        });
    }
}

fn is_bare_hostname(raw: &str) -> bool {
    let trimmed = raw.trim();
    !trimmed.is_empty()
        && !trimmed.contains("://")
        && !trimmed.contains('/')
        && !trimmed.contains(':')
        && !trimmed.starts_with('.')
        && !trimmed.ends_with('.')
        && !trimmed.starts_with('-')
        && !trimmed.ends_with('-')
        && trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.'))
}

fn is_url_safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && !id.contains("..")
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

fn check_url(v: &mut Validator, field: &str, raw: &str) {
    match Url::parse(raw) {
        Ok(url) if matches!(url.scheme(), "http" | "https") && url.has_host() => {}
        Ok(url) => v.error(
            field,
            format!("must be an http(s) URL with a host (got '{url}')"),
        ),
        Err(err) => v.error(field, format!("invalid URL '{raw}': {err}")),
    }
}
