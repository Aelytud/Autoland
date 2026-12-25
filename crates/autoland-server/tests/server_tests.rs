#![allow(clippy::unwrap_used, clippy::too_many_lines)]

use std::collections::BTreeMap;
use std::net::SocketAddr;

use autoland_core::{
    BookmarkConfig, Config, DevAppFixture, KetoWidgetConfig, KetoWidgetMode, WidgetsConfig,
};
use autoland_health::HealthState;
use autoland_server::AppState;
use axum::Router;
use axum::body::Body;
use axum::extract::{ConnectInfo, Path, Query};
use axum::http::header::{CONTENT_SECURITY_POLICY, CONTENT_TYPE};
use axum::http::{HeaderMap, Method, Request, StatusCode};
use axum::routing::get;
use axum::{Json, Router as AxumRouter};
use futures::StreamExt as _;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tower::ServiceExt;

#[derive(Deserialize)]
struct CheckQuery {
    for_user: Option<u64>,
}

#[derive(Deserialize)]
struct UsersQuery {
    username: Option<String>,
}

/// The production stack: Kronos middleware + auth + Autoland routes.
async fn build_app(state: AppState) -> Router {
    state.rbac.ensure_defaults().await.unwrap();
    let cfg = state.config.get();
    let auth = kronos_auth::Auth::builder(cfg.auth.clone(), &cfg.server)
        .permission_resolver(std::sync::Arc::new(state.rbac.clone()))
        .build()
        .unwrap();
    kronos_http::Server::new(cfg.server.clone()).app(auth.install(autoland_server::router(state)))
}

fn dev_config() -> Config {
    let mut cfg = Config::default();
    cfg.auth.dev.enabled = true;
    cfg.auth.dev.username = "alex".to_string();
    cfg.auth.dev.groups = vec!["grp-autoland-access".to_string()];
    cfg.health.enabled = false;
    cfg
}

fn request(uri: &str) -> Request<Body> {
    Request::builder().uri(uri).body(Body::empty()).unwrap()
}

fn send_trusted_req(uri: &str, username: &str, groups: &str) -> Request<Body> {
    let mut req = Request::builder()
        .uri(uri)
        .header("X-authentik-username", username)
        .header("X-authentik-uid", username)
        .header("X-authentik-groups", groups)
        .body(Body::empty())
        .unwrap();
    req.extensions_mut()
        .insert(ConnectInfo(SocketAddr::from(([10, 42, 0, 10], 5555))));
    req
}

