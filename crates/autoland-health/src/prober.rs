use std::collections::{BTreeMap, HashSet};
use std::error::Error as StdError;
use std::fmt::Write as _;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use autoland_core::{Config, ConfigStore};
use chrono::{DateTime, Utc};
use dashmap::DashMap;
use futures::stream::{self, StreamExt};
use kronos_http::CancellationToken;
use metrics::{gauge, histogram};
use reqwest::Client;
use reqwest::redirect::Policy;
use serde::{Deserialize, Serialize};
use tokio::sync::{Notify, broadcast};
use tracing::{debug, warn};
use url::Url;

use crate::ssrf::{SsrfPolicy, SsrfSafeResolver, validate_url_literal_ip};

const BROADCAST_CAPACITY: usize = 512;

/// Health state classified for a probed target.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum HealthState {
    Up,
    Degraded,
    Down,
    Unknown,
    Disabled,
}

impl HealthState {
    fn as_gauge(self) -> f64 {
        match self {
            Self::Up => 1.0,
            Self::Degraded => 0.5,
            Self::Down => 0.0,
            Self::Unknown | Self::Disabled => -1.0,
        }
    }
}

/// Latest health check observation for a single app or bookmark ID.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TargetHealth {
    pub id: String,
    pub state: HealthState,
    pub http_status: Option<u16>,
    pub latency_ms: Option<u64>,
    pub checked_at: Option<DateTime<Utc>>,
    pub message: Option<String>,
}

/// Probe target registration metadata.
#[derive(Debug, Clone)]
pub struct ProbeTarget {
    pub id: String,
    pub url: String,
    pub expected_statuses: Option<Vec<u16>>,
    pub disabled: bool,
    pub is_static: bool,
    pub last_seen: Instant,
}

type ProbeClientKey = (u64, bool, bool);

/// Shared registry storing registered probe targets and current health snapshots.
#[derive(Clone)]
pub struct HealthRegistry {
    targets: Arc<DashMap<String, ProbeTarget>>,
    statuses: Arc<DashMap<String, TargetHealth>>,
    tx: broadcast::Sender<TargetHealth>,
    notify: Arc<Notify>,
    client_cache: Arc<Mutex<Option<(ProbeClientKey, Client)>>>,
}

impl Default for HealthRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl HealthRegistry {
    #[must_use]
    pub fn new() -> Self {
        let (tx, _) = broadcast::channel(BROADCAST_CAPACITY);
        Self {
            targets: Arc::new(DashMap::new()),
            statuses: Arc::new(DashMap::new()),
            tx,
            notify: Arc::new(Notify::new()),
            client_cache: Arc::new(Mutex::new(None)),
        }
    }

    /// Waits until new or updated targets signal an immediate probe cycle.
    pub async fn wait_for_trigger(&self) {
        self.notify.notified().await;
    }

    /// Subscribes to live [`TargetHealth`] updates emitted by the background prober.
    #[must_use]
    pub fn subscribe(&self) -> broadcast::Receiver<TargetHealth> {
        self.tx.subscribe()
    }

    /// Synchronizes static probe targets from `bookmarks` and `overrides.apps` in `cfg`.
    pub fn sync_static_targets(&self, cfg: &Config) {
        let mut active_static_ids = HashSet::new();

        for bm in &cfg.bookmarks {
            let probe_url = bm
                .probe_url
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(bm.url.as_str())
                .to_string();
            active_static_ids.insert(bm.id.clone());
            self.upsert_target(ProbeTarget {
                id: bm.id.clone(),
                url: probe_url,
                expected_statuses: bm.probe_expected_status.clone(),
                disabled: bm.probe_disabled,
                is_static: true,
                last_seen: Instant::now(),
            });
        }

        for (slug, ov) in &cfg.overrides.apps {
            if let Some(ref probe_url) = ov.probe_url
                && !probe_url.trim().is_empty()
            {
                active_static_ids.insert(slug.clone());
                self.upsert_target(ProbeTarget {
                    id: slug.clone(),
                    url: probe_url.trim().to_string(),
                    expected_statuses: ov.probe_expected_status.clone(),
                    disabled: ov.probe_disabled.unwrap_or(false),
                    is_static: true,
                    last_seen: Instant::now(),
                });
            }
        }

        // Drop static targets that were removed from YAML config
        let stale_static: Vec<String> = self
            .targets
            .iter()
            .filter(|entry| entry.value().is_static && !active_static_ids.contains(entry.key()))
            .map(|entry| entry.key().clone())
            .collect();
        for id in stale_static {
            self.targets.remove(&id);
            self.statuses.remove(&id);
        }
    }

