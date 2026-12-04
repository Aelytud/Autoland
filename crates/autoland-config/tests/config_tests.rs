use std::collections::HashMap;
use std::time::Duration;

use autoland_config::{
    AppConfig, AuthMode, ConfigStore, ReloadOutcome, generate_json_schema_pretty,
    spawn_config_watcher,
};
use tempfile::NamedTempFile;
use tokio::sync::{mpsc, watch};

#[test]
fn parses_and_validates_oidc_config_with_env_overrides() {
    let yaml = r#"
portal:
  title: "Homelab Portal"
auth:
  mode: oidc
  oidc:
    issuerUrl: "https://auth.example.com/application/o/autoland/"
    clientId: "autoland"
    redirectUrl: "https://autoland.example.com/auth/callback"
authentik:
  internalUrl: "http://authentik.authentik.svc:9000"
  publicUrl: "https://auth.example.com"
bookmarks:
  - id: "pve"
    name: "Proxmox"
    group: "Infrastructure"
    url: "https://pve.internal.example.com"
    allowedGroups: ["admins"]
"#;

    let mut cfg = AppConfig::from_yaml_str(yaml).expect("valid yaml");
    let env = HashMap::from([
        (
            "AUTOLAND_SESSION_SECRET",
            "super-secret-32-bytes-minimum-key!",
        ),
        ("AUTOLAND_OIDC_CLIENT_SECRET", "oidc-secret"),
    ]);
    cfg.apply_env_overrides_with(|k| env.get(k).map(|v| (*v).to_string()))
        .expect("env overrides");
    cfg.validate().expect("validation succeeds");

    assert_eq!(cfg.auth.mode, AuthMode::Oidc);
    assert_eq!(
        cfg.auth.session_secret.as_deref(),
        Some("super-secret-32-bytes-minimum-key!")
    );
    assert_eq!(cfg.auth.oidc.client_secret.as_deref(), Some("oidc-secret"));
    assert_eq!(cfg.bookmarks.len(), 1);
}

#[test]
fn validation_rejects_missing_secrets_bad_cidrs_and_duplicate_bookmarks() {
    let yaml = r#"
auth:
  mode: trusted-proxy
  trustedProxy:
    trustedCidrs: ["not-a-cidr"]
    sharedSecretHeader: "X-Secret"
authentik:
  internalUrl: "https://auth.example.com"
bookmarks:
  - id: "dup"
    name: "A"
    url: "https://a.example.com"
  - id: "dup"
    name: "B"
    url: "https://b.example.com"
"#;

    let cfg = AppConfig::from_yaml_str(yaml).expect("valid yaml syntax");
    let err = cfg.validate().expect_err("must fail validation");
    let msg = err.to_string();
    assert!(msg.contains("invalid CIDR"), "unexpected: {msg}");
    assert!(msg.contains("sharedSecretValue"), "unexpected: {msg}");
    assert!(msg.contains("apiToken"), "unexpected: {msg}");
    assert!(msg.contains("duplicate bookmark id"), "unexpected: {msg}");
}

#[test]
fn schema_generation_is_deterministic() {
    let s1 = generate_json_schema_pretty().expect("schema 1");
    let s2 = generate_json_schema_pretty().expect("schema 2");
    assert_eq!(s1, s2);
    assert!(s1.contains("\"portal\""));
    assert!(s1.contains("\"authentik\""));
    assert!(s1.contains("\"health\""));
}

#[tokio::test]
async fn hot_reload_swaps_valid_config_and_keeps_active_config_on_invalid_update() {
    let tmp = NamedTempFile::new().expect("temp file");
    let initial_yaml = r#"
portal:
  title: "Initial Autoland"
auth:
  mode: dev
"#;
    std::fs::write(tmp.path(), initial_yaml).expect("write initial");

    let initial = AppConfig::load_from_file(tmp.path()).expect("load initial");
    let store = ConfigStore::new(initial);

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let (tx, mut rx) = mpsc::unbounded_channel();
    spawn_config_watcher(
        tmp.path().to_path_buf(),
        store.clone(),
        Duration::from_millis(50),
        shutdown_rx,
        move |outcome| {
            let _ = tx.send(outcome);
        },
    );

    // Valid update swaps title
    std::fs::write(
        tmp.path(),
        r#"
portal:
  title: "Reloaded Autoland"
auth:
  mode: dev
"#,
    )
    .expect("write valid update");

    let outcome = tokio::time::timeout(Duration::from_secs(2), rx.recv())
        .await
        .expect("watcher timeout")
        .expect("outcome");
    assert_eq!(outcome, ReloadOutcome::Reloaded);
    assert_eq!(store.current().portal.title, "Reloaded Autoland");

    // Invalid YAML update fails reload but keeps Reloaded Autoland active
    std::fs::write(tmp.path(), "portal:\n  title: [invalid").expect("write malformed yaml");

    let outcome = tokio::time::timeout(Duration::from_secs(2), rx.recv())
        .await
        .expect("watcher timeout")
        .expect("outcome");
    assert_eq!(outcome, ReloadOutcome::Failed);
    assert_eq!(store.current().portal.title, "Reloaded Autoland");

    let _ = shutdown_tx.send(true);
}
