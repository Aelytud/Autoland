#![allow(clippy::unwrap_used)]

use std::collections::HashSet;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::time::{Duration, Instant};

use autoland_core::{BookmarkConfig, Config, ConfigStore, SsrfConfig};
use autoland_health::{
    HealthRegistry, HealthState, ProbeTarget, SsrfPolicy, validate_ip, validate_url_literal_ip,
};
use axum::Router;
use axum::http::StatusCode;
use axum::http::header::LOCATION;
use axum::routing::get;
use tokio::net::TcpListener;
use url::Url;

#[test]
fn ssrf_policy_blocks_loopback_link_local_metadata_and_allows_cluster_private_ips() {
    let policy = SsrfPolicy::from_config(&SsrfConfig::default()).unwrap();

    // Blocked loopback (IPv4, IPv6, IPv4-mapped IPv6)
    assert!(validate_ip(IpAddr::V4(Ipv4Addr::LOCALHOST), &policy).is_err());
    assert!(validate_ip(IpAddr::V6(Ipv6Addr::LOCALHOST), &policy).is_err());
    let mapped = IpAddr::V6(Ipv6Addr::new(0, 0, 0, 0, 0, 0xffff, 0x7f00, 0x0001));
    assert!(validate_ip(mapped, &policy).is_err());

    // Blocked unspecified & cloud metadata
    assert!(validate_ip(IpAddr::V4(Ipv4Addr::UNSPECIFIED), &policy).is_err());
    assert!(validate_ip(IpAddr::V4(Ipv4Addr::new(169, 254, 169, 254)), &policy).is_err());
    assert!(
        validate_ip(
            IpAddr::V6(Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 1)),
            &policy
        )
        .is_err()
    );

    // Allowed cluster/homelab private RFC1918 targets
    assert!(validate_ip(IpAddr::V4(Ipv4Addr::new(10, 42, 0, 15)), &policy).is_ok());
    assert!(validate_ip(IpAddr::V4(Ipv4Addr::new(192, 168, 10, 50)), &policy).is_ok());

    // URL literal check rejects localhost
    let localhost_url = Url::parse("http://localhost:8080/healthz").unwrap();
    assert!(validate_url_literal_ip(&localhost_url, &policy).is_err());
}