    /// Registers or refreshes dynamic targets discovered from Authentik catalog queries.
    pub fn register_targets(&self, targets: Vec<ProbeTarget>) {
        for target in targets {
            self.upsert_target(target);
        }
    }

    fn upsert_target(&self, target: ProbeTarget) {
        let id = target.id.clone();
        let disabled = target.disabled;
        let (is_new, url_changed, was_disabled) = {
            let prev = self.targets.get(&id);
            (
                prev.is_none(),
                prev.as_ref().is_some_and(|p| p.url != target.url),
                prev.as_ref().is_some_and(|p| p.disabled),
            )
        };
        let should_notify = !disabled && (is_new || url_changed || was_disabled);

        self.targets.insert(id.clone(), target);
        if disabled {
            let changed = self
                .statuses
                .get(&id)
                .is_none_or(|prev| prev.state != HealthState::Disabled);
            let status = TargetHealth {
                id: id.clone(),
                state: HealthState::Disabled,
                http_status: None,
                latency_ms: None,
                checked_at: Some(Utc::now()),
                message: Some("probing disabled".to_string()),
            };
            self.statuses.insert(id, status.clone());
            if changed {
                let _ = self.tx.send(status);
            }
        } else {
            let was_status_disabled = self
                .statuses
                .get(&id)
                .is_some_and(|prev| prev.state == HealthState::Disabled);
            if was_status_disabled {
                let status = TargetHealth {
                    id: id.clone(),
                    state: HealthState::Unknown,
                    http_status: None,
                    latency_ms: None,
                    checked_at: None,
                    message: None,
                };
                self.statuses.insert(id, status.clone());
                let _ = self.tx.send(status);
            } else {
                self.statuses.entry(id.clone()).or_insert(TargetHealth {
                    id,
                    state: HealthState::Unknown,
                    http_status: None,
                    latency_ms: None,
                    checked_at: None,
                    message: None,
                });
            }
        }

        if should_notify {
            self.notify.notify_one();
        }
    }

    /// Returns health statuses strictly filtered to `allowed_ids`.
    #[must_use]
    pub fn snapshot_for_ids(
        &self,
        allowed_ids: &HashSet<String>,
    ) -> BTreeMap<String, TargetHealth> {
        let mut out = BTreeMap::new();
        for id in allowed_ids {
            if let Some(status) = self.statuses.get(id) {
                out.insert(id.clone(), status.value().clone());
            } else {
                out.insert(
                    id.clone(),
                    TargetHealth {
                        id: id.clone(),
                        state: HealthState::Unknown,
                        http_status: None,
                        latency_ms: None,
                        checked_at: None,
                        message: None,
                    },
                );
            }
        }
        out
    }

