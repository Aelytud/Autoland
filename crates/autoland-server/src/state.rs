use std::sync::Arc;
use std::sync::atomic::AtomicUsize;

use autoland_auth::Authenticator;
use autoland_authentik::{AuthentikClient, IconProxy};
use autoland_config::{AppConfig, ConfigStore};
use autoland_health::HealthRegistry;
use axum::extract::FromRef;
use dashmap::DashMap;
use metrics_exporter_prometheus::PrometheusHandle;

use crate::keto::KetoClient;
use crate::metrics::init_prometheus_recorder;
use crate::rate_limit::UserRateLimiter;

/// Shared application state injected into Axum handlers.
#[derive(Clone)]
pub struct AppState {
    pub config_store: ConfigStore,
    pub auth: Authenticator,
    pub authentik: AuthentikClient,
    pub icon_proxy: IconProxy,
    pub health: HealthRegistry,
    pub keto: KetoClient,
    pub rate_limiter: UserRateLimiter,
    pub sse_per_user: Arc<DashMap<String, usize>>,
    pub sse_total: Arc<AtomicUsize>,
    pub metrics_handle: PrometheusHandle,
}

impl AppState {
    pub fn build(
        config_store: ConfigStore,
        auth: Authenticator,
        health: HealthRegistry,
        metrics_handle: PrometheusHandle,
    ) -> anyhow::Result<Self> {
        let cfg = config_store.current();
        let authentik = AuthentikClient::new(cfg.authentik.request_timeout_ms)?;
        let icon_proxy = IconProxy::new(cfg.authentik.request_timeout_ms)?;
        health.sync_static_targets(&cfg);

        Ok(Self {
            config_store,
            auth,
            authentik,
            icon_proxy,
            health,
            keto: KetoClient::new(),
            rate_limiter: UserRateLimiter::new(),
            sse_per_user: Arc::new(DashMap::new()),
            sse_total: Arc::new(AtomicUsize::new(0)),
            metrics_handle,
        })
    }

    /// Convenience constructor for tests using a single [`AppConfig`].
    pub fn for_tests(cfg: AppConfig) -> anyhow::Result<Self> {
        let auth = Authenticator::from_app_config(&cfg)?;
        let config_store = ConfigStore::new(cfg);
        let health = HealthRegistry::new();
        let metrics_handle = init_prometheus_recorder();
        Self::build(config_store, auth, health, metrics_handle)
    }
}

impl FromRef<AppState> for Authenticator {
    fn from_ref(state: &AppState) -> Self {
        state.auth.clone()
    }
}