#[tokio::test]
async fn prober_handles_forward_auth_degraded_disabled_and_ssrf_blocking() {
    let app = Router::new()
        .route("/ok", get(|| async { StatusCode::OK }))
        .route(
            "/forward-auth",
            get(|| async { (StatusCode::FOUND, [(LOCATION, "https://auth.example.com")]) }),
        )
        .route("/fail", get(|| async { StatusCode::INTERNAL_SERVER_ERROR }))
        .route(
            "/slow",
            get(|| async {
                tokio::time::sleep(Duration::from_millis(80)).await;
                StatusCode::OK
            }),
        );

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server_handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    let base = format!("http://{addr}");

    // 1. Verify default SSRF policy blocks probing 127.0.0.1
    let ssrf_cfg = Config {
        bookmarks: vec![BookmarkConfig {
            id: "blocked-loopback".to_string(),
            name: "Local".to_string(),
            url: format!("{base}/ok"),
            ..BookmarkConfig::default()
        }],
        ..Config::default()
    };
    let ssrf_store = ConfigStore::fixed(ssrf_cfg);
    let ssrf_registry = HealthRegistry::new();
    ssrf_registry.probe_once(&ssrf_store).await;
    let blocked_snap =
        ssrf_registry.snapshot_for_ids(&HashSet::from(["blocked-loopback".to_string()]));
    assert_eq!(blocked_snap["blocked-loopback"].state, HealthState::Down);
    assert!(
        blocked_snap["blocked-loopback"]
            .message
            .as_deref()
            .unwrap_or("")
            .contains("SSRF")
    );

    // 2. With blockLoopback=false in test config, verify Up, ForwardAuth 302, Down 500, Degraded, Disabled
    let mut cfg = Config::default();
    cfg.health.ssrf.block_loopback = false;
    cfg.health.degraded_threshold_ms = 30;
    cfg.health.follow_redirects = false;
    cfg.health.expected_statuses = vec![200, 302, 401];
    cfg.bookmarks = vec![
        BookmarkConfig {
            id: "app-ok".to_string(),
            name: "OK".to_string(),
            url: format!("{base}/ok"),
            ..BookmarkConfig::default()
        },
        BookmarkConfig {
            id: "app-auth".to_string(),
            name: "ForwardAuth".to_string(),
            url: format!("{base}/forward-auth"),
            ..BookmarkConfig::default()
        },
        BookmarkConfig {
            id: "app-fail".to_string(),
            name: "Fail".to_string(),
            url: format!("{base}/fail"),
            ..BookmarkConfig::default()
        },
        BookmarkConfig {
            id: "app-slow".to_string(),
            name: "Slow".to_string(),
            url: format!("{base}/slow"),
            ..BookmarkConfig::default()
        },
        BookmarkConfig {
            id: "app-disabled".to_string(),
            name: "Disabled".to_string(),
            url: format!("{base}/ok"),
            probe_disabled: true,
            ..BookmarkConfig::default()
        },
    ];

    let store = ConfigStore::fixed(cfg);
    let registry = HealthRegistry::new();
    registry.register_targets(vec![ProbeTarget {
        id: "dyn-app".to_string(),
        url: format!("{base}/ok"),
        expected_statuses: None,
        disabled: false,
        is_static: false,
        last_seen: Instant::now(),
    }]);

    registry.probe_once(&store).await;

    let snap = registry.snapshot_for_ids(&HashSet::from([
        "app-ok".to_string(),
        "app-auth".to_string(),
        "app-fail".to_string(),
        "app-slow".to_string(),
        "app-disabled".to_string(),
        "dyn-app".to_string(),
    ]));

    assert_eq!(snap["app-ok"].state, HealthState::Up);
    assert_eq!(snap["app-auth"].state, HealthState::Up);
    assert_eq!(snap["app-auth"].http_status, Some(302));
    assert_eq!(snap["app-fail"].state, HealthState::Down);
    assert_eq!(snap["app-fail"].http_status, Some(500));
    assert_eq!(snap["app-slow"].state, HealthState::Degraded);
    assert_eq!(snap["app-disabled"].state, HealthState::Disabled);
    assert_eq!(snap["dyn-app"].state, HealthState::Up);

    // 3. Sanitized error messages hide raw probe URLs / loopback IPs; disabled toggle updates snapshot immediately
    let down_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let closed_addr = down_listener.local_addr().unwrap();
    drop(down_listener);

    let mut sanitize_cfg = Config::default();
    sanitize_cfg.health.ssrf.block_loopback = false;
    sanitize_cfg.bookmarks = vec![BookmarkConfig {
        id: "closed-port".to_string(),
        name: "Closed".to_string(),
        url: format!("http://{closed_addr}/secret-health-path"),
        ..BookmarkConfig::default()
    }];
    let sanitize_store = ConfigStore::fixed(sanitize_cfg.clone());
    let sanitize_registry = HealthRegistry::new();
    sanitize_registry.probe_once(&sanitize_store).await;
    let closed_snap =
        sanitize_registry.snapshot_for_ids(&HashSet::from(["closed-port".to_string()]));
    assert_eq!(closed_snap["closed-port"].state, HealthState::Down);
    let msg = closed_snap["closed-port"].message.as_deref().unwrap_or("");
    assert!(!msg.contains(&closed_addr.to_string()));
    assert!(!msg.contains("secret-health-path"));

    // Toggling probe_disabled immediately flips status snapshot to Disabled without needing a probe cycle
    let mut disabled_cfg = sanitize_cfg;
    disabled_cfg.bookmarks[0].probe_disabled = true;
    sanitize_registry.sync_static_targets(&disabled_cfg);
    let toggled_snap =
        sanitize_registry.snapshot_for_ids(&HashSet::from(["closed-port".to_string()]));
    assert_eq!(toggled_snap["closed-port"].state, HealthState::Disabled);

    server_handle.abort();
}