    /// Executes a single probe cycle across all registered targets.
    pub async fn probe_once(&self, config_store: &ConfigStore) {
        let cfg = config_store.get();
        self.sync_static_targets(&cfg);
        if !cfg.health.enabled {
            return;
        }

        // Evict stale dynamic targets beyond TTL
        let stale_cutoff = Duration::from_secs(cfg.health.stale_target_ttl_secs.max(60));
        let now = Instant::now();
        let stale_ids: Vec<String> = self
            .targets
            .iter()
            .filter(|entry| {
                !entry.value().is_static
                    && now.saturating_duration_since(entry.value().last_seen) > stale_cutoff
            })
            .map(|entry| entry.key().clone())
            .collect();
        for id in stale_ids {
            self.targets.remove(&id);
            self.statuses.remove(&id);
        }

        let targets: Vec<ProbeTarget> = self
            .targets
            .iter()
            .map(|entry| entry.value().clone())
            .collect();
        if targets.is_empty() {
            return;
        }

        let client = match self.get_or_build_client(config_store, &cfg) {
            Ok(c) => c,
            Err(err) => {
                warn!(error = %err, "failed to construct health prober HTTP client");
                return;
            }
        };

        let policy = match SsrfPolicy::from_config(&cfg.health.ssrf) {
            Ok(p) => p,
            Err(err) => {
                warn!(error = %err, "invalid SSRF policy in health config");
                return;
            }
        };

        let concurrency = cfg.health.concurrency.max(1);
        let cfg_clone = Arc::clone(&cfg);

        let updates: Vec<TargetHealth> = stream::iter(targets)
            .map(|target| {
                let client_ref = client.clone();
                let policy_ref = policy.clone();
                let cfg_ref = Arc::clone(&cfg_clone);
                async move { probe_single_target(&client_ref, &policy_ref, &cfg_ref, &target).await }
            })
            .buffer_unordered(concurrency)
            .collect()
            .await;

        for update in updates {
            if !self.targets.contains_key(&update.id) {
                continue;
            }
            gauge!("autoland_health_probe_status", "target" => update.id.clone())
                .set(update.state.as_gauge());
            if let Some(ms) = update.latency_ms {
                histogram!("autoland_health_probe_duration_seconds", "target" => update.id.clone())
                    .record(ms as f64 / 1000.0);
            }

            let changed = self.statuses.get(&update.id).is_none_or(|prev| {
                prev.state != update.state
                    || prev.http_status != update.http_status
                    || prev.checked_at.is_none()
            });
            self.statuses.insert(update.id.clone(), update.clone());
            if changed {
                let _ = self.tx.send(update);
            }
        }
    }

    fn get_or_build_client(
        &self,
        config_store: &ConfigStore,
        cfg: &Config,
    ) -> Result<Client, reqwest::Error> {
        let key = (
            cfg.health.timeout_ms.max(200),
            cfg.health.follow_redirects,
            cfg.health.allow_tls_insecure,
        );
        {
            let guard = self
                .client_cache
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some((cached_key, cached_client)) = guard.as_ref()
                && *cached_key == key
            {
                return Ok(cached_client.clone());
            }
        }
        let built = build_probe_client(config_store, cfg)?;
        let mut guard = self
            .client_cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *guard = Some((key, built.clone()));
        Ok(built)
    }
}

/// Spawns the asynchronous background health prober task.
pub fn spawn_prober(
    config_store: ConfigStore,
    registry: HealthRegistry,
    shutdown: CancellationToken,
) {
    tokio::spawn(async move {
        loop {
            registry.probe_once(&config_store).await;

            let interval_secs = config_store.get().health.interval_secs.max(5);
            let sleep = tokio::time::sleep(Duration::from_secs(interval_secs));
            tokio::select! {
                () = sleep => {}
                () = registry.wait_for_trigger() => {
                    // Debounce bursts of catalog/target registrations into a single probe pass.
                    tokio::select! {
                        () = tokio::time::sleep(Duration::from_millis(250)) => {}
                        () = shutdown.cancelled() => {
                            debug!("health prober shutting down");
                            break;
                        }
                    }
                }
                () = shutdown.cancelled() => {
                    debug!("health prober shutting down");
                    break;
                }
            }
        }
    });
}

