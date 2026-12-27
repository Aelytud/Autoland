use std::collections::{BTreeMap, HashSet};
use std::convert::Infallible;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use autoland_authentik::{
    AuthentikError, MergedCatalog, PortalApp, PortalGroup, merge_portal_catalog,
};
use autoland_core::{ClockFormat, DensityMode, KetoWidgetMode, PERM_APPS_READ, PERM_APPS_REFRESH};
use autoland_health::{ProbeTarget, TargetHealth};
use axum::Extension;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::header::{
    CACHE_CONTROL, CONTENT_SECURITY_POLICY, CONTENT_TYPE, X_CONTENT_TYPE_OPTIONS,
};
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use chrono::{DateTime, Utc};
use dashmap::DashMap;
use futures::stream;
use kronos_auth::{OidcAccessToken, Principal};
use kronos_http::{ApiError, ApiResult, Json, Path, Query};
use metrics::{counter, gauge};
use serde::{Deserialize, Serialize};
use tokio_stream::StreamExt as _;
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::wrappers::errors::BroadcastStreamRecvError;

use crate::guides::{GuideEntryDto, GuideStore, GuidesResponse, UpsertGuideRequest};
use crate::home::{HomeResponse, PictureResponse};
use crate::keto::KetoWidgetResponse;
use crate::state::AppState;

const X_ACCEL_BUFFERING: HeaderName = HeaderName::from_static("x-accel-buffering");

/// The user's Authentik access token, present after an OIDC login.
type AccessToken = Option<Extension<OidcAccessToken>>;

