use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use autoland_auth::{
    AuthError, AuthUser, Authenticator, CookieOptions, OidcAuthenticator, OidcTokens, Principal,
    SessionCipher, SessionPayload, auth_middleware, clear_chunked_cookies, extract_groups,
    read_chunked_cookies, sanitize_return_to, write_chunked_cookies,
};
use autoland_config::{AuthConfig, AuthMode, OidcConfig, TrustedProxyConfig};
use axum::Router;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::header::{COOKIE, ORIGIN, SET_COOKIE};
use axum::http::{HeaderMap, Request, StatusCode};
use axum::middleware;
use axum::routing::get;
use axum_extra::extract::CookieJar;
use chrono::Utc;
use serde_json::json;
use tokio::net::TcpListener;
use tower::ServiceExt;

fn sample_principal() -> Principal {
    Principal {
        uid: "uid-42".to_string(),
        username: "alice".to_string(),
        email: Some("alice@example.org".to_string()),
        groups: vec!["users".to_string(), "admins".to_string()],
        is_admin: true,
    }
}

#[test]
fn session_cipher_roundtrip_tamper_and_expiry() {
    let cipher = SessionCipher::from_secret("super-strong-secret-for-autoland-tests").unwrap();
    let tokens = OidcTokens {
        access_token: "access.jwt.payload".to_string(),
        refresh_token: Some("refresh.token.value".to_string()),
        expires_at: Utc::now().timestamp() + 300,
    };

    let sealed = cipher
        .seal_session(&sample_principal(), Some(&tokens), 3600)
        .unwrap();
    let opened = cipher.open_session(&sealed).unwrap();
    assert_eq!(opened.principal, sample_principal());
    assert_eq!(opened.oidc_tokens, Some(tokens));

    // Tampered token fails AEAD
    let mut chars: Vec<char> = sealed.chars().collect();
    let last = chars.len() - 1;
    chars[last] = if chars[last] == 'A' { 'B' } else { 'A' };
    let tampered: String = chars.into_iter().collect();
    assert!(cipher.open_session(&tampered).is_err());

    // Expired session fails
    let expired = cipher
        .seal_json(&SessionPayload {
            principal: sample_principal(),
            oidc_tokens: None,
            expires_at: Utc::now().timestamp() - 5,
        })
        .unwrap();
    assert!(matches!(
        cipher.open_session(&expired),
        Err(AuthError::Unauthenticated(_))
    ));
}

#[test]
fn chunked_cookies_roundtrip_small_and_oversized_tokens() {
    let opts = CookieOptions {
        name: "autoland_session".to_string(),
        path: "/".to_string(),
        domain: None,
        secure: false,
        max_age_secs: Some(3600),
    };

    // Small single-cookie token
    let small = "abc123smalltoken";
    let jar = write_chunked_cookies(CookieJar::new(), &opts, small).unwrap();
    assert_eq!(
        read_chunked_cookies(&jar, "autoland_session").as_deref(),
        Some(small)
    );

    // Oversized (>6 KiB) token splits cleanly across chunks and reassembles identically
    let cipher = SessionCipher::random();
    let huge_access_token = "X".repeat(9500);
    let huge_refresh_token = "Y".repeat(3500);
    let tokens = OidcTokens {
        access_token: huge_access_token,
        refresh_token: Some(huge_refresh_token),
        expires_at: Utc::now().timestamp() + 300,
    };
    let sealed = cipher
        .seal_session(&sample_principal(), Some(&tokens), 3600)
        .unwrap();

    // Even compressed, force > 4 KiB uncompressible random-like base64 string for chunk test
    let large_ascii = "A1b2C3d4".repeat(900); // 7200 bytes
    let jar = write_chunked_cookies(CookieJar::new(), &opts, &large_ascii).unwrap();
    assert!(jar.get("autoland_session.0").is_some());
    assert!(jar.get("autoland_session.1").is_some());
    assert_eq!(
        read_chunked_cookies(&jar, "autoland_session").as_deref(),
        Some(large_ascii.as_str())
    );

    // Ensure session cipher token also survives write/read
    let jar2 = write_chunked_cookies(CookieJar::new(), &opts, &sealed).unwrap();
    let reassembled = read_chunked_cookies(&jar2, "autoland_session").unwrap();
    let opened = cipher.open_session(&reassembled).unwrap();
    assert_eq!(opened.oidc_tokens, Some(tokens));

    // Clear removes main + chunks
    let cleared = clear_chunked_cookies(jar, &opts);
    assert!(read_chunked_cookies(&cleared, "autoland_session").is_none());
}

