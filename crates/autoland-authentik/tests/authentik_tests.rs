#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use autoland_authentik::{
    AppSource, AuthentikClient, AuthentikError, IconProxy, merge_portal_catalog,
};
use autoland_core::{AppOverride, BookmarkConfig, Config, ConfigStore, OverridesConfig};
use axum::extract::{Path, Query};
use axum::http::header::CONTENT_TYPE;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::get;
use axum::{Json, Router};
use kronos_auth::{AuthMethod, Principal};
use serde::Deserialize;
use serde_json::json;
use tokio::net::TcpListener;

fn principal(subject: &str, username: &str, group: &str, method: AuthMethod) -> Principal {
    let roles = BTreeMap::from([("admin".to_string(), vec!["admins".to_string()])]);
    Principal::new(subject, username, vec![group.to_string()], method, &roles)
}

#[derive(Deserialize)]
struct AppsQuery {
    page: Option<u64>,
    superuser_full_list: Option<bool>,
}

#[derive(Deserialize)]
struct UsersQuery {
    username: Option<String>,
}

#[derive(Deserialize)]
struct CheckQuery {
    for_user: Option<u64>,
}

async fn spawn_mock_authentik() -> (String, Arc<AtomicUsize>, tokio::task::JoinHandle<()>) {
    let calls = Arc::new(AtomicUsize::new(0));
    let calls_ref = Arc::clone(&calls);

    let app = Router::new()
        .route(
            "/api/v3/core/users/",
            get(|Query(q): Query<UsersQuery>| async move {
                let uname = q.username.unwrap_or_default();
                if uname == "alice" {
                    Json(json!({ "results": [{ "pk": 101, "username": "alice" }] }))
                } else {
                    Json(json!({ "results": [{ "pk": 202, "username": uname }] }))
                }
            }),
        )
        .route(
            "/api/v3/core/applications/",
            get(move |headers: HeaderMap, Query(q): Query<AppsQuery>| {
                let calls = Arc::clone(&calls_ref);
                async move {
                    calls.fetch_add(1, Ordering::SeqCst);
                    let bearer = headers
                        .get("authorization")
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("");
                    let page = q.page.unwrap_or(1);
                    if bearer == "Bearer user-oidc-token" && q.superuser_full_list != Some(true) {
                        if page == 1 {
                            return Json(json!({
                                "pagination": { "current": 1, "next": 2, "total_pages": 2 },
                                "results": [{
                                    "pk": "1",
                                    "name": "Keto",
                                    "slug": "keto",
                                    "group": "Platform",
                                    "launch_url": "https://keto.example.com",
                                    "open_in_new_tab": true,
                                    "meta_icon": "/media/icons/keto-%(theme)s.svg",
                                    "meta_description": "Workspaces",
                                    "meta_publisher": "Aelytud"
                                }]
                            }));
                        }
                        return Json(json!({
                            "pagination": { "current": 2, "next": 0, "total_pages": 2 },
                            "results": [{
                                "pk": "2",
                                "name": "Autoland",
                                "slug": "autoland",
                                "group": "Platform",
                                "launch_url": "https://autoland.example.com",
                                "open_in_new_tab": false,
                                "meta_icon": null,
                                "meta_description": "",
                                "meta_publisher": ""
                            }]
                        }));
                    }

                    // Superuser list for trusted-proxy test
                    Json(json!({
                        "pagination": { "current": 1, "next": 0, "total_pages": 1 },
                        "results": [
                            {
                                "pk": "1",
                                "name": "Immich",
                                "slug": "immich",
                                "group": "Media",
                                "launch_url": "https://photos.example.com?u=%(username)s",
                                "open_in_new_tab": true,
                                "meta_icon": "/media/icons/immich.png",
                                "meta_description": "Photos",
                                "meta_publisher": "Immich"
                            },
                            {
                                "pk": "2",
                                "name": "Admin Panel",
                                "slug": "admin-panel",
                                "group": "Platform",
                                "launch_url": "https://admin.example.com",
                                "open_in_new_tab": true,
                                "meta_icon": null,
                                "meta_description": "Restricted",
                                "meta_publisher": ""
                            }
                        ]
                    }))
                }
            }),
        )
        .route(
            "/api/v3/core/applications/{slug}/check_access/",
            get(
                |Path(slug): Path<String>, Query(q): Query<CheckQuery>| async move {
                    let passing = !(slug == "admin-panel" && q.for_user != Some(101));
                    Json(json!({ "passing": passing, "messages": [] }))
                },
            ),
        )
        .route(
            "/media/icons/keto-dark.svg",
            get(|| async {
                (
                    [(CONTENT_TYPE, "image/svg+xml")],
                    "<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>",
                )
            }),
        )
        .route(
            "/media/icons/huge.png",
            get(|| async { ([(CONTENT_TYPE, "image/png")], vec![1_u8; 600_000]) }),
        );

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (format!("http://{addr}"), calls, handle)
}

