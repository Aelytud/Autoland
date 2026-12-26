#![allow(clippy::unwrap_used)]

use autoland_core::{Config, KetoWidgetMode};
use kronos_config::{ConfigError, load_str, schema};

const OIDC: &str = r#"
server:
  public_url: "https://autoland.example.com"
auth:
  session:
    secret: "0123456789abcdef0123456789abcdef"
  roles:
    admin: [admins]
  oidc:
    enabled: true
    issuer_url: "https://auth.example.com/application/o/autoland/"
    client_id: autoland
    scopes: [openid, profile, email, goauthentik.io/api]
    keep_tokens: true
authentik:
  internal_url: "http://authentik.authentik.svc:9000"
bookmarks:
  - id: pve
    name: Proxmox
    group: Infrastructure
    url: "https://pve.internal.example.com"
    allowed_groups: [admins]
"#;

fn errors(yaml: &str) -> Vec<String> {
    match load_str::<Config>(yaml) {
        Err(ConfigError::Invalid(errs)) => errs,
        other => panic!("expected validation errors, got {other:?}"),
    }
}

#[test]
fn valid_oidc_config() {
    let cfg = load_str::<Config>(OIDC).unwrap();
    assert!(cfg.auth.oidc.enabled);
    assert_eq!(cfg.bookmarks[0].allowed_groups, vec!["admins"]);
    assert_eq!(cfg.limits.portal_refresh_per_min, 12);
    assert_eq!(cfg.widgets.keto.mode, KetoWidgetMode::ServerProxy);
}

#[test]
fn oidc_requires_keep_tokens_and_secret() {
    let yaml = OIDC
        .replace("keep_tokens: true", "keep_tokens: false")
        .replace(
            "secret: \"0123456789abcdef0123456789abcdef\"",
            "secret: short",
        );
    let errs = errors(&yaml);
    assert!(
        errs.iter().any(|e| e.starts_with("auth.oidc.keep_tokens")),
        "{errs:?}"
    );
    assert!(
        errs.iter().any(|e| e.starts_with("auth.session.secret")),
        "{errs:?}"
    );
}

#[test]
fn forward_auth_requires_service_token() {
    let errs = errors(
        r#"
auth:
  forward_auth:
    enabled: true
    trusted_proxies: ["10.42.0.0/16"]
authentik:
  public_url: "https://auth.example.com"
"#,
    );
    assert!(
        errs.iter().any(|e| e.starts_with("authentik.api_token")),
        "{errs:?}"
    );
}

#[test]
fn dev_only_needs_no_authentik() {
    let cfg = load_str::<Config>(
        r#"
auth:
  dev:
    enabled: true
authentik:
  dev_apps:
    - name: Grafana
      slug: grafana
      launch_url: "https://grafana.local"
"#,
    )
    .unwrap();
    assert_eq!(cfg.authentik.dev_apps.len(), 1);
}

#[test]
fn reports_duplicate_bookmarks_and_bad_urls_together() {
    let yaml = format!("{OIDC}  - id: pve\n    name: Again\n    url: \"ftp://nope\"\n");
    let errs = errors(&yaml);
    assert!(
        errs.iter().any(|e| e.contains("duplicate id 'pve'")),
        "{errs:?}"
    );
    assert!(
        errs.iter().any(|e| e.starts_with("bookmarks.[1].url")),
        "{errs:?}"
    );
}

#[test]
fn unknown_and_legacy_keys_are_rejected() {
    // camelCase keys from the pre-Kronos format must fail loudly.
    assert!(matches!(
        load_str::<Config>("portal:\n  defaultDensity: grid\n"),
        Err(ConfigError::Parse(_))
    ));
    assert!(matches!(
        load_str::<Config>("auth:\n  mode: oidc\n"),
        Err(ConfigError::Parse(_))
    ));
}

#[test]
fn schema_covers_platform_and_app_sections() {
    let s = schema::<Config>();
    for key in [
        "\"server\"",
        "\"auth\"",
        "\"telemetry\"",
        "\"portal\"",
        "\"dev_apps\"",
    ] {
        assert!(s.contains(key), "schema misses {key}");
    }
}

#[test]
fn validates_oidc_api_scope_allowed_hosts_bookmark_ids_and_health_statuses() {
    let yaml = OIDC.replace(
        "scopes: [openid, profile, email, goauthentik.io/api]",
        "scopes: [openid, profile, email]",
    );
    let errs = errors(&yaml);
    assert!(
        errs.iter().any(|e| e.starts_with("auth.oidc.scopes")),
        "{errs:?}"
    );

    let bad_hosts = format!("{OIDC}authentik_extra:\n");
    let _ = bad_hosts;
    let yaml_hosts = OIDC.replace(
        "internal_url: \"http://authentik.authentik.svc:9000\"",
        "internal_url: \"http://authentik.authentik.svc:9000\"\n  icon_proxy:\n    allowed_hosts: [\"https://cdn.example.com/path\", \"cdn.example.com:8443\"]",
    );
    let errs = errors(&yaml_hosts);
    assert!(
        errs.iter()
            .any(|e| e.starts_with("authentik.icon_proxy.allowed_hosts[0]")),
        "{errs:?}"
    );
    assert!(
        errs.iter()
            .any(|e| e.starts_with("authentik.icon_proxy.allowed_hosts[1]")),
        "{errs:?}"
    );

    let yaml_bm = OIDC.replace("id: pve", "id: \"../evil/path\"");
    let errs = errors(&yaml_bm);
    assert!(
        errs.iter().any(|e| e.starts_with("bookmarks.[0].id")),
        "{errs:?}"
    );

    let yaml_health = format!("{OIDC}health:\n  enabled: true\n  expected_statuses: []\n");
    let errs = errors(&yaml_health);
    assert!(
        errs.iter()
            .any(|e| e.starts_with("health.expected_statuses")),
        "{errs:?}"
    );
}

#[test]
fn oidc_needs_one_of_the_two_catalog_scopes() {
    load_str::<Config>(&OIDC.replace("goauthentik.io/api", "applications")).unwrap();
    let errs = errors(&OIDC.replace(", goauthentik.io/api", ""));
    assert!(
        errs.iter().any(|e| e.starts_with("auth.oidc.scopes")),
        "{errs:?}"
    );
}
