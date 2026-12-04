pub mod keto;
pub mod metrics;
pub mod rate_limit;
pub mod routes;
pub mod state;

use std::net::SocketAddr;

use autoland_auth::auth_middleware;
use autoland_config::AppConfig;
use axum::http::header::{X_CONTENT_TYPE_OPTIONS, X_FRAME_OPTIONS};
use axum::http::{HeaderName, HeaderValue, Method};
use axum::routing::get;
use axum::{Router, middleware};
use tokio::net::TcpListener;
use tokio::sync::watch;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::trace::TraceLayer;
use tracing::info;

pub use metrics::init_prometheus_recorder;
pub use state::AppState;

/// Builds the complete Axum router including `/auth/*`, `/api/v1/*`, `/healthz`, `/readyz`, and `/metrics`.
pub fn build_router(state: AppState) -> Router {
    let cfg = state.config_store.current();
    let cors = build_cors_layer(&cfg);

    let protected_api = Router::new()
        .route("/api/v1/me", get(routes::get_me))
        .route("/api/v1/portal", get(routes::get_portal))
        .route("/api/v1/icons/{slug}", get(routes::get_icon))
        .route("/api/v1/status", get(routes::get_status))
        .route("/api/v1/status/events", get(routes::sse_status_events))
        .route("/api/v1/widgets/keto", get(routes::get_keto_widget))
        .layer(middleware::from_fn_with_state(
            state.auth.clone(),
            auth_middleware,
        ));

    let auth_routes = state.auth.auth_router();

    Router::new()
        .route("/healthz", get(routes::healthz))
        .route("/readyz", get(routes::readyz))
        .route("/metrics", get(routes::metrics_handler))
        .merge(protected_api)
        .with_state(state)
        .merge(auth_routes)
        .layer(SetResponseHeaderLayer::if_not_present(
            X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            X_FRAME_OPTIONS,
            HeaderValue::from_static("DENY"),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            HeaderName::from_static("referrer-policy"),
            HeaderValue::from_static("strict-origin-when-cross-origin"),
        ))
        .layer(middleware::from_fn(metrics::http_metrics_middleware))
        .layer(TraceLayer::new_for_http())
        .layer(cors)
}

/// Runs the HTTP server with `ConnectInfo<SocketAddr>` enabled and graceful shutdown.
pub async fn run_server(
    state: AppState,
    mut shutdown: watch::Receiver<bool>,
) -> anyhow::Result<()> {
    let bind_addr: SocketAddr = state.config_store.current().server.bind_addr.parse()?;
    let router = build_router(state);
    let listener = TcpListener::bind(bind_addr).await?;
    info!(%bind_addr, "autoland-server listening");

    axum::serve(
        listener,
        router.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        while !*shutdown.borrow() {
            if shutdown.changed().await.is_err() {
                break;
            }
        }
    })
    .await?;

    Ok(())
}

fn build_cors_layer(cfg: &AppConfig) -> CorsLayer {
    if cfg.server.cors_origins.is_empty() {
        return CorsLayer::new();
    }
    let origins: Vec<axum::http::HeaderValue> = cfg
        .server
        .cors_origins
        .iter()
        .filter_map(|o| o.parse().ok())
        .collect();
    CorsLayer::new()
        .allow_origin(AllowOrigin::list(origins))
        .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
        .allow_credentials(true)
}
