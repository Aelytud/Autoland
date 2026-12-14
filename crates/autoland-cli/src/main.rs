use std::io::BufRead as _;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Context as _;
use autoland_core::{Config, ConfigStore, build_rbac_service};
use autoland_health::{HealthRegistry, spawn_prober};
use autoland_server::AppState;
use clap::{Parser, Subcommand};
use kronos_config::{AppConfig as _, Source};
use kronos_rbac::{FileRbacStore, MemoryRbacStore, RbacStore};
use metrics::counter;

#[derive(Debug, Parser)]
#[command(
    name = "autoland",
    version,
    about = "Autoland – Kubernetes-native application portal powered by Authentik"
)]
struct Cli {
    /// Path to `autoland.yaml` (default: `./autoland.yaml` if present).
    #[arg(long, short, env = "AUTOLAND_CONFIG", global = true)]
    config: Option<PathBuf>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Run the Autoland API server and health prober.
    Serve,
    /// Load and validate the configuration (including environment overrides).
    ValidateConfig,
    /// Print or write the JSON Schema of `autoland.yaml`.
    Schema {
        #[arg(long, short)]
        output: Option<PathBuf>,
    },
    /// Read a password from stdin and print its argon2id hash for `auth.local.users`.
    HashPassword,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let source = Source {
        path: cli.config.clone(),
    };

    match cli.command {
        Commands::Schema { output } => {
            kronos_config::write_schema::<Config>(output.as_deref())?;
            Ok(())
        }
        Commands::HashPassword => {
            let mut line = String::new();
            std::io::stdin().lock().read_line(&mut line)?;
            let password = line.trim_end_matches(['\r', '\n']);
            anyhow::ensure!(!password.is_empty(), "empty password");
            println!("{}", kronos_auth::hash_password(password)?);
            Ok(())
        }
        Commands::ValidateConfig => {
            kronos_config::load::<Config>(&source)?;
            println!("configuration is valid");
            Ok(())
        }
        Commands::Serve => serve(source).await,
    }
}

async fn serve(source: Source) -> anyhow::Result<()> {
    let cfg: Config = kronos_config::load(&source)?;
    kronos_telemetry::init_tracing(Config::APP, &cfg.telemetry)?;
    let metrics = kronos_telemetry::init_metrics()?;
    let shutdown = kronos_http::shutdown_token();

    // Portal content (apps, bookmarks, overrides, health, widgets) is hot-reloaded;
    // server and auth settings apply on restart.
    let config: ConfigStore = match &source.path {
        Some(path) => kronos_config::reload::watch(path.clone(), cfg.clone())?,
        None => ConfigStore::fixed(cfg.clone()),
    };

    let health = HealthRegistry::new();
    health.sync_static_targets(&cfg);

    let rbac_store: Arc<dyn RbacStore> = if let Some(path) = &cfg.rbac_store_path {
        Arc::new(FileRbacStore::open_or_fallback(path))
    } else {
        tracing::warn!(
            "rbac_store_path is not configured; RBAC group changes are stored in memory only and will not survive restarts"
        );
        Arc::new(MemoryRbacStore::new())
    };
    let rbac = build_rbac_service(rbac_store, &cfg);
    rbac.ensure_defaults()
        .await
        .context("failed to initialize RBAC groups")?;

    let auth = kronos_auth::Auth::builder(cfg.auth.clone(), &cfg.server)
        .permission_resolver(Arc::new(rbac.clone()))
        .build()
        .context("failed to initialize authentication")?;
    let state = AppState::build(
        config.clone(),
        health.clone(),
        rbac.clone(),
        shutdown.clone(),
    )?;

    {
        let health = health.clone();
        let authentik = state.authentik.clone();
        let icon_proxy = state.icon_proxy.clone();
        let mut updates = config.subscribe();
        let shutdown = shutdown.clone();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    () = shutdown.cancelled() => break,
                    changed = updates.changed() => {
                        if changed.is_err() {
                            break;
                        }
                        let next = updates.borrow_and_update().clone();
                        counter!("autoland_config_reloads_total").increment(1);
                        authentik.clear_caches();
                        icon_proxy.clear_cache();
                        health.sync_static_targets(&next);
                    }
                }
            }
        });
    }
    spawn_prober(config, health, shutdown.clone());

    let server = kronos_http::Server::new(cfg.server.clone()).with_metrics(metrics);
    {
        let rbac_check = rbac;
        server.health().add_check("rbac", move || {
            let rbac = rbac_check.clone();
            async move {
                rbac.list_groups()
                    .await
                    .map(|_| ())
                    .map_err(|e| format!("RBAC store check failed: {e}"))
            }
        });
    }
    server
        .serve(auth.install(autoland_server::router(state)), shutdown)
        .await
}
