use std::time::{Duration, Instant};

use autoland_core::{Config, KetoWidgetMode};
use kronos_auth::Principal;
use metrics::{counter, histogram};
use reqwest::Client;
use reqwest::header::{HeaderName, HeaderValue};
use reqwest::redirect::Policy;
use serde::{Deserialize, Serialize};
use tracing::warn;

/// Summary of a Keto workspace surfaced on the Autoland start page.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct KetoWorkspaceSummary {
    pub name: String,
    pub template_ref: String,
    pub display_name: String,
    pub icon: Option<String>,
    pub phase: String,
    pub desired_state: String,
    pub stream_url: String,
    pub idle_shutdown_at: Option<String>,
}

/// Response returned by `GET /api/v1/widgets/keto`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct KetoWidgetResponse {
    pub enabled: bool,
    pub mode: KetoWidgetMode,
    pub available: bool,
    pub public_url: Option<String>,
    pub workspaces: Vec<KetoWorkspaceSummary>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawKetoWorkspace {
    name: String,
    #[serde(default)]
    spec: RawKetoSpec,
    #[serde(default)]
    status: RawKetoStatus,
    #[serde(default)]
    template: Option<RawKetoTemplate>,
    #[serde(default)]
    stream_url: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawKetoSpec {
    #[serde(default)]
    template_ref: String,
    #[serde(default)]
    desired_state: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawKetoStatus {
    #[serde(default)]
    phase: String,
    #[serde(default)]
    idle_shutdown_at: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawKetoTemplate {
    #[serde(default)]
    display_name: Option<String>,
    #[serde(default)]
    icon: Option<String>,
}

/// Resilient client fetching user workspace summaries from `keto-server` with strict timeout.
#[derive(Clone)]
pub struct KetoClient {
    http: Client,
}

impl Default for KetoClient {
    fn default() -> Self {
        Self::new()
    }
}

impl KetoClient {
    #[must_use]
    pub fn new() -> Self {
        let http = Client::builder()
            .redirect(Policy::none())
            .build()
            .unwrap_or_else(|_| Client::new());
        Self { http }
    }

    /// Queries Keto in `server-proxy` mode or returns `browser-direct` / disabled metadata.
    /// Always degrades gracefully (`available: false`, empty list) if Keto is unreachable.
    pub async fn fetch_widget(
        &self,
        principal: &Principal,
        cfg: &Config,
        request_id: Option<&str>,
    ) -> KetoWidgetResponse {
        let widget = &cfg.widgets.keto;
        if !widget.enabled {
            return KetoWidgetResponse {
                enabled: false,
                mode: widget.mode,
                available: false,
                public_url: widget.public_url.clone(),
                workspaces: Vec::new(),
            };
        }

        if widget.mode == KetoWidgetMode::BrowserDirect {
            return KetoWidgetResponse {
                enabled: true,
                mode: widget.mode,
                available: widget.public_url.is_some(),
                public_url: widget.public_url.clone(),
                workspaces: Vec::new(),
            };
        }

        let Some(base_url) = widget
            .base_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            return KetoWidgetResponse {
                enabled: true,
                mode: widget.mode,
                available: false,
                public_url: widget.public_url.clone(),
                workspaces: Vec::new(),
            };
        };

        let endpoint = format!("{}/api/v1/workspaces", base_url.trim_end_matches('/'));
        let mut req = self
            .http
            .get(&endpoint)
            .timeout(Duration::from_millis(widget.timeout_ms.max(200)));

        if let Some(val) = sanitize_header_value(&principal.username) {
            req = req.header("X-authentik-username", val);
        }
        if let Some(val) = sanitize_header_value(&principal.subject) {
            req = req.header("X-authentik-uid", val);
        }
        let groups_joined = principal.groups.join("|");
        if let Some(val) = sanitize_header_value(&groups_joined) {
            req = req.header("X-authentik-groups", val);
        }
        if let Some(ref email) = principal.email {
            if let Some(val) = sanitize_header_value(email) {
                req = req.header("X-authentik-email", val);
            } else {
                warn!("omitted Keto X-authentik-email header due to invalid characters");
            }
        }
        if let Some(rid) = request_id.map(str::trim).filter(|s| !s.is_empty())
            && let Ok(val) = HeaderValue::from_str(rid)
        {
            req = req.header("x-request-id", val);
        }

        if let Some(hdr_val) = widget.shared_secret.as_deref() {
            let trimmed_name = widget.shared_secret_header.trim();
            let trimmed_val = hdr_val.trim();
            match (
                HeaderName::from_bytes(trimmed_name.as_bytes()),
                HeaderValue::from_str(trimmed_val),
            ) {
                (Ok(name), Ok(val)) => {
                    req = req.header(name, val);
                }
                _ => {
                    warn!(
                        header = %trimmed_name,
                        "widgets.keto.shared_secret or shared_secret_header contains invalid HTTP header characters"
                    );
                }
            }
        }

        let started = Instant::now();
        let outcome = match req.send().await {
            Ok(resp) if resp.status().is_success() => match resp
                .json::<Vec<RawKetoWorkspace>>()
                .await
            {
                Ok(raw_list) => {
                    let mut summaries: Vec<KetoWorkspaceSummary> = raw_list
                        .into_iter()
                        .map(|ws| {
                            let display_name = ws
                                .template
                                .as_ref()
                                .and_then(|t| t.display_name.clone())
                                .filter(|s| !s.trim().is_empty())
                                .unwrap_or_else(|| ws.spec.template_ref.clone());
                            let icon = ws.template.and_then(|t| t.icon);
                            let stream_url = if !ws.stream_url.trim().is_empty() {
                                ws.stream_url
                            } else if let Some(ref pub_url) = widget.public_url {
                                format!("{}/workspace/{}", pub_url.trim_end_matches('/'), ws.name)
                            } else {
                                String::new()
                            };
                            KetoWorkspaceSummary {
                                name: ws.name,
                                template_ref: ws.spec.template_ref,
                                display_name,
                                icon,
                                phase: ws.status.phase,
                                desired_state: ws.spec.desired_state,
                                stream_url,
                                idle_shutdown_at: ws.status.idle_shutdown_at,
                            }
                        })
                        .collect();

                    // Surface running/ready workspaces first
                    summaries.sort_by(|a, b| {
                        let rank = |s: &KetoWorkspaceSummary| match s.phase.as_str() {
                            "Ready" => 0_u8,
                            "Starting" | "PullingImage" | "Pending" => 1,
                            _ => 2,
                        };
                        rank(a).cmp(&rank(b)).then_with(|| a.name.cmp(&b.name))
                    });

                    counter!("autoland_keto_widget_requests_total", "outcome" => "ok").increment(1);
                    KetoWidgetResponse {
                        enabled: true,
                        mode: widget.mode,
                        available: true,
                        public_url: widget.public_url.clone(),
                        workspaces: summaries,
                    }
                }
                Err(err) => {
                    warn!(error = %err, "failed to decode Keto workspaces response");
                    counter!("autoland_keto_widget_requests_total", "outcome" => "decode_error")
                        .increment(1);
                    unavailable_keto(widget.mode, widget.public_url.clone())
                }
            },
            Ok(resp) => {
                warn!(status = %resp.status(), "Keto API returned non-success status");
                counter!("autoland_keto_widget_requests_total", "outcome" => "http_error")
                    .increment(1);
                unavailable_keto(widget.mode, widget.public_url.clone())
            }
            Err(err) => {
                warn!(error = %err, "Keto API unreachable; degrading widget gracefully");
                counter!("autoland_keto_widget_requests_total", "outcome" => "transport_error")
                    .increment(1);
                unavailable_keto(widget.mode, widget.public_url.clone())
            }
        };
        histogram!("autoland_keto_widget_request_duration_seconds")
            .record(started.elapsed().as_secs_f64());
        outcome
    }
}

fn sanitize_header_value(raw: &str) -> Option<HeaderValue> {
    if let Ok(val) = HeaderValue::from_str(raw) {
        return Some(val);
    }
    let cleaned: String = raw.chars().filter(|c| matches!(c, ' '..='~')).collect();
    if cleaned.is_empty() {
        None
    } else {
        HeaderValue::from_str(&cleaned).ok()
    }
}

fn unavailable_keto(mode: KetoWidgetMode, public_url: Option<String>) -> KetoWidgetResponse {
    KetoWidgetResponse {
        enabled: true,
        mode,
        available: false,
        public_url,
        workspaces: Vec::new(),
    }
}