#[tokio::test]
async fn per_user_isolation_across_portal_status_icons_and_sse() {
    // Mock Authentik + Mock Keto + Mock App Target
    let mock_ak = AxumRouter::new()
        .route(
            "/api/v3/core/users/",
            get(|Query(q): Query<UsersQuery>| async move {
                let u = q.username.unwrap_or_default();
                let pk = if u == "alice" { 1 } else { 2 };
                Json(json!({ "results": [{ "pk": pk, "username": u }] }))
            }),
        )
        .route(
            "/api/v3/core/applications/",
            get(|| async {
                Json(json!({
                    "pagination": { "current": 1, "next": 0 },
                    "results": [
                        {
                            "pk": "a1",
                            "name": "Public App",
                            "slug": "public-app",
                            "group": "General",
                            "launch_url": "https://pub.example.com",
                            "open_in_new_tab": true,
                            "meta_icon": "/media/public.svg",
                            "meta_description": "For all",
                            "meta_publisher": ""
                        },
                        {
                            "pk": "a2",
                            "name": "Secret Admin App",
                            "slug": "admin-app",
                            "group": "Platform",
                            "launch_url": "https://secret.example.com",
                            "open_in_new_tab": true,
                            "meta_icon": "/media/admin.svg",
                            "meta_description": "Admins only",
                            "meta_publisher": ""
                        }
                    ]
                }))
            }),
        )
        .route(
            "/api/v3/core/applications/{slug}/check_access/",
            get(
                |Path(slug): Path<String>, Query(q): Query<CheckQuery>| async move {
                    let passing = slug == "public-app" || q.for_user == Some(1);
                    Json(json!({ "passing": passing, "messages": [] }))
                },
            ),
        )
        .route(
            "/media/public.svg",
            get(|| async {
                (
                    [(CONTENT_TYPE, "image/svg+xml")],
                    "<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>",
                )
            }),
        )
        .route(
            "/media/admin.svg",
            get(|| async {
                (
                    [(CONTENT_TYPE, "image/svg+xml")],
                    "<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>",
                )
            }),
        );

    let ak_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let ak_addr = ak_listener.local_addr().unwrap();
    let ak_task = tokio::spawn(async move {
        let _ = axum::serve(ak_listener, mock_ak).await;
    });

    let probe_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let probe_addr = probe_listener.local_addr().unwrap();
    let probe_task = tokio::spawn(async move {
        let _ = axum::serve(
            probe_listener,
            Router::new().route("/ok", get(|| async { StatusCode::OK })),
        )
        .await;
    });

    let mut cfg = Config::default();
    cfg.auth.roles = BTreeMap::from([("admin".to_string(), vec!["admins".to_string()])]);
    cfg.auth.forward_auth.enabled = true;
    cfg.auth.forward_auth.trusted_proxies = vec!["10.42.0.0/16".parse().unwrap()];
    cfg.authentik.internal_url = format!("http://{ak_addr}");
    cfg.authentik.api_token = Some("ro-token".to_string());
    cfg.health.ssrf.block_loopback = false;
    cfg.overrides.apps = BTreeMap::from([(
        "admin-app".to_string(),
        autoland_core::AppOverride {
            probe_url: Some(format!("http://{probe_addr}/ok")),
            ..Default::default()
        },
    )]);
    cfg.bookmarks = vec![BookmarkConfig {
        id: "pub-bm".to_string(),
        name: "Public Bookmark".to_string(),
        group: "General".to_string(),
        url: format!("http://{probe_addr}/ok"),
        allowed_groups: vec![],
        ..BookmarkConfig::default()
    }];

    let state = AppState::for_tests(cfg).unwrap();
    state.health.probe_once(&state.config).await;
    let app = build_app(state.clone()).await;

    // Requests from outside the trusted proxy range are rejected (fail closed).
    let mut untrusted = send_trusted_req("/api/v1/portal", "alice", "admins");
    untrusted
        .extensions_mut()
        .insert(ConnectInfo(SocketAddr::from(([192, 168, 1, 50], 5555))));
    let resp = app.clone().oneshot(untrusted).await.unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

    // Bob (regular user) gets only `public-app` & `pub-bm`, NOT `admin-app`
    let bob_portal = app
        .clone()
        .oneshot(send_trusted_req(
            "/api/v1/portal",
            "bob",
            "users|grp-autoland-access",
        ))
        .await
        .unwrap();
    assert_eq!(bob_portal.status(), StatusCode::OK);
    let body: Value = serde_json::from_slice(
        &axum::body::to_bytes(bob_portal.into_body(), 16384)
            .await
            .unwrap(),
    )
    .unwrap();
    let bob_slugs: Vec<&str> = body["apps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["slug"].as_str().unwrap())
        .collect();
    assert!(!bob_slugs.contains(&"admin-app"));
    assert!(bob_slugs.contains(&"public-app"));
    assert!(bob_slugs.contains(&"pub-bm"));

    // Bob CANNOT read admin-app status
    let bob_status = app
        .clone()
        .oneshot(send_trusted_req(
            "/api/v1/status",
            "bob",
            "users|grp-autoland-access",
        ))
        .await
        .unwrap();
    let status_json: Value = serde_json::from_slice(
        &axum::body::to_bytes(bob_status.into_body(), 8192)
            .await
            .unwrap(),
    )
    .unwrap();
    assert!(status_json.get("admin-app").is_none());
    assert_eq!(status_json["pub-bm"]["state"], json!(HealthState::Up));

    // Bob CANNOT fetch admin-app icon (404), but CAN fetch public.svg with SVG sandbox CSP
    let bob_admin_icon = app
        .clone()
        .oneshot(send_trusted_req(
            "/api/v1/icons/admin-app",
            "bob",
            "users|grp-autoland-access",
        ))
        .await
        .unwrap();
    assert_eq!(bob_admin_icon.status(), StatusCode::NOT_FOUND);

    let bob_pub_icon = app
        .clone()
        .oneshot(send_trusted_req(
            "/api/v1/icons/public-app",
            "bob",
            "users|grp-autoland-access",
        ))
        .await
        .unwrap();
    assert_eq!(bob_pub_icon.status(), StatusCode::OK);
    assert_eq!(
        bob_pub_icon
            .headers()
            .get(CONTENT_SECURITY_POLICY)
            .and_then(|v| v.to_str().ok()),
        Some("default-src 'none'; sandbox")
    );

    // Alice (admin) sees `admin-app` and its status
    let alice_portal = app
        .clone()
        .oneshot(send_trusted_req("/api/v1/portal", "alice", "admins"))
        .await
        .unwrap();
    assert_eq!(alice_portal.status(), StatusCode::OK);
    let alice_body: Value = serde_json::from_slice(
        &axum::body::to_bytes(alice_portal.into_body(), 16384)
            .await
            .unwrap(),
    )
    .unwrap();
    assert!(
        alice_body["apps"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["slug"] == "admin-app")
    );

    // Bob SSE stream snapshot must NOT contain `admin-app` and disables proxy buffering
    let sse_resp = app
        .clone()
        .oneshot(send_trusted_req(
            "/api/v1/status/events",
            "bob",
            "users|grp-autoland-access",
        ))
        .await
        .unwrap();
    assert_eq!(sse_resp.status(), StatusCode::OK);
    assert_eq!(
        sse_resp
            .headers()
            .get("x-accel-buffering")
            .and_then(|v| v.to_str().ok()),
        Some("no")
    );
    let mut body_stream = sse_resp.into_body().into_data_stream();
    let first_frame = tokio::time::timeout(std::time::Duration::from_secs(2), body_stream.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let chunk_text = String::from_utf8_lossy(&first_frame).to_string();
    assert!(chunk_text.contains("pub-bm"));
    assert!(!chunk_text.contains("admin-app"));

    ak_task.abort();
    probe_task.abort();
}

#[tokio::test]
async fn keto_widget_bridges_trusted_proxy_and_degrades_gracefully_when_offline() {
    let mock_keto = Router::new().route(
        "/api/v1/workspaces",
        get(|headers: HeaderMap| async move {
            let user = headers
                .get("X-authentik-username")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("");
            let secret = headers
                .get("x-kronos-proxy-secret")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("");
            if user == "alex" && secret == "keto-secret" {
                (
                    StatusCode::OK,
                    Json(json!([{
                        "name": "ws-alex-debian-1",
                        "spec": { "templateRef": "debian-desktop", "desiredState": "Running" },
                        "status": { "phase": "Ready", "idleShutdownAt": "2026-12-03T21:00:00Z" },
                        "template": { "displayName": "Debian Desktop", "icon": "mdi:desktop-classic" },
                        "streamUrl": "https://ws-alex.ws.example.com/"
                    }])),
                )
            } else {
                (StatusCode::UNAUTHORIZED, Json(json!([])))
            }
        }),
    );

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, mock_keto).await;
    });

    let mut cfg = dev_config();
    cfg.widgets = WidgetsConfig {
        keto: KetoWidgetConfig {
            enabled: true,
            mode: KetoWidgetMode::ServerProxy,
            base_url: Some(format!("http://{addr}")),
            public_url: Some("https://keto.example.com".to_string()),
            timeout_ms: 1500,
            shared_secret: Some("keto-secret".to_string()),
            ..KetoWidgetConfig::default()
        },
        ..Default::default()
    };

    let state = AppState::for_tests(cfg.clone()).unwrap();
    let app = build_app(state).await;

    let resp = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/widgets/keto")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body: Value =
        serde_json::from_slice(&axum::body::to_bytes(resp.into_body(), 8192).await.unwrap())
            .unwrap();
    assert_eq!(body["available"], json!(true));
    assert_eq!(body["workspaces"][0]["name"], json!("ws-alex-debian-1"));
    assert_eq!(body["workspaces"][0]["phase"], json!("Ready"));

    // Abort Keto server -> Autoland returns 200 with available: false
    handle.abort();
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;

    let state_offline = AppState::for_tests(cfg).unwrap();
    let app_offline = build_app(state_offline).await;
    let resp_off = app_offline
        .oneshot(
            Request::builder()
                .uri("/api/v1/widgets/keto")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp_off.status(), StatusCode::OK);
    let off_body: Value = serde_json::from_slice(
        &axum::body::to_bytes(resp_off.into_body(), 4096)
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(off_body["available"], json!(false));
    assert_eq!(off_body["workspaces"], json!([]));
}

