use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use arc_swap::ArcSwap;
use sha2::{Digest, Sha256};
use tokio::sync::watch;
use tracing::{error, info};

use crate::model::AppConfig;
use crate::validation::ConfigError;

/// Outcome emitted when the file watcher attempts to reload configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReloadOutcome {
    Reloaded,
    Failed,
}

/// Thread-safe, atomically swappable store for [`AppConfig`].
#[derive(Clone)]
pub struct ConfigStore {
    inner: Arc<ArcSwap<AppConfig>>,
}

impl ConfigStore {
    #[must_use]
    pub fn new(initial: AppConfig) -> Self {
        Self {
            inner: Arc::new(ArcSwap::from_pointee(initial)),
        }
    }

    /// Returns a lock-free snapshot of the current [`AppConfig`].
    #[must_use]
    pub fn current(&self) -> Arc<AppConfig> {
        self.inner.load_full()
    }

    /// Atomically replaces the active configuration.
    pub fn swap(&self, next: AppConfig) {
        self.inner.store(Arc::new(next));
    }

    /// Reloads, applies env overrides, validates, and swaps config from `path`.
    pub fn reload_from_file(&self, path: &std::path::Path) -> Result<Arc<AppConfig>, ConfigError> {
        let next = AppConfig::load_from_file(path)?;
        let arc = Arc::new(next);
        self.inner.store(Arc::clone(&arc));
        Ok(arc)
    }
}

/// Spawns a background polling watcher for `path` (ConfigMap symlink-swap safe).
pub fn spawn_config_watcher<F>(
    path: PathBuf,
    store: ConfigStore,
    poll_interval: Duration,
    mut shutdown: watch::Receiver<bool>,
    mut on_reload: F,
) where
    F: FnMut(ReloadOutcome) + Send + 'static,
{
    let mut last_hash = file_sha256(&path);
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(poll_interval);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        // Consume initial immediate tick
        ticker.tick().await;

        loop {
            tokio::select! {
                _ = ticker.tick() => {
                    let Some(current_hash) = file_sha256(&path) else {
                        continue;
                    };
                    if last_hash.as_ref() == Some(&current_hash) {
                        continue;
                    }
                    last_hash = Some(current_hash);
                    match store.reload_from_file(&path) {
                        Ok(_) => {
                            info!(path = %path.display(), "hot-reloaded autoland configuration");
                            on_reload(ReloadOutcome::Reloaded);
                        }
                        Err(err) => {
                            error!(
                                path = %path.display(),
                                error = %err,
                                "rejected invalid configuration update; retaining previous active config"
                            );
                            on_reload(ReloadOutcome::Failed);
                        }
                    }
                }
                res = shutdown.changed() => {
                    if res.is_err() || *shutdown.borrow() {
                        break;
                    }
                }
            }
        }
    });
}

fn file_sha256(path: &std::path::Path) -> Option<[u8; 32]> {
    let bytes = std::fs::read(path).ok()?;
    let digest = Sha256::digest(&bytes);
    Some(digest.into())
}