#[test]
fn trusted_proxy_is_fail_closed_and_normalizes_ipv4_mapped_v6() {
    let cfg = AuthConfig {
        mode: AuthMode::TrustedProxy,
        admin_groups: vec!["admins".to_string()],
        trusted_proxy: TrustedProxyConfig {
            trusted_cidrs: vec!["10.42.0.0/16".to_string()],
            shared_secret_header: Some("X-Autoland-Secret".to_string()),
            shared_secret_value: Some("secret-value".to_string()),
            ..TrustedProxyConfig::default()
        },
        ..AuthConfig::default()
    };

    let auth = Authenticator::from_config(&cfg, None).unwrap();
    let mut headers = HeaderMap::new();
    headers.insert("X-Autoland-Secret", "secret-value".parse().unwrap());
    headers.insert("X-authentik-username", "alice".parse().unwrap());
    headers.insert("X-authentik-uid", "u-1".parse().unwrap());
    headers.insert("X-authentik-groups", "users|admins".parse().unwrap());

    // Valid IPv4
    let user = auth
        .authenticate_headers(Some(IpAddr::V4(Ipv4Addr::new(10, 42, 3, 9))), &headers)
        .unwrap();
    assert_eq!(user.principal.username, "alice");
    assert!(user.principal.is_admin);

    // Valid IPv4-mapped IPv6
    let mapped = IpAddr::V6(Ipv6Addr::new(0, 0, 0, 0, 0, 0xffff, 0x0a2a, 0x0309));
    assert!(auth.authenticate_headers(Some(mapped), &headers).is_ok());

    // Missing IP -> rejected
    assert!(auth.authenticate_headers(None, &headers).is_err());

    // Untrusted IP -> rejected
    assert!(
        auth.authenticate_headers(Some(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 5))), &headers)
            .is_err()
    );

    // Empty CIDRs -> rejected
    let mut empty_cfg = cfg.clone();
    empty_cfg.trusted_proxy.trusted_cidrs.clear();
    let empty_auth = Authenticator::from_config(&empty_cfg, None).unwrap();
    assert!(
        empty_auth
            .authenticate_headers(Some(IpAddr::V4(Ipv4Addr::new(10, 42, 3, 9))), &headers)
            .is_err()
    );

    // Wrong secret -> rejected
    headers.insert("X-Autoland-Secret", "wrong".parse().unwrap());
    assert!(
        auth.authenticate_headers(Some(IpAddr::V4(Ipv4Addr::new(10, 42, 3, 9))), &headers)
            .is_err()
    );
}

#[test]
fn oidc_helpers_and_logout_csrf_origin_validation() {
    let mut claims = BTreeMap::new();
    claims.insert("groups".to_string(), json!(["devs", "admins"]));
    assert_eq!(extract_groups(&claims, "groups"), vec!["devs", "admins"]);

    assert_eq!(sanitize_return_to(Some("/?tab=all"), "/"), "/?tab=all");
    assert_eq!(sanitize_return_to(Some("https://evil.test"), "/"), "/");
    assert_eq!(sanitize_return_to(Some("//evil.test/a"), "/"), "/");

    let oidc = OidcAuthenticator::new(
        OidcConfig {
            issuer_url: "https://auth.example.com/application/o/autoland/".to_string(),
            client_id: "autoland".to_string(),
            redirect_url: "https://autoland.example.com/auth/callback".to_string(),
            ..OidcConfig::default()
        },
        Some("https://autoland.example.com".to_string()),
        vec!["admins".to_string()],
        SessionCipher::random(),
        "autoland_session".to_string(),
        3600,
        60,
        true,
        None,
    )
    .unwrap();

    let mut same_origin = HeaderMap::new();
    same_origin.insert(ORIGIN, "https://autoland.example.com".parse().unwrap());
    assert!(oidc.validate_logout_origin(&same_origin).is_ok());

    let mut cross_origin = HeaderMap::new();
    cross_origin.insert(ORIGIN, "https://attacker.example".parse().unwrap());
    assert!(matches!(
        oidc.validate_logout_origin(&cross_origin),
        Err(AuthError::Forbidden(_))
    ));

    let missing_headers = HeaderMap::new();
    assert!(matches!(
        oidc.validate_logout_origin(&missing_headers),
        Err(AuthError::Forbidden(_))
    ));
}