#[tokio::test]
async fn rate_limits_forced_portal_refresh_and_exposes_metrics() {
    let mut cfg = dev_config();
    cfg.limits.portal_refresh_per_min = 2;
    cfg.authentik.dev_apps = vec![DevAppFixture {
        name: "Demo".to_string(),
        slug: "demo".to_string(),
        group: "Platform".to_string(),
        launch_url: "https://demo.example.com".to_string(),
        ..Default::default()
    }];

    let state = AppState::for_tests(cfg).unwrap();
    let app = build_app(state).await;

    for _ in 0..2 {
        let r = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/portal?refresh=true")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::OK);
    }

    let r3 = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/portal?refresh=true")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r3.status(), StatusCode::TOO_MANY_REQUESTS);
    assert!(r3.headers().contains_key("retry-after"));
    assert_eq!(
        r3.headers().get(CONTENT_TYPE).unwrap(),
        "application/problem+json"
    );
    let problem: Value =
        serde_json::from_slice(&axum::body::to_bytes(r3.into_body(), 4096).await.unwrap()).unwrap();
    assert_eq!(problem["code"], json!("rate_limited"));
}

#[tokio::test]
async fn settings_hide_admin_url_from_non_admins() {
    let mut cfg = dev_config();
    cfg.portal.authentik_admin_url = Some("https://auth.example.com/if/admin/".to_string());
    cfg.auth.roles = BTreeMap::from([("admin".to_string(), vec!["admins".to_string()])]);

    cfg.auth.dev.groups = vec!["users".to_string()];
    let body = json_body(
        build_app(AppState::for_tests(cfg.clone()).unwrap()).await,
        "/api/v1/settings",
    )
    .await;
    assert_eq!(body["portal"]["authentikAdminUrl"], Value::Null);

    cfg.auth.dev.groups = vec!["admins".to_string()];
    let body = json_body(
        build_app(AppState::for_tests(cfg.clone()).unwrap()).await,
        "/api/v1/settings",
    )
    .await;
    assert_eq!(
        body["portal"]["authentikAdminUrl"],
        json!("https://auth.example.com/if/admin/")
    );
    assert_eq!(body["rbacPersistent"], json!(false));

    cfg.rbac_store_path = Some("/tmp/autoland-test-rbac.json".into());
    let body_persistent = json_body(
        build_app(AppState::for_tests(cfg).unwrap()).await,
        "/api/v1/settings",
    )
    .await;
    assert_eq!(body_persistent["rbacPersistent"], json!(true));
}

