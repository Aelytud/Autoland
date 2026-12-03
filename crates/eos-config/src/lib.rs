pub mod loader;
pub mod model;
pub mod schema;
pub mod validation;
pub mod watcher;

pub use model::{
    AppConfig, AppOverride, AuthConfig, AuthMode, AuthentikConfig, BookmarkConfig, ClockFormat,
    DensityMode, DevAppFixture, DevAuthConfig, GreetingWidgetConfig, GroupOverride, HealthConfig,
    IconProxyConfig, KetoWidgetConfig, KetoWidgetMode, LogFormat, LoggingConfig, OidcConfig,
    OverridesConfig, PortalConfig, ServerConfig, SsrfConfig, TrustedProxyConfig, WidgetsConfig,
};
pub use schema::{generate_json_schema, generate_json_schema_pretty};
pub use validation::ConfigError;
pub use watcher::{ConfigStore, ReloadOutcome, spawn_config_watcher};
