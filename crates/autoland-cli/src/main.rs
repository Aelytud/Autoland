use std::path::PathBuf;
use std::time::Duration;

use anyhow::Context;
use autoland_auth::Authenticator;
use autoland_config::{
    AppConfig, AuthMode, ConfigStore, LogFormat, ReloadOutcome, generate_json_schema_pretty,
    spawn_config_watcher,
};
use autoland_health::{HealthRegistry, spawn_prober};
use autoland_server::{AppState, init_prometheus_recorder, run_server};
use clap::{Parser, Subcommand};
use metrics::counter;
use tokio::sync::watch;
use tracing::info;
use tracing_subscriber::{EnvFilter, fmt};

#[derive(Debug, Parser)]
#[command(
    name = "autoland",
    version,
    about = "Autoland – Zero-database Kubernetes-native application portal powered by Authentik"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Start the Autoland HTTP API and health prober server.
    Serve {
        /// Path to `autoland.yaml`.
        #[arg(long, short, env = "AUTOLAND_CONFIG", default_value = "autoland.yaml")]
        config: PathBuf,
        /// Optional auth mode override (`oidc`, `trusted-proxy`, or `dev`).
        #[arg(long)]
        mode: Option<String>,
        /// Optional listen address override (e.g. `127.0.0.1:8080`).
        #[arg(long)]
        bind: Option<String>,
    },
    /// Validate an `autoland.yaml` configuration file (including environment overrides).
    ValidateConfig {
        /// Path to the YAML configuration file to validate.
        #[arg(long, short)]
        file: PathBuf,
    },
    /// Generate the JSON Schema for `autoland.yaml`.
    Schema {
        /// Optional output file path; writes to stdout when omitted.
        #[arg(long, short)]
        output: Option<PathBuf>,
    },
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Schema { output } => {
            let schema = generate_json_schema_pretty().context("failed to serialize schema")?;
            if let Some(path) = output {
                if let Some(parent) = path.parent()
                    && !parent.as_os_str().is_empty()
                {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::write(&path, schema)?;
            } else {
                print!("{schema}");
            }
            Ok(())
        }
        Commands::ValidateConfig { file } => {
            let cfg = AppConfig::load_from_file(&file)?;
            println!(
                "Configuration '{}' is valid (auth.mode={}, portal.title='{}').",
                file.display(),
                cfg.auth.mode,
                cfg.portal.title
            );
            Ok(())
        }
        Commands::Serve { config, mode, bind } => {
            let config_exists = config.exists();
            let mut cfg = if config_exists {
                AppConfig::load_from_file(&config)?
            } else {
                let mut default_cfg = AppConfig::default();
                default_cfg.apply_env_overrides()?;
                default_cfg
            };

            if let Some(m) = mode {
                cfg.auth.mode = match m.trim().to_ascii_lowercase().as_str() {
                    "oidc" => AuthMode::Oidc,
                    "trusted-proxy" | "trusted_proxy" => AuthMode::TrustedProxy,
                    "dev" => AuthMode::Dev,
                    other => anyhow::bail!("invalid --mode '{other}'"),
                };
            }
            if let Some(b) = bind {
                cfg.server.bind_addr = b;
            }
            cfg.validate()?;
            init_tracing(cfg.logging.format, &cfg.logging.level);

            let metrics_handle = init_prometheus_recorder();
            let auth = Authenticator::from_app_config(&cfg)
                .context("failed to initialize authenticator")?;
            let config_store = ConfigStore::new(cfg.clone());
            let health = HealthRegistry::new();
            health.sync_static_targets(&cfg);

            let (shutdown_tx, shutdown_rx) = watch::channel(false);
            tokio::spawn(wait_for_shutdown_signal(shutdown_tx));

            // Keep Prometheus histogram upkeep running periodically
            let upkeep_handle = metrics_handle.clone();
            let mut upkeep_rx = shutdown_rx.clone();
            tokio::spawn(async move {
                let mut ticker = tokio::time::interval(Duration::from_secs(10));
                loop {
                    tokio::select! {
                        _ = ticker.tick() => {
                            upkeep_handle.run_upkeep();
                        }
                        res = upkeep_rx.changed() => {
                            if res.is_err() || *upkeep_rx.borrow() {
                                break;
                            }
                        }
                    }
                }
            });

            if config_exists {
                let watcher_store = config_store.clone();
                let watcher_health = health.clone();
                spawn_config_watcher(
                    config.clone(),
                    config_store.clone(),
                    Duration::from_secs(2),
                    shutdown_rx.clone(),
                    move |outcome| match outcome {
                        ReloadOutcome::Reloaded => {
                            counter!("autoland_config_reloads_total", "outcome" => "reloaded")
                                .increment(1);
                            watcher_health.sync_static_targets(&watcher_store.current());
                        }
                        ReloadOutcome::Failed => {
                            counter!("autoland_config_reloads_total", "outcome" => "failed")
                                .increment(1);
                        }
                    },
                );
            }

            spawn_prober(config_store.clone(), health.clone(), shutdown_rx.clone());

            let state = AppState::build(config_store, auth, health, metrics_handle)?;
            info!(mode = %cfg.auth.mode, bind = %cfg.server.bind_addr, "starting autoland server");
            run_server(state, shutdown_rx).await
        }
    }
}

fn init_tracing(format: LogFormat, default_filter: &str) {
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(default_filter));

    match format {
        LogFormat::Json => {
            fmt()
                .with_env_filter(filter)
                .json()
                .with_current_span(true)
                .with_span_list(false)
                .init();
        }
        LogFormat::Pretty => {
            fmt().with_env_filter(filter).pretty().init();
        }
    }
}

async fn wait_for_shutdown_signal(shutdown_tx: watch::Sender<bool>) {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        } else {
            std::future::pending::<()>().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {}
        () = terminate => {}
    }

    info!("shutdown signal received; draining connections");
    let _ = shutdown_tx.send(true);
}