fn authentik_error(err: AuthentikError) -> ApiError {
    match err {
        AuthentikError::MissingCredentials(msg) => {
            ApiError::new(StatusCode::UNAUTHORIZED, "authentik_credentials_required").detail(msg)
        }
        AuthentikError::Forbidden(msg) => ApiError::forbidden(msg),
        AuthentikError::Icon { status, message } => ApiError::new(
            StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_GATEWAY),
            "icon_error",
        )
        .detail(message),
        AuthentikError::Configuration(msg) => ApiError::internal(anyhow::anyhow!(msg)),
        other => ApiError::bad_gateway("Authentik is unavailable").source(other),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsResponse {
    pub portal: PortalMetadataDto,
    pub widgets: WidgetMetadataDto,
    pub rbac_persistent: bool,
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
    /// Widgets that need the server and are set up for this person.
    pub available: Vec<&'static str>,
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
    pub guides: Vec<GuideEntryDto>,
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

/// UI settings for the portal (title, widgets). The user itself comes from `/api/v1/auth/me`.
pub async fn get_settings(
    State(state): State<AppState>,
    principal: Principal,
) -> Json<SettingsResponse> {
    let cfg = state.config.get();
    Json(SettingsResponse {
        portal: PortalMetadataDto {
            title: cfg.portal.title.clone(),
            subtitle: cfg.portal.subtitle.clone(),
            default_density: cfg.portal.default_density,
            authentik_user_settings_url: cfg.portal.authentik_user_settings_url.clone(),
            authentik_admin_url: principal
                .is_admin()
                .then(|| cfg.portal.authentik_admin_url.clone())
                .flatten(),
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
            available: [
                ("weather", cfg.widgets.weather.enabled),
                ("feed", cfg.widgets.feeds.enabled),
                (
                    "cluster",
                    principal.is_admin() && cfg.widgets.cluster.metrics_url.is_some(),
                ),
            ]
            .into_iter()
            .filter_map(|(name, is_available)| is_available.then_some(name))
            .collect(),
        },
        rbac_persistent: cfg.rbac_store_path.is_some(),
    })
}

pub async fn get_portal(
    State(state): State<AppState>,
    principal: Principal,
    token: AccessToken,
    Query(query): Query<PortalQuery>,
) -> ApiResult<Json<PortalResponse>> {
    principal.require_permission(PERM_APPS_READ)?;
    if query.refresh {
        principal.require_permission(PERM_APPS_REFRESH)?;
    }
    let cfg = state.config.get();
    if query.refresh
        && let Err(retry_after) = state.rate_limiter.check_and_record(
            &format!("refresh:{}", principal.subject),
            cfg.limits.portal_refresh_per_min,
        )
    {
        counter!("autoland_rate_limit_rejections_total", "endpoint" => "portal_refresh")
            .increment(1);
        return Err(ApiError::too_many_requests(retry_after));
    }

    let merged = resolve_user_catalog(&state, &principal, token, query.refresh).await?;
    let allowed_ids: HashSet<String> = merged.apps.iter().map(|a| a.id.clone()).collect();
    let health = if cfg.health.enabled {
        state.health.snapshot_for_ids(&allowed_ids)
    } else {
        BTreeMap::new()
    };

    let mut guides = state.guides.visible_for(&principal, true).await;
    // A pointer to an app that this person may not open leads nowhere.
    if !GuideStore::can_manage(&principal) {
        guides.retain(|g| {
            g.app_slug.as_ref().is_none_or(|slug| {
                merged
                    .apps
                    .iter()
                    .any(|a| a.slug.eq_ignore_ascii_case(slug))
            })
        });
    }

    Ok(Json(PortalResponse {
        apps: merged.apps,
        groups: merged.groups,
        guides,
        health,
        health_enabled: cfg.health.enabled,
        refreshed_at: Utc::now(),
    }))
}

/// `GET /api/v1/icons/{slug}` – Serves proxied, cached, and SVG-sandboxed icons strictly for authorized apps.
pub async fn get_icon(
    State(state): State<AppState>,
    principal: Principal,
    token: AccessToken,
    Path(slug): Path<String>,
    Query(query): Query<IconQuery>,
) -> ApiResult<Response> {
    principal.require_permission(PERM_APPS_READ)?;
    let cfg = state.config.get();
    let merged = resolve_user_catalog(&state, &principal, token, false).await?;
    let Some(raw_icon) = merged.icon_sources.get(&slug) else {
        return Err(ApiError::not_found(format!(
            "icon for '{slug}' not found or unauthorized"
        )));
    };

    let theme = query.theme.as_deref().unwrap_or("dark");
    let asset = if let Some(cached) = state.icon_proxy.get_cached(raw_icon, theme, &cfg) {
        cached
    } else {
        if let Err(retry_after) = state.rate_limiter.check_and_record(
            &format!("icon:{}", principal.subject),
            cfg.limits.icons_per_min,
        ) {
            counter!("autoland_rate_limit_rejections_total", "endpoint" => "icons").increment(1);
            return Err(ApiError::too_many_requests(retry_after));
        }
        state
            .icon_proxy
            .fetch_icon(raw_icon, theme, &cfg)
            .await
            .map_err(authentik_error)?
    };

    let mut resp = (StatusCode::OK, asset.bytes).into_response();
    let headers = resp.headers_mut();
    if let Ok(ct) = HeaderValue::from_str(&asset.content_type) {
        headers.insert(CONTENT_TYPE, ct);
    }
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
    principal: Principal,
    token: AccessToken,
) -> ApiResult<Json<BTreeMap<String, TargetHealth>>> {
    principal.require_permission(PERM_APPS_READ)?;
    let cfg = state.config.get();
    if !cfg.health.enabled {
        return Ok(Json(BTreeMap::new()));
    }
    let merged = resolve_user_catalog(&state, &principal, token, false).await?;
    let allowed_ids: HashSet<String> = merged.apps.iter().map(|a| a.id.clone()).collect();
    Ok(Json(state.health.snapshot_for_ids(&allowed_ids)))
}

const MAX_SSE_PER_USER: usize = 5;
const MAX_SSE_TOTAL: usize = 500;

struct SseClientGuard {
    uid: String,
    per_user: Arc<DashMap<String, usize>>,
    total: Arc<AtomicUsize>,
}

impl Drop for SseClientGuard {
    fn drop(&mut self) {
        self.per_user.remove_if_mut(&self.uid, |_, count| {
            if *count <= 1 {
                true
            } else {
                *count -= 1;
                false
            }
        });
        let active = self.total.fetch_sub(1, Ordering::AcqRel).saturating_sub(1);
        gauge!("autoland_sse_active_clients").set(active as f64);
    }
}

/// `GET /api/v1/status/events` – Real-time SSE stream of health status updates filtered strictly per user.
pub async fn sse_status_events(
    State(state): State<AppState>,
    principal: Principal,
    token: AccessToken,
) -> ApiResult<Response> {
    principal.require_permission(PERM_APPS_READ)?;
    if !state.config.get().health.enabled {
        return Err(
            ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "health_disabled")
                .detail("health probing is disabled"),
        );
    }

    let Ok(prev_total) = state
        .sse_total
        .try_update(Ordering::AcqRel, Ordering::Acquire, |cur| {
            (cur < MAX_SSE_TOTAL).then_some(cur + 1)
        })
    else {
        return Err(ApiError::too_many_requests(5));
    };

    {
        let mut count = state
            .sse_per_user
            .entry(principal.subject.clone())
            .or_insert(0);
        if *count >= MAX_SSE_PER_USER {
            state.sse_total.fetch_sub(1, Ordering::AcqRel);
            return Err(ApiError::too_many_requests(5));
        }
        *count += 1;
    }
    gauge!("autoland_sse_active_clients").set((prev_total + 1) as f64);
    let guard = Arc::new(SseClientGuard {
        uid: principal.subject.clone(),
        per_user: state.sse_per_user.clone(),
        total: state.sse_total.clone(),
    });

    let merged = resolve_user_catalog(&state, &principal, token, false).await?;
    let allowed_ids: HashSet<String> = merged.apps.iter().map(|a| a.id.clone()).collect();

    // Subscribe BEFORE snapshotting so updates emitted during snapshot construction are not missed.
    let rx = state.health.subscribe();
    let initial_snapshot = state.health.snapshot_for_ids(&allowed_ids);

    let initial_event = match Event::default()
        .event("snapshot")
        .json_data(&initial_snapshot)
    {
        Ok(ev) => ev,
        Err(_) => Event::default().event("snapshot").data("{}"),
    };

    let health_for_stream = state.health.clone();
    let updates = BroadcastStream::new(rx).filter_map(move |item| {
        let _keep = &guard;
        match item {
            Ok(update) if allowed_ids.contains(&update.id) => Event::default()
                .event("update")
                .json_data(&update)
                .ok()
                .map(Ok),
            Err(BroadcastStreamRecvError::Lagged(skipped)) => {
                tracing::debug!(
                    skipped,
                    "SSE client lagged; re-emitting full health snapshot"
                );
                let snap = health_for_stream.snapshot_for_ids(&allowed_ids);
                Some(Ok(Event::default()
                    .event("snapshot")
                    .json_data(&snap)
                    .unwrap_or_else(|_| {
                        Event::default().event("snapshot").data("{}")
                    })))
            }
            _ => None,
        }
    });

    let stream = futures::StreamExt::take_until(
        stream::once(async move { Ok::<Event, Infallible>(initial_event) }).chain(updates),
        state.shutdown.clone().cancelled_owned(),
    );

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
    principal: Principal,
    headers: HeaderMap,
) -> ApiResult<Json<KetoWidgetResponse>> {
    principal.require_permission(PERM_APPS_READ)?;
    let cfg = state.config.get();
    let request_id = headers.get("x-request-id").and_then(|v| v.to_str().ok());
    let resp = state.keto.fetch_widget(&principal, &cfg, request_id).await;
    Ok(Json(resp))
}

/// `GET /api/v1/home` – How the signed-in person set up their start page.
pub async fn get_home(
    State(state): State<AppState>,
    principal: Principal,
) -> ApiResult<Json<HomeResponse>> {
    principal.require_permission(PERM_APPS_READ)?;
    Ok(Json(state.homes.load(&principal).await?))
}

/// `PUT /api/v1/home` – Replaces it.
pub async fn put_home(
    State(state): State<AppState>,
    principal: Principal,
    Json(home): Json<serde_json::Value>,
) -> ApiResult<StatusCode> {
    principal.require_permission(PERM_APPS_READ)?;
    state.homes.save(&principal, &home).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Pictures one person may upload per minute.
const PICTURES_PER_MIN: u32 = 20;

/// `POST /api/v1/home/pictures` – Keeps a picture of the person's own, sent as the body.
pub async fn add_picture(
    State(state): State<AppState>,
    principal: Principal,
    bytes: Bytes,
) -> ApiResult<Json<PictureResponse>> {
    principal.require_permission(PERM_APPS_READ)?;
    state
        .rate_limiter
        .check_and_record(&format!("pictures:{}", principal.subject), PICTURES_PER_MIN)
        .map_err(ApiError::too_many_requests)?;
    Ok(Json(
        state.homes.add_picture(&principal, bytes.into()).await?,
    ))
}

/// `GET /api/v1/home/pictures/{id}` – One of the person's own pictures.
pub async fn get_picture(
    State(state): State<AppState>,
    principal: Principal,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    principal.require_permission(PERM_APPS_READ)?;
    let picture = state.homes.picture(&principal, &id).await?;
    Ok((
        [
            (CONTENT_TYPE, picture.content_type),
            (CACHE_CONTROL, "private, max-age=31536000, immutable"),
            (X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        picture.bytes,
    )
        .into_response())
}

/// Requests of one person per minute that make the server ask someone else.
const WIDGET_REQUESTS_PER_MIN: u32 = 120;

fn may_ask(state: &AppState, principal: &Principal, enabled: bool) -> ApiResult<()> {
    principal.require_permission(PERM_APPS_READ)?;
    if !enabled {
        return Err(ApiError::not_found("this widget is switched off"));
    }
    state
        .rate_limiter
        .check_and_record(
            &format!("widgets:{}", principal.subject),
            WIDGET_REQUESTS_PER_MIN,
        )
        .map_err(ApiError::too_many_requests)
}

#[derive(Deserialize)]
pub struct PlacesQuery {
    pub q: String,
}

/// `GET /api/v1/widgets/places?q=` – Towns for the weather widget.
pub async fn get_places(
    State(state): State<AppState>,
    principal: Principal,
    Query(query): Query<PlacesQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let cfg = state.config.get();
    may_ask(&state, &principal, cfg.widgets.weather.enabled)?;
    Ok(Json(state.widgets.places(&cfg, &query.q).await?))
}

#[derive(Deserialize)]
pub struct WeatherQuery {
    pub lat: f64,
    pub lon: f64,
}

/// `GET /api/v1/widgets/weather?lat=&lon=` – Now, the next hours and the next days.
pub async fn get_weather(
    State(state): State<AppState>,
    principal: Principal,
    Query(query): Query<WeatherQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let cfg = state.config.get();
    may_ask(&state, &principal, cfg.widgets.weather.enabled)?;
    Ok(Json(
        state.widgets.weather(&cfg, query.lat, query.lon).await?,
    ))
}

#[derive(Deserialize)]
pub struct FeedQuery {
    pub url: String,
}

/// `GET /api/v1/widgets/feed?url=` – Headlines of a feed on the internet.
pub async fn get_feed(
    State(state): State<AppState>,
    principal: Principal,
    Query(query): Query<FeedQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let cfg = state.config.get();
    may_ask(&state, &principal, cfg.widgets.feeds.enabled)?;
    Ok(Json(state.widgets.feed(&query.url).await?))
}

/// `GET /api/v1/widgets/cluster` – Load of the nodes, space and alerts. Admins only.
pub async fn get_cluster(
    State(state): State<AppState>,
    principal: Principal,
) -> ApiResult<Json<serde_json::Value>> {
    if !principal.is_admin() {
        return Err(ApiError::forbidden(
            "The state of the cluster is for admins",
        ));
    }
    let cfg = state.config.get();
    may_ask(&state, &principal, true)?;
    Ok(Json(state.widgets.cluster(&cfg).await?))
}

#[derive(Deserialize)]
pub struct GuidesQuery {
    #[serde(default)]
    pub all: bool,
}

/// `GET /api/v1/guides` – Lists per-group "Where does it go?" guides visible to the caller (or all for admins with `?all=true`).
pub async fn get_guides(
    State(state): State<AppState>,
    principal: Principal,
    Query(query): Query<GuidesQuery>,
) -> ApiResult<Json<GuidesResponse>> {
    principal.require_permission(PERM_APPS_READ)?;
    let guides = if query.all && GuideStore::can_manage(&principal) {
        state.guides.list_all().await
    } else {
        state.guides.visible_for(&principal, false).await
    };
    let mut group_names: std::collections::BTreeSet<_> = principal.groups.iter().cloned().collect();
    // The names of all other groups are only for those who assign guides to them.
    if GuideStore::can_manage(&principal) {
        if let Ok(rbac_groups) = state.rbac.list_groups().await {
            group_names.extend(rbac_groups.into_iter().map(|g| g.name));
        }
        for entry in state.guides.list_all().await {
            group_names.extend(entry.groups);
        }
    }
    Ok(Json(GuidesResponse {
        guides,
        persistent: state.guides.is_persistent(),
        available_groups: group_names.into_iter().collect(),
    }))
}

/// `POST /api/v1/guides` – Admin creation of a per-group "Where does it go?" guide.
pub async fn create_guide(
    State(state): State<AppState>,
    principal: Principal,
    Json(req): Json<UpsertGuideRequest>,
) -> ApiResult<(StatusCode, Json<GuideEntryDto>)> {
    if !GuideStore::can_manage(&principal) {
        return Err(ApiError::forbidden("Missing permission to manage guides"));
    }
    let created = state.guides.create(req).await?;
    Ok((StatusCode::CREATED, Json(created)))
}

/// `PATCH /api/v1/guides/{id}` – Admin update of a per-group "Where does it go?" guide.
pub async fn update_guide(
    State(state): State<AppState>,
    principal: Principal,
    Path(id): Path<String>,
    Json(req): Json<UpsertGuideRequest>,
) -> ApiResult<Json<GuideEntryDto>> {
    if !GuideStore::can_manage(&principal) {
        return Err(ApiError::forbidden("Missing permission to manage guides"));
    }
    let updated = state.guides.update(&id, req).await?;
    Ok(Json(updated))
}

/// `DELETE /api/v1/guides/{id}` – Admin removal of a per-group "Where does it go?" guide.
pub async fn delete_guide(
    State(state): State<AppState>,
    principal: Principal,
    Path(id): Path<String>,
) -> ApiResult<StatusCode> {
    if !GuideStore::can_manage(&principal) {
        return Err(ApiError::forbidden("Missing permission to manage guides"));
    }
    state.guides.delete(&id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn resolve_user_catalog(
    state: &AppState,
    principal: &Principal,
    token: AccessToken,
    force_refresh: bool,
) -> ApiResult<MergedCatalog> {
    let cfg = state.config.get();
    let raw_apps = state
        .authentik
        .fetch_user_applications(
            principal,
            token.as_ref().map(|Extension(t)| t.0.as_str()),
            &cfg,
            force_refresh,
        )
        .await
        .map_err(authentik_error)?;
    let merged = merge_portal_catalog(raw_apps, principal, &cfg);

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