#[tokio::test]
async fn oidc_catalog_pagination_overlay_and_rbac_bookmarks() {
    let (base_url, _calls, handle) = spawn_mock_authentik().await;

    let mut cfg = Config::default();
    cfg.authentik.internal_url = base_url;
    cfg.overrides = OverridesConfig {
        hidden_slugs: vec!["autoland".to_string()],
        group_order: vec!["Infrastructure".to_string(), "Platform".to_string()],
        apps: BTreeMap::from([(
            "keto".to_string(),
            AppOverride {
                badge: Some("Core".to_string()),
                tags: vec!["selkies".to_string()],
                ..AppOverride::default()
            },
        )]),
        ..OverridesConfig::default()
    };
    cfg.bookmarks = vec![
        BookmarkConfig {
            id: "proxmox".to_string(),
            name: "Proxmox".to_string(),
            group: "Infrastructure".to_string(),
            url: "https://pve.example.com".to_string(),
            allowed_groups: vec!["admins".to_string()],
            ..BookmarkConfig::default()
        },
        BookmarkConfig {
            id: "docs".to_string(),
            name: "Homelab Docs".to_string(),
            group: "Platform".to_string(),
            url: "https://docs.example.com".to_string(),
            allowed_groups: vec![],
            ..BookmarkConfig::default()
        },
    ];

    let client = AuthentikClient::new(5000).unwrap();
    let user = principal("u-1", "bob", "users", AuthMethod::Oidc);

    let raw_apps = client
        .fetch_user_applications(&user, Some("user-oidc-token"), &cfg, false)
        .await
        .unwrap();
    // Pagination fetched keto + autoland
    assert_eq!(raw_apps.len(), 2);

    let merged = merge_portal_catalog(raw_apps, &user, &cfg);
    // `autoland` hidden, `proxmox` excluded because user lacks `admins`
    let slugs: Vec<&str> = merged.apps.iter().map(|a| a.slug.as_str()).collect();
    assert_eq!(slugs, vec!["docs", "keto"]);
    assert_eq!(merged.apps[0].source, AppSource::Bookmark);
    assert_eq!(merged.apps[1].badge.as_deref(), Some("Core"));
    assert_eq!(
        merged.apps[1].icon_url.as_deref(),
        Some("/api/v1/icons/keto")
    );
    assert_eq!(
        merged.icon_sources.get("keto").map(String::as_str),
        Some("/media/icons/keto-%(theme)s.svg")
    );

    handle.abort();
}

#[tokio::test]
async fn trusted_proxy_check_access_filters_per_user_and_supports_cache_refresh() {
    let (base_url, calls, handle) = spawn_mock_authentik().await;

    let mut cfg = Config::default();
    cfg.authentik.internal_url = base_url;
    cfg.authentik.api_token = Some("ro-service-token".to_string());
    cfg.authentik.catalog_cache_ttl_secs = 60;
    cfg.authentik.user_access_cache_ttl_secs = 30;

    let client = AuthentikClient::new(5000).unwrap();
    let bob = principal("202", "bob", "users", AuthMethod::ForwardAuth);

    let bob_apps = client
        .fetch_user_applications(&bob, None, &cfg, false)
        .await
        .unwrap();
    assert_eq!(bob_apps.len(), 1);
    assert_eq!(bob_apps[0].slug, "immich");
    assert_eq!(
        bob_apps[0].launch_url.as_deref(),
        Some("https://photos.example.com?u=bob")
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    // Cached second call does not hit Authentik list endpoint
    let _ = client
        .fetch_user_applications(&bob, None, &cfg, false)
        .await
        .unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    // Forced refresh bypasses cache
    let _ = client
        .fetch_user_applications(&bob, None, &cfg, true)
        .await
        .unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), 2);

    // Admin user `alice` (pk 101) sees both Immich and Admin Panel
    let alice = principal("101", "alice", "admins", AuthMethod::ForwardAuth);
    let alice_apps = client
        .fetch_user_applications(&alice, None, &cfg, false)
        .await
        .unwrap();
    assert_eq!(alice_apps.len(), 2);

    handle.abort();
}