#[tokio::test]
async fn oidc_middleware_transparently_refreshes_expiring_access_token() {
    // Spin up a minimal mock OIDC provider exposing discovery + token refresh endpoints
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://{addr}");

    let issuer_url = base_url.clone();
    let mock_idp = Router::new()
        .route(
            "/.well-known/openid-configuration",
            get(move || {
                let issuer = issuer_url.clone();
                async move {
                    axum::Json(json!({
                        "issuer": issuer,
                        "authorization_endpoint": format!("{issuer}/authorize"),
                        "token_endpoint": format!("{issuer}/token"),
                        "jwks_uri": format!("{issuer}/jwks"),
                        "response_types_supported": ["code"],
                        "subject_types_supported": ["public"],
                        "id_token_signing_alg_values_supported": ["RS256"]
                    }))
                }
            }),
        )
        .route("/jwks", get(|| async { axum::Json(json!({ "keys": [] })) }))
        .route(
            "/token",
            axum::routing::post(|| async {
                axum::Json(json!({
                    "access_token": "fresh-access-token",
                    "token_type": "Bearer",
                    "expires_in": 900,
                    "refresh_token": "fresh-refresh-token"
                }))
            }),
        );

    let server_handle = tokio::spawn(async move {
        let _ = axum::serve(listener, mock_idp).await;
    });

    let cfg = AuthConfig {
        mode: AuthMode::Oidc,
        session_secret: Some("oidc-refresh-test-secret-key-32b!".to_string()),
        token_refresh_skew_secs: 60,
        cookie_secure: false,
        oidc: OidcConfig {
            issuer_url: base_url.clone(),
            client_id: "autoland".to_string(),
            client_secret: Some("secret".to_string()),
            redirect_url: "http://127.0.0.1:3000/auth/callback".to_string(),
            ..OidcConfig::default()
        },
        ..AuthConfig::default()
    };

    let auth = Authenticator::from_config(&cfg, Some("http://127.0.0.1:3000".to_string())).unwrap();
    let cipher = SessionCipher::from_secret("oidc-refresh-test-secret-key-32b!").unwrap();

    // Seal a session whose access_token expires in 10s (within 60s skew window)
    let expiring_tokens = OidcTokens {
        access_token: "old-access-token".to_string(),
        refresh_token: Some("initial-refresh-token".to_string()),
        expires_at: Utc::now().timestamp() + 10,
    };
    let sealed = cipher
        .seal_session(&sample_principal(), Some(&expiring_tokens), 3600)
        .unwrap();

    let opts = CookieOptions {
        name: "autoland_session".to_string(),
        path: "/".to_string(),
        domain: None,
        secure: false,
        max_age_secs: Some(3600),
    };
    let jar = write_chunked_cookies(CookieJar::new(), &opts, &sealed).unwrap();
    let cookie_header = jar
        .iter()
        .filter(|c| !c.value().is_empty())
        .map(|c| format!("{}={}", c.name(), c.value()))
        .collect::<Vec<_>>()
        .join("; ");

    let app = Router::new()
        .route(
            "/whoami",
            get(|AuthUser(user): AuthUser| async move { user.oidc_tokens.unwrap().access_token }),
        )
        .layer(middleware::from_fn_with_state(
            auth.clone(),
            auth_middleware,
        ))
        .with_state(auth);

    let mut req = Request::builder()
        .uri("/whoami")
        .header(COOKIE, cookie_header)
        .body(Body::empty())
        .unwrap();
    req.extensions_mut()
        .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 4242))));

    let resp = app.oneshot(req).await.unwrap();
    let status = resp.status();
    let set_cookie = resp.headers().get(SET_COOKIE).cloned();
    let body = axum::body::to_bytes(resp.into_body(), 4096).await.unwrap();
    assert_eq!(
        status,
        StatusCode::OK,
        "unexpected body: {}",
        std::str::from_utf8(&body).unwrap_or("<non-utf8>")
    );
    assert!(set_cookie.is_some(), "expected refreshed Set-Cookie header");
    assert_eq!(std::str::from_utf8(&body).unwrap(), "fresh-access-token");

    server_handle.abort();
}
