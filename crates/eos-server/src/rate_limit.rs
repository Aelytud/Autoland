use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

use dashmap::DashMap;

/// Per-user sliding-window rate limiter protecting expensive endpoints (`?refresh=true`, icon proxy).
#[derive(Clone, Default)]
pub struct UserRateLimiter {
    windows: Arc<DashMap<String, VecDeque<Instant>>>,
}

impl UserRateLimiter {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Checks whether `key` is within `max_per_minute`; returns `Err(retry_after_secs)` if exceeded.
    pub fn check_and_record(&self, key: &str, max_per_minute: u32) -> Result<(), u64> {
        if max_per_minute == 0 {
            return Ok(());
        }

        let now = Instant::now();
        let window = Duration::from_secs(60);
        if self.windows.len() > 1024 {
            self.windows.retain(|_, q| {
                q.back()
                    .is_some_and(|&latest| now.duration_since(latest) < window)
            });
        }
        let mut entry = self.windows.entry(key.to_string()).or_default();

        while let Some(&front) = entry.front() {
            if now.duration_since(front) >= window {
                entry.pop_front();
            } else {
                break;
            }
        }

        if entry.len() >= max_per_minute as usize {
            let retry_after = entry
                .front()
                .map(|&oldest| {
                    window
                        .saturating_sub(now.duration_since(oldest))
                        .as_secs()
                        .max(1)
                })
                .unwrap_or(1);
            return Err(retry_after);
        }

        entry.push_back(now);
        Ok(())
    }
}