#[tokio::test]
async fn icon_proxy_validates_origin_size_theme_and_svg_flag() {
    let (base_url, _calls, handle) = spawn_mock_authentik().await;
    let mut cfg = Config::default();
    cfg.authentik.internal_url = base_url;

    let proxy = IconProxy::new(5000, ConfigStore::fixed(cfg.clone())).unwrap();

    // Resolves theme placeholder + flags SVG for CSP sandboxing
    let svg = proxy
        .fetch_icon("/media/icons/keto-%(theme)s.svg", "dark", &cfg)
        .await
        .unwrap();
    assert!(svg.is_svg);
    assert_eq!(svg.content_type, "image/svg+xml");

    // Rejects external origin when allowExternalHosts is false
    let err = proxy
        .fetch_icon("https://evil.example.com/icon.png", "dark", &cfg)
        .await
        .unwrap_err();
    assert!(matches!(err, AuthentikError::Icon { status: 403, .. }));

    // Rejects oversized body (>512 KiB)
    let err = proxy
        .fetch_icon("/media/icons/huge.png", "dark", &cfg)
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        AuthentikError::Icon { status, .. } if status == StatusCode::PAYLOAD_TOO_LARGE.as_u16()
    ));

    handle.abort();
}

#[tokio::test]
async fn oidc_without_token_is_unauthorized_not_trusted_proxy_and_403_is_forbidden() {
    let secret_body = "SENSITIVE_INTERNAL_TRACE";
    let ak_403 = Router::new().route(
        "/api/v3/core/applications/",
        get(move || async move { (StatusCode::FORBIDDEN, secret_body) }),
    );
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, ak_403).await;
    });

    let mut cfg = Config::default();
    cfg.authentik.internal_url = format!("http://{addr}");
    cfg.authentik.api_token = Some("ro-service-token".to_string());

    let client = AuthentikClient::new(5000).unwrap();
    let oidc_user = principal("u-1", "bob", "users", AuthMethod::Oidc);

    // OIDC user without access token must fail with MissingCredentials, not fall through to trusted proxy
    let err = client
        .fetch_user_applications(&oidc_user, None, &cfg, false)
        .await
        .unwrap_err();
    assert!(matches!(err, AuthentikError::MissingCredentials(_)));

    // Authentik 403 returns Forbidden without leaking raw upstream body
    let err = client
        .fetch_user_applications(&oidc_user, Some("bad-scope-token"), &cfg, false)
        .await
        .unwrap_err();
    match err {
        AuthentikError::Forbidden(msg) => assert!(!msg.contains(secret_body)),
        other => panic!("expected Forbidden, got {other:?}"),
    }

    handle.abort();
}

