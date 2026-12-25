use std::sync::Arc;
use std::sync::atomic::AtomicUsize;

use autoland_authentik::{AuthentikClient, IconProxy};
use autoland_core::{Config, ConfigStore, build_rbac_service};
use autoland_health::HealthRegistry;
use dashmap::DashMap;
use kronos_http::CancellationToken;
use kronos_rbac::{MemoryRbacStore, RbacService};

use crate::guides::GuideStore;
use crate::home::HomeStore;
use crate::keto::KetoClient;
use crate::rate_limit::UserRateLimiter;
use crate::widgets::WidgetClient;

/// Shared application state injected into handlers.
#[derive(Clone)]
pub struct AppState {
    pub config: ConfigStore,
    pub authentik: AuthentikClient,
    pub icon_proxy: IconProxy,
    pub health: HealthRegistry,
    pub keto: KetoClient,
    pub rate_limiter: UserRateLimiter,
    pub rbac: RbacService,
    pub guides: GuideStore,
    pub homes: HomeStore,
    pub widgets: WidgetClient,
    pub sse_per_user: Arc<DashMap<String, usize>>,
    pub sse_total: Arc<AtomicUsize>,
    pub shutdown: CancellationToken,
}

impl AppState {
    pub fn build(
        config: ConfigStore,
        health: HealthRegistry,
        rbac: RbacService,
        shutdown: CancellationToken,
    ) -> anyhow::Result<Self> {
        let cfg = config.get();
        let authentik = AuthentikClient::new(cfg.authentik.request_timeout_ms)?;
        let icon_proxy = IconProxy::new(cfg.authentik.request_timeout_ms, config.clone())?;
        let health_cfg = cfg.clone();
        health.sync_static_targets(&health_cfg);
        let guides = GuideStore::open(&health_cfg);
        let homes = HomeStore::open(&health_cfg);

        Ok(Self {
            config,
            authentik,
            icon_proxy,
            health,
            keto: KetoClient::new(),
            rate_limiter: UserRateLimiter::new(),
            rbac,
            guides,
            homes,
            widgets: WidgetClient::new()?,
            sse_per_user: Arc::new(DashMap::new()),
            sse_total: Arc::new(AtomicUsize::new(0)),
            shutdown,
        })
    }

    /// Convenience constructor for tests using a fixed [`Config`] and an in-memory RBAC store.
    pub fn for_tests(cfg: Config) -> anyhow::Result<Self> {
        let rbac = build_rbac_service(Arc::new(MemoryRbacStore::new()), &cfg);
        Self::build(
            ConfigStore::fixed(cfg),
            HealthRegistry::new(),
            rbac,
            CancellationToken::new(),
        )
    }
}