#[tokio::test]
async fn rbac_enforces_apps_permissions_and_auto_discovers_groups() {
    let mock_ak = AxumRouter::new()
        .route(
            "/api/v3/core/users/",
            get(|| async { Json(json!({ "results": [{ "pk": 9, "username": "eve" }] })) }),
        )
        .route(
            "/api/v3/core/applications/",
            get(|| async {
                Json(json!({ "pagination": { "current": 1, "next": 0 }, "results": [] }))
            }),
        );
    let ak_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let ak_addr = ak_listener.local_addr().unwrap();
    let ak_task = tokio::spawn(async move {
        let _ = axum::serve(ak_listener, mock_ak).await;
    });

    let mut cfg = Config::default();
    cfg.auth.forward_auth.enabled = true;
    cfg.auth.forward_auth.trusted_proxies = vec!["10.42.0.0/16".parse().unwrap()];
    cfg.authentik.internal_url = format!("http://{ak_addr}");
    cfg.authentik.api_token = Some("ro-token".to_string());
    cfg.health.enabled = false;

    let app = build_app(AppState::for_tests(cfg).unwrap()).await;

    // 1. Unmapped Authentik group matching `grp-autoland-*` gets 403 and auto-discovers
    let denied = app
        .clone()
        .oneshot(send_trusted_req(
            "/api/v1/portal",
            "eve",
            "grp-autoland-guests",
        ))
        .await
        .unwrap();
    assert_eq!(denied.status(), StatusCode::FORBIDDEN);

    let list_groups = app
        .clone()
        .oneshot(send_trusted_req(
            "/api/v1/rbac/groups",
            "admin",
            "grp-autoland-admin",
        ))
        .await
        .unwrap();
    assert_eq!(list_groups.status(), StatusCode::OK);
    let groups_json: Value = serde_json::from_slice(
        &axum::body::to_bytes(list_groups.into_body(), 16384)
            .await
            .unwrap(),
    )
    .unwrap();
    assert!(
        groups_json["groups"]
            .as_array()
            .unwrap()
            .iter()
            .any(|g| g["name"] == "grp-autoland-guests"
                && g["permissions"].as_array().unwrap().is_empty())
    );

    // 2. Grant only `apps.read` to `grp-autoland-guests`
    let mut put_req = Request::builder()
        .method(Method::PUT)
        .uri("/api/v1/rbac/groups/grp-autoland-guests")
        .header("content-type", "application/json")
        .header("X-authentik-username", "admin")
        .header("X-authentik-uid", "admin")
        .header("X-authentik-groups", "grp-autoland-admin")
        .body(Body::from(
            json!({ "description": "Read-only guests", "permissions": ["apps.read"] }).to_string(),
        ))
        .unwrap();
    put_req
        .extensions_mut()
        .insert(ConnectInfo(SocketAddr::from(([10, 42, 0, 10], 5555))));
    let put_resp = app.clone().oneshot(put_req).await.unwrap();
    assert_eq!(put_resp.status(), StatusCode::OK);

    // 3. Read works, refresh remains 403
    let allowed = app
        .clone()
        .oneshot(send_trusted_req(
            "/api/v1/portal",
            "eve",
            "grp-autoland-guests",
        ))
        .await
        .unwrap();
    assert_eq!(allowed.status(), StatusCode::OK);

    let refresh_denied = app
        .oneshot(send_trusted_req(
            "/api/v1/portal?refresh=true",
            "eve",
            "grp-autoland-guests",
        ))
        .await
        .unwrap();
    assert_eq!(refresh_denied.status(), StatusCode::FORBIDDEN);

    ak_task.abort();
}

