use std::sync::Arc;
use std::sync::atomic::AtomicUsize;

use autoland_authentik::{AuthentikClient, IconProxy};
use autoland_core::{Config, ConfigStore};
use autoland_health::HealthRegistry;
use dashmap::DashMap;

use crate::keto::KetoClient;
use crate::rate_limit::UserRateLimiter;

/// Shared application state injected into handlers.
#[derive(Clone)]
pub struct AppState {
    pub config: ConfigStore,
    pub authentik: AuthentikClient,
    pub icon_proxy: IconProxy,
    pub health: HealthRegistry,
    pub keto: KetoClient,
    pub rate_limiter: UserRateLimiter,
    pub sse_per_user: Arc<DashMap<String, usize>>,
    pub sse_total: Arc<AtomicUsize>,
}

impl AppState {
    pub fn build(config: ConfigStore, health: HealthRegistry) -> anyhow::Result<Self> {
        let cfg = config.get();
        let authentik = AuthentikClient::new(cfg.authentik.request_timeout_ms)?;
        let icon_proxy = IconProxy::new(cfg.authentik.request_timeout_ms)?;
        health.sync_static_targets(&cfg);

        Ok(Self {
            config,
            authentik,
            icon_proxy,
            health,
            keto: KetoClient::new(),
            rate_limiter: UserRateLimiter::new(),
            sse_per_user: Arc::new(DashMap::new()),
            sse_total: Arc::new(AtomicUsize::new(0)),
        })
    }

    /// Convenience constructor for tests using a fixed [`Config`].
    pub fn for_tests(cfg: Config) -> anyhow::Result<Self> {
        Self::build(ConfigStore::fixed(cfg), HealthRegistry::new())
    }
}
