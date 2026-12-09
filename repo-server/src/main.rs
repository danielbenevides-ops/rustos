mod config;
mod database;
mod error;
mod gpg;
mod health;
mod mirror;
mod cdn;
mod auth;
mod stats;
mod repository;
mod server;

use crate::config::AppConfig;
use crate::server::run_server;
use clap::Parser;
use std::path::PathBuf;
use tracing_appender;
use tracing_subscriber::{fmt, EnvFilter, prelude::*};

#[derive(Parser, Debug)]
#[command(name = "repo-server", version, about = "RustOS Package Repository Server")]
struct Args {
    #[arg(short, long, default_value = "config.toml")]
    config: PathBuf,
    
    #[arg(short, long)]
    generate_config: bool,
    
    #[arg(long)]
    init_db: bool,
    
    #[arg(long)]
    migrate: bool,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    
    if args.generate_config {
        generate_default_config(&args.config).await?;
        return Ok(());
    }

    let config = AppConfig::load()?;
    
    init_logging(&config.logging)?;
    
    tracing::info!("Starting RustOS Repository Server v{}", env!("CARGO_PKG_VERSION"));
    tracing::info!("Configuration loaded from: {:?}", args.config);
    
    if args.init_db || args.migrate {
        let db = crate::database::Database::new(&config.database).await?;
        tracing::info!("Database initialized/migrated successfully");
        return Ok(());
    }
    
    run_server(config).await?;
    
    Ok(())
}

fn init_logging(config: &crate::config::LoggingConfig) -> anyhow::Result<()> {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new(&config.level));
    
    let fmt_layer = fmt::layer()
        .with_target(true)
        .with_thread_ids(true)
        .with_thread_names(true);
    
    let rotation = match config.rotation.as_str() {
        "hourly" => tracing_appender::rolling::Rotation::HOURLY,
        "daily" => tracing_appender::rolling::Rotation::DAILY,
        "never" => tracing_appender::rolling::Rotation::NEVER,
        _ => tracing_appender::rolling::Rotation::DAILY,
    };
    
    if config.format == "json" {
        let subscriber = tracing_subscriber::registry()
            .with(filter)
            .with(fmt_layer.json());
        
        if config.output == "file" {
            let file_appender = tracing_appender::rolling::RollingFileAppender::new(
                rotation,
                config.file_path.parent().unwrap(),
                config.file_path.file_name().unwrap(),
            );
            let (non_blocking, _guard) = tracing_appender::non_blocking(file_appender);
            let subscriber = subscriber.with(fmt::layer().with_writer(non_blocking).json());
            tracing::subscriber::set_global_default(subscriber)?;
        } else {
            tracing::subscriber::set_global_default(subscriber)?;
        }
    } else {
        let subscriber = tracing_subscriber::registry()
            .with(filter)
            .with(fmt_layer);
        
        if config.output == "file" {
            let file_appender = tracing_appender::rolling::RollingFileAppender::new(
                rotation,
                config.file_path.parent().unwrap(),
                config.file_path.file_name().unwrap(),
            );
            let (non_blocking, _guard) = tracing_appender::non_blocking(file_appender);
            let subscriber = subscriber.with(fmt::layer().with_writer(non_blocking));
            tracing::subscriber::set_global_default(subscriber)?;
        } else {
            tracing::subscriber::set_global_default(subscriber)?;
        }
    }
    
    Ok(())
}

async fn generate_default_config(path: &PathBuf) -> anyhow::Result<()> {
    let config = AppConfig {
        server: Default::default(),
        repository: Default::default(),
        gpg: Default::default(),
        mirror: Default::default(),
        cdn: Default::default(),
        auth: Default::default(),
        rate_limit: Default::default(),
        database: Default::default(),
        redis: Default::default(),
        logging: Default::default(),
        health: Default::default(),
        stats: Default::default(),
    };
    
    let toml = toml::to_string_pretty(&config)?;
    tokio::fs::write(path, toml).await?;
    
    println!("Default configuration written to: {:?}", path);
    Ok(())
}