async fn json_body(app: Router, uri: &str) -> Value {
    let resp = app.oneshot(request(uri)).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    serde_json::from_slice(&axum::body::to_bytes(resp.into_body(), 65536).await.unwrap()).unwrap()
}

#[tokio::test]
async fn dev_portal_without_fixtures_returns_genuine_empty_state() {
    let cfg = dev_config();
    let app = build_app(AppState::for_tests(cfg).unwrap()).await;
    let body = json_body(app, "/api/v1/portal").await;
    assert_eq!(body["apps"], json!([]));
    assert_eq!(body["groups"], json!([]));
}

#[tokio::test]
async fn cached_icons_bypass_rate_limiter_and_sse_rejects_when_health_disabled() {
    let ak = AxumRouter::new().route(
        "/media/cached.svg",
        get(|| async {
            (
                [(CONTENT_TYPE, "image/svg+xml")],
                "<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>",
            )
        }),
    );
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, ak).await;
    });

    let mut cfg = dev_config();
    cfg.authentik.internal_url = format!("http://{addr}");
    cfg.limits.icons_per_min = 1;
    cfg.authentik.dev_apps = vec![DevAppFixture {
        name: "Cached".to_string(),
        slug: "cached".to_string(),
        group: "Platform".to_string(),
        launch_url: "https://cached.example.com".to_string(),
        icon: Some("/media/cached.svg".to_string()),
        ..Default::default()
    }];

    let state = AppState::for_tests(cfg).unwrap();
    let app = build_app(state).await;

    // First cold icon fetch charges limit=1 and succeeds
    let first = app
        .clone()
        .oneshot(request("/api/v1/icons/cached"))
        .await
        .unwrap();
    assert_eq!(first.status(), StatusCode::OK);

    // Subsequent warm cache hits succeed without hitting rate limit
    for _ in 0..3 {
        let hit = app
            .clone()
            .oneshot(request("/api/v1/icons/cached"))
            .await
            .unwrap();
        assert_eq!(hit.status(), StatusCode::OK);
    }

    // SSE returns 503 Service Unavailable when health.enabled = false
    let sse = app.oneshot(request("/api/v1/status/events")).await.unwrap();
    assert_eq!(sse.status(), StatusCode::SERVICE_UNAVAILABLE);

    handle.abort();
}

