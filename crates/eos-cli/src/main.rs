use std::path::PathBuf;

use anyhow::Context;
use clap::{Parser, Subcommand};
use eos_config::{AppConfig, AuthMode, LogFormat, generate_json_schema_pretty};
use tracing::info;
use tracing_subscriber::{EnvFilter, fmt};

#[derive(Debug, Parser)]
#[command(
    name = "eos",
    version,
    about = "Eos – Zero-database Kubernetes-native application portal powered by Authentik"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Start the Eos HTTP API and health prober server.
    Serve {
        /// Path to `eos.yaml`.
        #[arg(long, short, env = "EOS_CONFIG", default_value = "eos.yaml")]
        config: PathBuf,
        /// Optional auth mode override (`oidc`, `trusted-proxy`, or `dev`).
        #[arg(long)]
        mode: Option<String>,
        /// Optional listen address override (e.g. `127.0.0.1:8080`).
        #[arg(long)]
        bind: Option<String>,
    },
    /// Validate an `eos.yaml` configuration file (including environment overrides).
    ValidateConfig {
        /// Path to the YAML configuration file to validate.
        #[arg(long, short)]
        file: PathBuf,
    },
    /// Generate the JSON Schema for `eos.yaml`.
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
            let mut cfg = if config.exists() {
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
            info!(mode = %cfg.auth.mode, bind = %cfg.server.bind_addr, "starting eos server");
            anyhow::bail!("eos-server entrypoint is scheduled for M1/M3");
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
