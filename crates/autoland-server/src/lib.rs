//! Autoland HTTP API (`/api/v1/*`). Middleware, auth endpoints, health and metrics are provided
//! by `kronos-http` / `kronos-auth`.

pub mod guides;
pub mod home;
pub mod keto;
pub mod rate_limit;
pub mod routes;
pub mod state;
pub mod widgets;

use axum::Router;
use axum::routing::{get, patch, post};

pub use state::AppState;

/// Builds the API router (wrap it with `Auth::install` and serve it with `kronos_http::Server`).
pub fn router(state: AppState) -> Router {
    let rbac_router = kronos_rbac::router(state.rbac.clone());
    Router::new()
        .route("/api/v1/settings", get(routes::get_settings))
        .route("/api/v1/portal", get(routes::get_portal))
        .route("/api/v1/icons/{slug}", get(routes::get_icon))
        .route("/api/v1/status", get(routes::get_status))
        .route("/api/v1/status/events", get(routes::sse_status_events))
        .route("/api/v1/widgets/keto", get(routes::get_keto_widget))
        .route("/api/v1/widgets/places", get(routes::get_places))
        .route("/api/v1/widgets/weather", get(routes::get_weather))
        .route("/api/v1/widgets/feed", get(routes::get_feed))
        .route("/api/v1/widgets/cluster", get(routes::get_cluster))
        .route("/api/v1/home", get(routes::get_home).put(routes::put_home))
        .route("/api/v1/home/pictures", post(routes::add_picture))
        .route("/api/v1/home/pictures/{id}", get(routes::get_picture))
        .route(
            "/api/v1/guides",
            get(routes::get_guides).post(routes::create_guide),
        )
        .route(
            "/api/v1/guides/{id}",
            patch(routes::update_guide).delete(routes::delete_guide),
        )
        .with_state(state)
        .merge(rbac_router)
}