#[tokio::test]
async fn group_targeted_guides_filter_by_user_groups_and_require_admin_to_edit() {
    let mut cfg = Config::default();
    cfg.health.enabled = false;
    cfg.auth.forward_auth.enabled = true;
    cfg.auth.forward_auth.trusted_proxies = vec!["10.42.0.0/16".parse().unwrap()];
    cfg.auth
        .roles
        .insert("admin".to_string(), vec!["grp-autoland-admin".to_string()]);
    cfg.authentik.dev_apps = vec![];

    let state = AppState::for_tests(cfg).unwrap();
    let app = build_app(state).await;

    // Non-admin cannot create a guide.
    let deny_req = Request::builder()
        .method(Method::POST)
        .uri("/api/v1/guides")
        .header("X-authentik-username", "bob")
        .header("X-authentik-uid", "bob")
        .header("X-authentik-groups", "grp-autoland-access|grp-friends")
        .header("content-type", "application/json")
        .body(Body::from(
            json!({
                "title": "Shared photo album",
                "destinationName": "Immich",
                "appSlug": "immich",
                "groups": ["grp-friends"]
            })
            .to_string(),
        ))
        .unwrap();
    let mut deny_req = deny_req;
    deny_req
        .extensions_mut()
        .insert(ConnectInfo(SocketAddr::from(([10, 42, 0, 10], 5555))));
    let deny_res = app.clone().oneshot(deny_req).await.unwrap();
    assert_eq!(deny_res.status(), StatusCode::FORBIDDEN);

    // Grant `apps.read` to `grp-autoland-access` so regular users can read guides.
    let mut rbac_req = Request::builder()
        .method(Method::PUT)
        .uri("/api/v1/rbac/groups/grp-autoland-access")
        .header("content-type", "application/json")
        .header("X-authentik-username", "admin")
        .header("X-authentik-uid", "admin")
        .header("X-authentik-groups", "grp-autoland-admin")
        .body(Body::from(
            json!({ "description": "Portal users", "permissions": ["apps.read"] }).to_string(),
        ))
        .unwrap();
    rbac_req
        .extensions_mut()
        .insert(ConnectInfo(SocketAddr::from(([10, 42, 0, 10], 5555))));
    let rbac_res = app.clone().oneshot(rbac_req).await.unwrap();
    assert_eq!(rbac_res.status(), StatusCode::OK);

    // Admin creates a grp-friends guide and an everyone guide.
    for payload in [
        json!({
            "title": "Shared group album",
            "description": "Upload group photos here",
            "destinationName": "Immich",
            "appSlug": "immich",
            "badge": "Group album",
            "groups": ["grp-friends"],
            "sortOrder": 1
        }),
        json!({
            "title": "Free shared storage",
            "destinationName": "Seafile",
            "url": "https://seafile.example.com",
            "badge": "25 GB free",
            "groups": [],
            "sortOrder": 2
        }),
    ] {
        let mut req = Request::builder()
            .method(Method::POST)
            .uri("/api/v1/guides")
            .header("X-authentik-username", "admin")
            .header("X-authentik-uid", "admin")
            .header("X-authentik-groups", "grp-autoland-admin")
            .header("content-type", "application/json")
            .body(Body::from(payload.to_string()))
            .unwrap();
        req.extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([10, 42, 0, 10], 5555))));
        let res = app.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::CREATED);
    }

    // Friend in grp-friends sees both guides.
    let friend_res = app
        .clone()
        .oneshot(send_trusted_req(
            "/api/v1/guides",
            "friend1",
            "grp-autoland-access|grp-friends",
        ))
        .await
        .unwrap();
    assert_eq!(friend_res.status(), StatusCode::OK);
    let friend_body = axum::body::to_bytes(friend_res.into_body(), 65536)
        .await
        .unwrap();
    let friend_json: Value = serde_json::from_slice(&friend_body).unwrap();
    assert_eq!(friend_json["guides"].as_array().unwrap().len(), 2);

    // Other user not in grp-friends only sees the everyone guide.
    let other_res = app
        .oneshot(send_trusted_req(
            "/api/v1/guides",
            "other1",
            "grp-autoland-access",
        ))
        .await
        .unwrap();
    assert_eq!(other_res.status(), StatusCode::OK);
    let other_body = axum::body::to_bytes(other_res.into_body(), 65536)
        .await
        .unwrap();
    let other_json: Value = serde_json::from_slice(&other_body).unwrap();
    let other_guides = other_json["guides"].as_array().unwrap();
    assert_eq!(other_guides.len(), 1);
    assert_eq!(other_guides[0]["destinationName"], "Seafile");
}

fn send_as(method: Method, uri: &str, who: &str, body: impl Into<Body>) -> Request<Body> {
    let mut req = send_trusted_req(uri, who, "grp-autoland-access");
    *req.method_mut() = method;
    *req.body_mut() = body.into();
    req.headers_mut()
        .insert(CONTENT_TYPE, "application/json".parse().unwrap());
    req
}