#[tokio::test]
async fn catalog_overlay_resolves_relative_urls_flags_percent_encoding_and_collisions() {
    let ak_json = json!([
        {
            "pk": "1",
            "name": "Internal App",
            "slug": "my app",
            "group": "Core",
            "launch_url": "/application/o/my-app/launch/",
            "open_in_new_tab": false,
            "meta_icon": "fa://fas fa-server",
            "meta_description": "",
            "meta_publisher": ""
        },
        {
            "pk": "2",
            "name": "Templated",
            "slug": "templated",
            "group": "Core",
            "launch_url": "https://app.example.com?user=%(username)s",
            "open_in_new_tab": null,
            "meta_icon": "https://auth.example.com/media/icons/templated.svg",
            "meta_description": "",
            "meta_publisher": ""
        }
    ]);
    let mut apps: Vec<autoland_authentik::AuthentikApplication> =
        serde_json::from_value(ak_json).unwrap();
    apps[1].has_user_placeholder = true;

    let mut cfg = Config::default();
    cfg.authentik.public_url = "https://auth.example.com".to_string();
    cfg.authentik.internal_url = "http://authentik.svc:9000".to_string();
    cfg.portal.open_links_in_new_tab_default = true;
    cfg.bookmarks = vec![
        BookmarkConfig {
            id: "templated".to_string(),
            name: "Colliding Bookmark".to_string(),
            url: "https://colliding.example.com".to_string(),
            ..BookmarkConfig::default()
        },
        BookmarkConfig {
            id: "bm-1".to_string(),
            name: "Clean Bookmark".to_string(),
            url: "https://bm.example.com".to_string(),
            ..BookmarkConfig::default()
        },
    ];

    let user = principal("u-1", "bob", "users", AuthMethod::Oidc);
    let merged = merge_portal_catalog(apps, &user, &cfg);

    // Colliding bookmark omitted; remaining 3 entries kept
    assert_eq!(merged.apps.len(), 3);
    let my_app = merged.apps.iter().find(|a| a.slug == "my app").unwrap();
    assert_eq!(
        my_app.launch_url,
        "https://auth.example.com/application/o/my-app/launch/"
    );
    // Explicit false overrides portal default true
    assert!(!my_app.open_in_new_tab);
    // fa:// specifier skipped cleanly
    assert!(my_app.icon_url.is_none());
    assert!(my_app.icon_name.is_none());
    assert!(!merged.icon_sources.contains_key("my app"));
    // Percent encoding uses %20 instead of +
    assert!(
        autoland_authentik::resolve_icon_url(
            "https://auth.example.com/media/icons/templated.svg",
            "dark",
            &cfg
        )
        .unwrap()
        .as_str()
        .starts_with("http://authentik.svc:9000/media/icons/templated.svg")
    );

    let templated = merged.apps.iter().find(|a| a.slug == "templated").unwrap();
    // Placeholder URL omitted from shared probe targets
    assert!(templated.probe_url.is_none());
    assert!(templated.open_in_new_tab);
    assert_eq!(
        merged.apps.iter().find(|a| a.id == "my app").unwrap().name,
        "Internal App"
    );
}

#[tokio::test]
async fn resolve_icon_fields_supports_bare_slugs_iconify_and_urls() {
    let cfg = Config {
        bookmarks: vec![
            BookmarkConfig {
                id: "bm-brand".to_string(),
                name: "Proxmox".to_string(),
                url: "https://pve.example.com".to_string(),
                icon: Some("proxmox".to_string()),
                ..BookmarkConfig::default()
            },
            BookmarkConfig {
                id: "bm-iconify".to_string(),
                name: "Server".to_string(),
                url: "https://srv.example.com".to_string(),
                icon: Some("i-lucide-server".to_string()),
                ..BookmarkConfig::default()
            },
            BookmarkConfig {
                id: "bm-fa".to_string(),
                name: "FA".to_string(),
                url: "https://fa.example.com".to_string(),
                icon: Some("fa://fas fa-server".to_string()),
                ..BookmarkConfig::default()
            },
            BookmarkConfig {
                id: "bm-bad".to_string(),
                name: "Bad".to_string(),
                url: "https://bad.example.com".to_string(),
                icon: Some("javascript:alert(1)".to_string()),
                ..BookmarkConfig::default()
            },
        ],
        ..Config::default()
    };

    let user = principal("u-1", "bob", "users", AuthMethod::Dev);
    let merged = merge_portal_catalog(Vec::new(), &user, &cfg);

    let brand = merged.apps.iter().find(|a| a.id == "bm-brand").unwrap();
    assert_eq!(brand.icon_name.as_deref(), Some("proxmox"));
    assert!(brand.icon_url.is_none());

    let iconify = merged.apps.iter().find(|a| a.id == "bm-iconify").unwrap();
    assert_eq!(iconify.icon_name.as_deref(), Some("i-lucide-server"));
    assert!(iconify.icon_url.is_none());

    let fa = merged.apps.iter().find(|a| a.id == "bm-fa").unwrap();
    assert!(fa.icon_name.is_none());
    assert!(fa.icon_url.is_none());

    let bad = merged.apps.iter().find(|a| a.id == "bm-bad").unwrap();
    assert!(bad.icon_name.is_none());
    assert!(bad.icon_url.is_none());
}

