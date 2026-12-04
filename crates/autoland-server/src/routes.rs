use std::collections::{BTreeMap, HashSet};
use std::convert::Infallible;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use autoland_auth::{AuthError, AuthUser, AuthenticatedUser, Principal};
use autoland_authentik::{
    AuthentikError, MergedCatalog, PortalApp, PortalGroup, merge_portal_catalog,
};
use autoland_config::{AuthMode, ClockFormat, DensityMode, KetoWidgetMode};
use autoland_health::{ProbeTarget, TargetHealth};
use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_SECURITY_POLICY, CONTENT_TYPE, RETRY_AFTER};
use axum::http::{HeaderName, HeaderValue, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use chrono::{DateTime, Utc};
use dashmap::DashMap;
use futures::stream;
use metrics::{counter, gauge};
use serde::{Deserialize, Serialize};
use tokio_stream::StreamExt as _;
use tokio_stream::wrappers::BroadcastStream;

use crate::keto::KetoWidgetResponse;
use crate::state::AppState;

const X_CONTENT_TYPE_OPTIONS: HeaderName = HeaderName::from_static("x-content-type-options");
const X_ACCEL_BUFFERING: HeaderName = HeaderName::from_static("x-accel-buffering");

/// Structured API error mapped cleanly to HTTP responses.
#[derive(Debug)]
pub enum ApiError {
    Auth(AuthError),
    Authentik(AuthentikError),
    NotFound(String),
    RateLimited { retry_after: u64 },
}

impl From<AuthError> for ApiError {
    fn from(err: AuthError) -> Self {
        Self::Auth(err)
    }
}

impl From<AuthentikError> for ApiError {
    fn from(err: AuthentikError) -> Self {
        Self::Authentik(err)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        match self {
            Self::Auth(err) => err.into_response(),
            Self::Authentik(AuthentikError::MissingCredentials(msg)) => {
                AuthError::Unauthenticated(msg).into_response()
            }
            Self::Authentik(AuthentikError::Icon { status, message }) => {
                let code = StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_GATEWAY);
                (
                    code,
                    Json(serde_json::json!({
                        "error": "icon_error",
                        "message": message
                    })),
                )
                    .into_response()
            }
            Self::Authentik(err) => (
                StatusCode::BAD_GATEWAY,
                Json(serde_json::json!({
                    "error": "authentik_error",
                    "message": err.to_string()
                })),
            )
                .into_response(),
            Self::NotFound(msg) => (
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({
                    "error": "not_found",
                    "message": msg
                })),
            )
                .into_response(),
            Self::RateLimited { retry_after } => {
                let mut resp = (
                    StatusCode::TOO_MANY_REQUESTS,
                    Json(serde_json::json!({
                        "error": "rate_limited",
                        "message": format!("rate limit exceeded; retry in {retry_after}s")
                    })),
                )
                    .into_response();
                if let Ok(val) = HeaderValue::from_str(&retry_after.to_string()) {
                    resp.headers_mut().insert(RETRY_AFTER, val);
                }
                resp
            }
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeResponse {
    pub principal: Principal,
    pub auth_mode: AuthMode,
    pub portal: PortalMetadataDto,
    pub widgets: WidgetMetadataDto,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalMetadataDto {
    pub title: String,
    pub subtitle: String,
    pub default_density: DensityMode,
    pub authentik_user_settings_url: Option<String>,
    pub authentik_admin_url: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WidgetMetadataDto {
    pub greeting_enabled: bool,
    pub clock_format: ClockFormat,
    pub show_stats_summary: bool,
    pub keto: KetoWidgetMetaDto,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KetoWidgetMetaDto {
    pub enabled: bool,
    pub mode: KetoWidgetMode,
    pub public_url: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortalResponse {
    pub apps: Vec<PortalApp>,
    pub groups: Vec<PortalGroup>,
    pub health: BTreeMap<String, TargetHealth>,
    pub health_enabled: bool,
    pub refreshed_at: DateTime<Utc>,
}

#[derive(Deserialize)]
pub struct PortalQuery {
    #[serde(default)]
    pub refresh: bool,
}

#[derive(Deserialize)]
pub struct IconQuery {
    #[serde(default)]
    pub theme: Option<String>,
}

/// `GET /healthz` – Liveness probe.
pub async fn healthz() -> impl IntoResponse {
    (StatusCode::OK, Json(serde_json::json!({ "status": "ok" })))
}

/// `GET /readyz` – Readiness probe verifying valid configuration.
pub async fn readyz(State(state): State<AppState>) -> impl IntoResponse {
    let cfg = state.config_store.current();
    match cfg.validate() {
        Ok(()) => (
            StatusCode::OK,
            Json(serde_json::json!({ "status": "ready" })),
        ),
        Err(err) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(serde_json::json!({
                "status": "not_ready",
                "error": err.to_string(),
            })),
        ),
    }
}

/// `GET /metrics` – Prometheus exposition metrics.
pub async fn metrics_handler(State(state): State<AppState>) -> impl IntoResponse {
    state.metrics_handle.render()
}

/// `GET /api/v1/me` – Authenticated user profile, auth mode, and portal/widget settings.
pub async fn get_me(State(state): State<AppState>, AuthUser(user): AuthUser) -> Json<MeResponse> {
    let cfg = state.config_store.current();
    let is_admin = user_is_admin(&cfg.auth.admin_groups, &cfg, &user.principal);
    Json(MeResponse {
        principal: user.principal,
        auth_mode: user.auth_mode,
        portal: PortalMetadataDto {
            title: cfg.portal.title.clone(),
            subtitle: cfg.portal.subtitle.clone(),
            default_density: cfg.portal.default_density,
            authentik_user_settings_url: cfg.portal.authentik_user_settings_url.clone(),
            authentik_admin_url: if is_admin {
                cfg.portal.authentik_admin_url.clone()
            } else {
                None
            },
        },
        widgets: WidgetMetadataDto {
            greeting_enabled: cfg.widgets.greeting.enabled,
            clock_format: cfg.widgets.greeting.clock_format,
            show_stats_summary: cfg.widgets.greeting.show_stats_summary,
            keto: KetoWidgetMetaDto {
                enabled: cfg.widgets.keto.enabled,
                mode: cfg.widgets.keto.mode,
                public_url: cfg.widgets.keto.public_url.clone(),
            },
        },
    })
}

fn user_is_admin(
    admin_groups: &[String],
    _cfg: &autoland_config::AppConfig,
    principal: &Principal,
) -> bool {
    principal.is_admin
        || principal
            .groups
            .iter()
            .any(|g| admin_groups.iter().any(|ag| ag == g))
}

/// `GET /api/v1/portal` – Returns authorized Authentik applications merged with YAML overlays & bookmarks.
pub async fn get_portal(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Query(query): Query<PortalQuery>,
) -> Result<Json<PortalResponse>, ApiError> {
    let cfg = state.config_store.current();
    if query.refresh
        && let Err(retry_after) = state.rate_limiter.check_and_record(
            &format!("refresh:{}", user.principal.uid),
            cfg.server.refresh_rate_limit_per_min,
        )
    {
        counter!("autoland_rate_limit_rejections_total", "endpoint" => "portal_refresh")
            .increment(1);
        return Err(ApiError::RateLimited { retry_after });
    }

    let merged = resolve_user_catalog(&state, &user, query.refresh).await?;
    let allowed_ids: HashSet<String> = merged.apps.iter().map(|a| a.id.clone()).collect();
    let health = if cfg.health.enabled {
        state.health.snapshot_for_ids(&allowed_ids)
    } else {
        BTreeMap::new()
    };

    Ok(Json(PortalResponse {
        apps: merged.apps,
        groups: merged.groups,
        health,
        health_enabled: cfg.health.enabled,
        refreshed_at: Utc::now(),
    }))
}

/// `GET /api/v1/icons/{slug}` – Serves proxied, cached, and SVG-sandboxed icons strictly for authorized apps.
pub async fn get_icon(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(slug): Path<String>,
    Query(query): Query<IconQuery>,
) -> Result<Response, ApiError> {
    let cfg = state.config_store.current();
    if let Err(retry_after) = state.rate_limiter.check_and_record(
        &format!("icon:{}", user.principal.uid),
        cfg.server.icon_rate_limit_per_min,
    ) {
        counter!("autoland_rate_limit_rejections_total", "endpoint" => "icons").increment(1);
        return Err(ApiError::RateLimited { retry_after });
    }

    let merged = resolve_user_catalog(&state, &user, false).await?;
    let Some(raw_icon) = merged.icon_sources.get(&slug) else {
        return Err(ApiError::NotFound(format!(
            "icon for '{slug}' not found or unauthorized"
        )));
    };

    let theme = query.theme.as_deref().unwrap_or("dark");
    let asset = state.icon_proxy.fetch_icon(raw_icon, theme, &cfg).await?;

    let mut resp = (StatusCode::OK, asset.bytes).into_response();
    let headers = resp.headers_mut();
    if let Ok(ct) = HeaderValue::from_str(&asset.content_type) {
        headers.insert(CONTENT_TYPE, ct);
    }
    headers.insert(X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    headers.insert(
        CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=300"),
    );
    if asset.is_svg {
        headers.insert(
            CONTENT_SECURITY_POLICY,
            HeaderValue::from_static("default-src 'none'; sandbox"),
        );
    }
    Ok(resp)
}

/// `GET /api/v1/status` – Returns health status snapshots strictly filtered to the signed-in user's authorized apps.
pub async fn get_status(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Json<BTreeMap<String, TargetHealth>>, ApiError> {
    let cfg = state.config_store.current();
    if !cfg.health.enabled {
        return Ok(Json(BTreeMap::new()));
    }
    let merged = resolve_user_catalog(&state, &user, false).await?;
    let allowed_ids: HashSet<String> = merged.apps.iter().map(|a| a.id.clone()).collect();
    Ok(Json(state.health.snapshot_for_ids(&allowed_ids)))
}

const MAX_SSE_PER_USER: usize = 5;

struct SseClientGuard {
    uid: String,
    per_user: Arc<DashMap<String, usize>>,
    total: Arc<AtomicUsize>,
}

impl Drop for SseClientGuard {
    fn drop(&mut self) {
        if let Some(mut count) = self.per_user.get_mut(&self.uid) {
            if *count <= 1 {
                drop(count);
                self.per_user.remove(&self.uid);
            } else {
                *count -= 1;
            }
        }
        let active = self.total.fetch_sub(1, Ordering::Relaxed).saturating_sub(1);
        gauge!("autoland_sse_active_clients").set(active as f64);
    }
}

/// `GET /api/v1/status/events` – Real-time SSE stream of health status updates filtered strictly per user.
pub async fn sse_status_events(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Result<Response, ApiError> {
    {
        let mut count = state
            .sse_per_user
            .entry(user.principal.uid.clone())
            .or_insert(0);
        if *count >= MAX_SSE_PER_USER {
            return Err(ApiError::RateLimited { retry_after: 5 });
        }
        *count += 1;
    }
    let active = state.sse_total.fetch_add(1, Ordering::Relaxed) + 1;
    gauge!("autoland_sse_active_clients").set(active as f64);
    let guard = Arc::new(SseClientGuard {
        uid: user.principal.uid.clone(),
        per_user: state.sse_per_user.clone(),
        total: state.sse_total.clone(),
    });

    let merged = resolve_user_catalog(&state, &user, false).await?;
    let allowed_ids: HashSet<String> = merged.apps.iter().map(|a| a.id.clone()).collect();
    let cfg = state.config_store.current();
    let initial_snapshot = if cfg.health.enabled {
        state.health.snapshot_for_ids(&allowed_ids)
    } else {
        BTreeMap::new()
    };

    let initial_event = match Event::default()
        .event("snapshot")
        .json_data(&initial_snapshot)
    {
        Ok(ev) => ev,
        Err(_) => Event::default().event("snapshot").data("{}"),
    };

    let rx = state.health.subscribe();
    let updates = BroadcastStream::new(rx).filter_map(move |item| {
        let _keep = &guard;
        match item {
            Ok(update) if allowed_ids.contains(&update.id) => Event::default()
                .event("update")
                .json_data(&update)
                .ok()
                .map(Ok),
            _ => None,
        }
    });

    let stream = stream::once(async move { Ok::<Event, Infallible>(initial_event) }).chain(updates);

    let mut resp = Sse::new(stream)
        .keep_alive(
            KeepAlive::new()
                .interval(Duration::from_secs(15))
                .text("keepalive"),
        )
        .into_response();
    resp.headers_mut()
        .insert(X_ACCEL_BUFFERING, HeaderValue::from_static("no"));
    Ok(resp)
}

/// `GET /api/v1/widgets/keto` – Optional bridge to active Keto Workspaces for the signed-in user.
pub async fn get_keto_widget(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Json<KetoWidgetResponse> {
    let cfg = state.config_store.current();
    let resp = state.keto.fetch_widget(&user.principal, &cfg).await;
    Json(resp)
}

async fn resolve_user_catalog(
    state: &AppState,
    user: &AuthenticatedUser,
    force_refresh: bool,
) -> Result<MergedCatalog, ApiError> {
    let cfg = state.config_store.current();
    let raw_apps = state
        .authentik
        .fetch_user_applications(user, &cfg, force_refresh)
        .await?;
    let merged = merge_portal_catalog(raw_apps, &user.principal, &cfg);

    if cfg.health.enabled {
        let probe_targets: Vec<ProbeTarget> = merged
            .apps
            .iter()
            .filter_map(|app| {
                let url = app.probe_url.as_ref()?.trim();
                if url.is_empty() {
                    return None;
                }
                Some(ProbeTarget {
                    id: app.id.clone(),
                    url: url.to_string(),
                    expected_statuses: app.probe_expected_status.clone(),
                    disabled: app.probe_disabled,
                    is_static: app.source == autoland_authentik::AppSource::Bookmark
                        || cfg
                            .overrides
                            .apps
                            .get(&app.slug)
                            .and_then(|o| o.probe_url.as_ref())
                            .is_some(),
                    last_seen: Instant::now(),
                })
            })
            .collect();
        state.health.register_targets(probe_targets);
    }

    Ok(merged)
}