fn forward_auth_config() -> Config {
    let mut cfg = Config::default();
    cfg.auth.forward_auth.enabled = true;
    cfg.auth.forward_auth.trusted_proxies = vec!["10.42.0.0/16".parse().unwrap()];
    cfg.auth
        .roles
        .insert("admin".to_string(), vec!["admins".to_string()]);
    cfg.health.enabled = false;
    cfg
}

/// The app, with a group that may see apps.
async fn app_with_users(cfg: Config) -> Router {
    let app = build_app(AppState::for_tests(cfg).unwrap()).await;
    let mut req = send_trusted_req("/api/v1/rbac/groups/grp-autoland-access", "root", "admins");
    *req.method_mut() = Method::PUT;
    *req.body_mut() = json!({ "description": "Users", "permissions": ["apps.read"] })
        .to_string()
        .into();
    req.headers_mut()
        .insert(CONTENT_TYPE, "application/json".parse().unwrap());
    assert_eq!(call(&app, req).await.0, StatusCode::OK);
    app
}

async fn call(app: &Router, req: Request<Body>) -> (StatusCode, HeaderMap, Vec<u8>) {
    let res = app.clone().oneshot(req).await.unwrap();
    let (parts, body) = res.into_parts();
    let bytes = http_body_util::BodyExt::collect(body)
        .await
        .unwrap()
        .to_bytes();
    (parts.status, parts.headers, bytes.to_vec())
}