#[tokio::test]
async fn trusted_proxy_missing_user_is_forbidden_and_bad_service_token_is_api_status() {
    let mock_ak = Router::new()
        .route(
            "/api/v3/core/users/",
            get(|Query(q): Query<UsersQuery>| async move {
                if q.username.as_deref() == Some("known") {
                    Json(json!({ "results": [{ "pk": 42, "username": "known" }] }))
                } else {
                    Json(json!({ "results": [] }))
                }
            }),
        )
        .route(
            "/api/v3/core/applications/",
            get(|| async { (StatusCode::UNAUTHORIZED, "invalid service token") }),
        );
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, mock_ak).await;
    });

    let mut cfg = Config::default();
    cfg.authentik.internal_url = format!("http://{addr}");
    cfg.authentik.api_token = Some("bad-service-token".to_string());

    let client = AuthentikClient::new(5000).unwrap();

    let missing_user = principal("u-missing", "ghost", "users", AuthMethod::ForwardAuth);
    let err = client
        .fetch_user_applications(&missing_user, None, &cfg, false)
        .await
        .unwrap_err();
    assert!(matches!(err, AuthentikError::Forbidden(_)), "got {err:?}");

    let known_user = principal("u-known", "known", "users", AuthMethod::ForwardAuth);
    let err = client
        .fetch_user_applications(&known_user, None, &cfg, false)
        .await
        .unwrap_err();
    assert!(
        matches!(err, AuthentikError::ApiStatus { status: 401, .. }),
        "got {err:?}"
    );

    handle.abort();
}

#[tokio::test]
async fn applications_scope_reads_userinfo_and_never_the_api() {
    let ak = Router::new().route(
        "/application/o/userinfo/",
        get(|headers: HeaderMap| async move {
            let bearer = headers["authorization"].to_str().unwrap().to_string();
            match bearer.as_str() {
                "Bearer new-login" => Ok(Json(json!({
                    "sub": "u-1",
                    "applications": [
                        { "pk": "1", "name": "Keto", "slug": "keto", "group": "Platform",
                          "launch_url": "https://keto.example.com", "open_in_new_tab": false,
                          "meta_icon": null, "meta_description": "", "meta_publisher": "" },
                        { "pk": "2", "name": "Outside", "slug": "outside", "group": "",
                          "launch_url": "blank://blank", "open_in_new_tab": false,
                          "meta_icon": null, "meta_description": "", "meta_publisher": "" }
                    ]
                }))),
                "Bearer old-login" => Ok(Json(json!({ "sub": "u-2" }))),
                _ => Err(StatusCode::UNAUTHORIZED),
            }
        }),
    );
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, ak).await;
    });

    let mut cfg = Config::default();
    cfg.authentik.internal_url = format!("http://{addr}");
    cfg.auth.oidc.scopes = vec!["openid".to_string(), "applications".to_string()];
    let client = AuthentikClient::new(5000).unwrap();

    let bob = principal("u-1", "bob", "users", AuthMethod::Oidc);
    let apps = client
        .fetch_user_applications(&bob, Some("new-login"), &cfg, false)
        .await
        .unwrap();
    let slugs: Vec<&str> = apps.iter().map(|a| a.slug.as_str()).collect();
    assert_eq!(slugs, vec!["keto"]);

    // A login from before the scope, and a rejected token: both ask for a new login.
    let eve = principal("u-2", "eve", "users", AuthMethod::Oidc);
    for token in ["old-login", "expired"] {
        let err = client
            .fetch_user_applications(&eve, Some(token), &cfg, false)
            .await
            .unwrap_err();
        assert!(
            matches!(err, AuthentikError::MissingCredentials(_)),
            "{token}"
        );
    }

    handle.abort();
}