fn build_probe_client(config_store: &ConfigStore, cfg: &Config) -> Result<Client, reqwest::Error> {
    let resolver = Arc::new(SsrfSafeResolver::new(config_store.clone()));
    let redirect_policy = if cfg.health.follow_redirects {
        let store = config_store.clone();
        Policy::custom(move |attempt| {
            if attempt.previous().len() >= 5 {
                return attempt.stop();
            }
            if let Ok(policy) = SsrfPolicy::from_config(&store.get().health.ssrf)
                && validate_url_literal_ip(attempt.url(), &policy).is_err()
            {
                return attempt.error("redirect target blocked by SSRF policy");
            }
            attempt.follow()
        })
    } else {
        Policy::none()
    };

    Client::builder()
        .timeout(Duration::from_millis(cfg.health.timeout_ms.max(200)))
        .redirect(redirect_policy)
        .danger_accept_invalid_certs(cfg.health.allow_tls_insecure)
        .dns_resolver(resolver)
        .user_agent("autoland-health-prober/0.1")
        .build()
}

async fn probe_single_target(
    client: &Client,
    policy: &SsrfPolicy,
    cfg: &Config,
    target: &ProbeTarget,
) -> TargetHealth {
    if target.disabled {
        return TargetHealth {
            id: target.id.clone(),
            state: HealthState::Disabled,
            http_status: None,
            latency_ms: None,
            checked_at: Some(Utc::now()),
            message: Some("probing disabled".to_string()),
        };
    }

    let parsed = match Url::parse(&target.url) {
        Ok(u) => u,
        Err(err) => {
            warn!(target = %target.id, error = %err, "invalid health probe URL");
            return TargetHealth {
                id: target.id.clone(),
                state: HealthState::Down,
                http_status: None,
                latency_ms: None,
                checked_at: Some(Utc::now()),
                message: Some("invalid probe URL".to_string()),
            };
        }
    };

    if let Err(err) = validate_url_literal_ip(&parsed, policy) {
        warn!(target = %target.id, error = %err, "health probe blocked by SSRF policy");
        return TargetHealth {
            id: target.id.clone(),
            state: HealthState::Down,
            http_status: None,
            latency_ms: None,
            checked_at: Some(Utc::now()),
            message: Some("blocked by SSRF policy".to_string()),
        };
    }

    let expected = target
        .expected_statuses
        .as_deref()
        .unwrap_or(&cfg.health.expected_statuses);

    let start = Instant::now();
    match client.get(parsed).send().await {
        Ok(resp) => {
            let latency_ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
            let code = resp.status().as_u16();
            let is_expected = expected.contains(&code);
            let state = if !is_expected {
                HealthState::Down
            } else if latency_ms > cfg.health.degraded_threshold_ms {
                HealthState::Degraded
            } else {
                HealthState::Up
            };
            let message = if is_expected {
                None
            } else {
                Some(format!("unexpected HTTP status {code}"))
            };
            TargetHealth {
                id: target.id.clone(),
                state,
                http_status: Some(code),
                latency_ms: Some(latency_ms),
                checked_at: Some(Utc::now()),
                message,
            }
        }
        Err(err) => {
            let latency_ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
            debug!(target = %target.id, error = %err, "health probe request failed");
            TargetHealth {
                id: target.id.clone(),
                state: HealthState::Down,
                http_status: None,
                latency_ms: Some(latency_ms),
                checked_at: Some(Utc::now()),
                message: Some(sanitize_probe_error(&err).to_string()),
            }
        }
    }
}

fn sanitize_probe_error(err: &reqwest::Error) -> &'static str {
    let mut chain = String::new();
    let _ = write!(chain, "{err}");
    let mut cur = err.source();
    while let Some(src) = cur {
        let _ = write!(chain, " {src}");
        cur = src.source();
    }
    let lower = chain.to_ascii_lowercase();
    if lower.contains("ssrf") || lower.contains("blocked by ssrf") {
        "blocked by SSRF policy"
    } else if err.is_timeout() {
        "timeout"
    } else if err.is_redirect() {
        "redirect blocked or limit exceeded"
    } else if lower.contains("tls")
        || lower.contains("ssl")
        || lower.contains("certificate")
        || lower.contains("handshake")
    {
        "TLS error"
    } else if lower.contains("dns") || lower.contains("lookup") || lower.contains("resolve") {
        "DNS resolution failed"
    } else {
        "connection failed"
    }
}