#[tokio::test]
async fn each_person_keeps_a_start_page_of_their_own() {
    let dir = std::env::temp_dir().join(format!("autoland-homes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut on_disk = forward_auth_config();
    on_disk.rbac_store_path = Some(dir.join("rbac-groups.json"));

    for cfg in [on_disk.clone(), forward_auth_config()] {
        let app = app_with_users(cfg).await;
        let home = "/api/v1/home";
        let (status, _, body) = call(&app, send_as(Method::GET, home, "alice", "")).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            serde_json::from_slice::<Value>(&body).unwrap()["home"],
            Value::Null
        );

        let page = json!({ "version": 2, "widgets": [{ "id": "a", "kind": "clock" }] });
        let (status, ..) = call(&app, send_as(Method::PUT, home, "alice", page.to_string())).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let (_, _, body) = call(&app, send_as(Method::GET, home, "alice", "")).await;
        assert_eq!(
            serde_json::from_slice::<Value>(&body).unwrap()["home"],
            page
        );
        let (_, _, body) = call(&app, send_as(Method::GET, home, "bob", "")).await;
        assert_eq!(
            serde_json::from_slice::<Value>(&body).unwrap()["home"],
            Value::Null
        );

        let deep = (0..20).fold(json!(1), |v, _| json!([v]));
        let many: Vec<Value> = (0..101)
            .map(|i| json!({ "id": i.to_string(), "kind": "note" }))
            .collect();
        for wrong in [
            json!([]),
            json!("text"),
            json!({ "widgets": {} }),
            json!({ "widgets": [{ "id": 1, "kind": "note" }] }),
            json!({ "widgets": many }),
            json!({ "x": deep }),
            json!({ "x": "a".repeat(600 * 1024) }),
        ] {
            let (status, ..) =
                call(&app, send_as(Method::PUT, home, "alice", wrong.to_string())).await;
            assert_eq!(status, StatusCode::BAD_REQUEST);
        }
        let (_, _, body) = call(&app, send_as(Method::GET, home, "alice", "")).await;
        assert_eq!(
            serde_json::from_slice::<Value>(&body).unwrap()["home"],
            page
        );
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn pictures_belong_to_one_person_and_are_really_pictures() {
    let app = app_with_users(forward_auth_config()).await;
    let pictures = "/api/v1/home/pictures";
    let png = [&b"\x89PNG\r\n\x1a\n"[..], &[0; 32]].concat();

    let (status, _, body) = call(&app, send_as(Method::POST, pictures, "alice", png.clone())).await;
    assert_eq!(status, StatusCode::OK);
    let answer: Value = serde_json::from_slice(&body).unwrap();
    let url = format!("{pictures}/{}", answer["id"].as_str().unwrap());

    let (status, headers, body) = call(&app, send_as(Method::GET, &url, "alice", "")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[CONTENT_TYPE], "image/png");
    assert_eq!(headers["x-content-type-options"], "nosniff");
    assert_eq!(body, png);

    let (status, ..) = call(&app, send_as(Method::GET, &url, "bob", "")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    for id in ["..%2F616c696365.json", "x", "616c696365.json"] {
        let uri = format!("{pictures}/{id}");
        let (status, ..) = call(&app, send_as(Method::GET, &uri, "alice", "")).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{id}");
    }
    for wrong in [
        b"<svg onload=alert(1)>".to_vec(),
        Vec::new(),
        [png, vec![0; 1_900_000]].concat(),
    ] {
        let (status, ..) = call(&app, send_as(Method::POST, pictures, "alice", wrong)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
}

#[tokio::test]
async fn weather_and_cluster_come_through_the_server() {
    let upstream = AxumRouter::new()
        .route(
            "/v1/search",
            get(|| async {
                Json(json!({ "results": [{ "name": "Bern", "admin1": "Bern", "country": "Switzerland", "latitude": 46.9, "longitude": 7.4, "population": 1 }] }))
            }),
        )
        .route(
            "/v1/forecast",
            get(|| async { Json(json!({ "current": { "temperature_2m": 3.5 }, "hourly": {}, "daily": {}, "elevation": 9 })) }),
        )
        .route(
            "/api/v1/query",
            get(|Query(q): Query<BTreeMap<String, String>>| async move {
                let query = &q["query"];
                if query.contains("kube_node_status") {
                    Ok(Json(json!({ "data": { "result": [
                        { "metric": { "node": "n1" }, "value": [0, "1"] },
                        { "metric": { "node": "n2" }, "value": [0, "0"] }
                    ] } })))
                } else if query.contains("node_cpu") {
                    Ok(Json(json!({ "data": { "result": [{ "metric": { "nodename": "n1" }, "value": [0, "12.5"] }] } })))
                } else {
                    Err(StatusCode::UNPROCESSABLE_ENTITY)
                }
            }),
        );
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, upstream).await.unwrap() });

    let mut cfg = forward_auth_config();
    cfg.widgets.weather.forecast_url = format!("{base}/v1/forecast");
    cfg.widgets.weather.places_url = format!("{base}/v1/search");
    cfg.widgets.cluster.metrics_url = Some(base);
    let app = app_with_users(cfg.clone()).await;
    let get = |uri: &str, groups: &str| {
        let req = send_trusted_req(uri, "alice", groups);
        let app = app.clone();
        async move {
            let (status, _, body) = call(&app, req).await;
            (
                status,
                serde_json::from_slice::<Value>(&body).unwrap_or_default(),
            )
        }
    };
    let user = "grp-autoland-access";

    let (_, places) = get("/api/v1/widgets/places?q=Bern", user).await;
    assert_eq!(
        places,
        json!([{ "name": "Bern", "region": "Bern", "country": "Switzerland", "lat": 46.9, "lon": 7.4 }])
    );
    let (_, weather) = get("/api/v1/widgets/weather?lat=46.9&lon=7.4", user).await;
    assert_eq!(weather["current"]["temperature_2m"], 3.5);
    assert!(weather.get("elevation").is_none());
    let (status, _) = get("/api/v1/widgets/weather?lat=100&lon=7.4", user).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _) = get("/api/v1/widgets/cluster", user).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, cluster) = get("/api/v1/widgets/cluster", "admins").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(cluster["nodes"][0]["cpuPct"], 12.5);
    assert_eq!(cluster["nodes"][0]["memoryPct"], Value::Null);
    assert_eq!(cluster["nodes"][1]["ready"], false);

    let (_, settings) = get("/api/v1/settings", user).await;
    assert_eq!(settings["widgets"]["available"], json!(["weather", "feed"]));
    let (_, settings) = get("/api/v1/settings", "admins").await;
    assert_eq!(
        settings["widgets"]["available"],
        json!(["weather", "feed", "cluster"])
    );

    cfg.widgets.weather.enabled = false;
    cfg.widgets.cluster.metrics_url = None;
    let app = app_with_users(cfg).await;
    for uri in [
        "/api/v1/widgets/weather?lat=1&lon=1",
        "/api/v1/widgets/cluster",
    ] {
        let (status, ..) = call(&app, send_trusted_req(uri, "alice", "admins")).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }
}
