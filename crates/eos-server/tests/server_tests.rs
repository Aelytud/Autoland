use std::collections::BTreeMap;
use std::net::SocketAddr;

use axum::Router;
use axum::body::Body;
use axum::extract::{ConnectInfo, Path, Query};
use axum::http::header::{CONTENT_SECURITY_POLICY, CONTENT_TYPE};
use axum::http::{HeaderMap, Request, StatusCode};
use axum::routing::get;
use axum::{Json, Router as AxumRouter};
use eos_config::{
    AppConfig, AuthMode, BookmarkConfig, DevAppFixture, KetoWidgetConfig, KetoWidgetMode,
    TrustedProxyConfig, WidgetsConfig,
};
use eos_health::HealthState;
use eos_server::{AppState, build_router};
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

    let mut cfg = AppConfig::default();
    cfg.auth.mode = AuthMode::TrustedProxy;
    cfg.auth.trusted_proxy = TrustedProxyConfig {
        trusted_cidrs: vec!["10.42.0.0/16".to_string()],
        ..TrustedProxyConfig::default()
    };
    cfg.authentik.internal_url = format!("http://{ak_addr}");
    cfg.authentik.api_token = Some("ro-token".to_string());
    cfg.health.ssrf.block_loopback = false;
    cfg.overrides.apps = BTreeMap::from([(
        "admin-app".to_string(),
        eos_config::AppOverride {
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
    state.health.probe_once(&state.config_store).await;
    let app = build_router(state.clone());

    // /healthz & /readyz
    let hz = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/healthz")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(hz.status(), StatusCode::OK);

    let rz = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/readyz")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rz.status(), StatusCode::OK);

    // Bob (regular user) gets only `public-app` & `pub-bm`, NOT `admin-app`
    let bob_portal = app
        .clone()
        .oneshot(send_trusted_req("/api/v1/portal", "bob", "users"))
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
        .oneshot(send_trusted_req("/api/v1/status", "bob", "users"))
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
        .oneshot(send_trusted_req("/api/v1/icons/admin-app", "bob", "users"))
        .await
        .unwrap();
    assert_eq!(bob_admin_icon.status(), StatusCode::NOT_FOUND);

    let bob_pub_icon = app
        .clone()
        .oneshot(send_trusted_req("/api/v1/icons/public-app", "bob", "users"))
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

    // Bob SSE stream snapshot must NOT contain `admin-app`
    let sse_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let sse_addr = sse_listener.local_addr().unwrap();
    let sse_router = app
        .clone()
        .into_make_service_with_connect_info::<SocketAddr>();
    // Instead of real socket from untrusted 127.0.0.1, test SSE handler directly via oneshot with ConnectInfo!
    drop(sse_listener);
    let _ = sse_router;
    let sse_resp = app
        .clone()
        .oneshot(send_trusted_req("/api/v1/status/events", "bob", "users"))
        .await
        .unwrap();
    assert_eq!(sse_resp.status(), StatusCode::OK);
    use futures::StreamExt;
    let mut body_stream = sse_resp.into_body().into_data_stream();
    let first_frame = tokio::time::timeout(std::time::Duration::from_secs(2), body_stream.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let chunk_text = String::from_utf8_lossy(&first_frame).to_string();
    assert!(chunk_text.contains("pub-bm"));
    assert!(!chunk_text.contains("admin-app"));
    let _ = sse_addr;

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
                .get("X-Keto-Outpost-Secret")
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

    let mut cfg = AppConfig::default();
    cfg.auth.mode = AuthMode::Dev;
    cfg.health.enabled = false;
    cfg.widgets = WidgetsConfig {
        keto: KetoWidgetConfig {
            enabled: true,
            mode: KetoWidgetMode::ServerProxy,
            base_url: Some(format!("http://{addr}")),
            public_url: Some("https://keto.example.com".to_string()),
            timeout_ms: 1500,
            trusted_proxy_header_secret_name: Some("X-Keto-Outpost-Secret".to_string()),
            trusted_proxy_header_secret_value: Some("keto-secret".to_string()),
        },
        ..Default::default()
    };

    let state = AppState::for_tests(cfg.clone()).unwrap();
    let app = build_router(state);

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

    // Abort Keto server -> Eos returns 200 with available: false
    handle.abort();
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;

    let state_offline = AppState::for_tests(cfg).unwrap();
    let app_offline = build_router(state_offline);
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
    let mut cfg = AppConfig::default();
    cfg.auth.mode = AuthMode::Dev;
    cfg.health.enabled = false;
    cfg.server.refresh_rate_limit_per_min = 2;
    cfg.auth.dev.dev_apps = vec![DevAppFixture {
        name: "Demo".to_string(),
        slug: "demo".to_string(),
        group: "Platform".to_string(),
        launch_url: "https://demo.example.com".to_string(),
        ..Default::default()
    }];

    let state = AppState::for_tests(cfg).unwrap();
    let app = build_router(state);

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

    let metrics_resp = app
        .oneshot(
            Request::builder()
                .uri("/metrics")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(metrics_resp.status(), StatusCode::OK);
    let metrics_text = String::from_utf8(
        axum::body::to_bytes(metrics_resp.into_body(), 32768)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(metrics_text.contains("eos_http_requests_total"));
}
