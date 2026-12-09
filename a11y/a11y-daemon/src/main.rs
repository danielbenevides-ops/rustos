//! RustOS Accessibility Daemon
//!
//! Main entry point for the accessibility subsystem

use std::path::PathBuf;
use std::sync::Arc;
use clap::{Parser, Subcommand};
use tokio::signal;
use tracing::{info, warn, error};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use a11y_core::{A11yContext, init_global, shutdown_global, config::A11yConfig};
use a11y_core::registry::SharedServiceRegistry;
use a11y_core::events::EventBus;
use a11y_core::ipc::{IpcServer, IpcClient};
use a11y_core::utils::expand_tilde;

mod commands;

#[derive(Parser)]
#[command(name = "a11y-daemon", version, about = "RustOS Accessibility Daemon")]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    /// Configuration file path
    #[arg(short, long, global = true)]
    config: Option<PathBuf>,

    /// Enable debug logging
    #[arg(short, long, global = true)]
    debug: bool,
}

#[derive(Subcommand)]
enum Commands {
    /// Start the daemon
    Start {
        /// Run in foreground
        #[arg(short, long)]
        foreground: bool,
    },
    /// Stop the daemon
    Stop,
    /// Restart the daemon
    Restart,
    /// Show daemon status
    Status,
    /// Manage accessibility services
    Service {
        #[command(subcommand)]
        command: ServiceCommands,
    },
    /// Configure accessibility
    Config {
        #[command(subcommand)]
        command: ConfigCommands,
    },
    /// Test accessibility
    Test {
        #[command(subcommand)]
        command: TestCommands,
    },
}

#[derive(Subcommand)]
enum ServiceCommands {
    /// List all services
    List,
    /// Start a service
    Start { name: String },
    /// Stop a service
    Stop { name: String },
    /// Restart a service
    Restart { name: String },
    /// Show service status
    Status { name: String },
}

#[derive(Subcommand)]
enum ConfigCommands {
    /// Show current configuration
    Show,
    /// Edit configuration
    Edit,
    /// Validate configuration
    Validate,
    /// Apply a profile
    ApplyProfile { name: String },
}

#[derive(Subcommand)]
enum TestCommands {
    /// Run test suite
    Run { suite: String },
    /// List test suites
    ListSuites,
    /// Check WCAG compliance
    Wcag { guideline: Option<String> },
    /// Generate report
    Report { format: String },
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    // Initialize logging
    let log_level = if cli.debug { "debug" } else { "info" };
    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::new(log_level))
        .with(tracing_subscriber::fmt::layer())
        .init();

    // Load configuration
    let config_path = cli.config.unwrap_or_else(|| {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("rustos/a11y.toml")
    });

    let config = if config_path.exists() {
        a11y_core::config::load_config(&config_path)?
    } else {
        warn!("Config file not found at {:?}, using defaults", config_path);
        A11yConfig::default()
    };

    // Handle commands
    match cli.command {
        Commands::Start { foreground } => {
            start_daemon(config, config_path, foreground).await?;
        }
        Commands::Stop => {
            stop_daemon().await?;
        }
        Commands::Restart => {
            restart_daemon(config, config_path).await?;
        }
        Commands::Status => {
            show_status().await?;
        }
        Commands::Service { command } => {
            handle_service_command(command).await?;
        }
        Commands::Config { command } => {
            handle_config_command(command, config_path).await?;
        }
        Commands::Test { command } => {
            handle_test_command(command).await?;
        }
    }

    Ok(())
}

async fn start_daemon(config: A11yConfig, config_path: PathBuf, foreground: bool) -> anyhow::Result<()> {
    info!("Starting RustOS Accessibility Daemon");

    // Initialize global context
    let ctx = init_global(config).await?;

    // Start IPC server
    let socket_path = dirs::runtime_dir()
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("a11y-daemon.sock");

    let event_bus = ctx.events();
    let mut ipc_server = IpcServer::new(socket_path.clone(), event_bus);

    // Register service handlers
    // ipc_server.register_handler(Box::new(ScreenReaderHandler::new(ctx.clone())));
    // ipc_server.register_handler(Box::new(MagnifierHandler::new(ctx.clone())));
    // etc.

    ipc_server.start().await?;

    // Set up signal handlers
    let shutdown = async {
        signal::ctrl_c().await.ok();
        info!("Shutdown signal received");
    };

    if foreground {
        info!("Daemon running in foreground (press Ctrl+C to stop)");
        shutdown.await;
        shutdown_global().await?;
    } else {
        // Daemonize
        info!("Daemon started in background");
        // In a real implementation, would fork here
        shutdown.await;
        shutdown_global().await?;
    }

    Ok(())
}

async fn stop_daemon() -> anyhow::Result<()> {
    let mut client = IpcClient::new(
        dirs::runtime_dir()
            .unwrap_or_else(|| PathBuf::from("/tmp"))
            .join("a11y-daemon.sock")
    );

    client.connect().await?;
    client.notify(a11y_core::ipc::IpcMessage::Shutdown).await?;
    info!("Daemon stop signal sent");
    Ok(())
}

async fn restart_daemon(config: A11yConfig, config_path: PathBuf) -> anyhow::Result<()> {
    stop_daemon().await?;
    tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;
    start_daemon(config, config_path, false).await
}

async fn show_status() -> anyhow::Result<()> {
    let mut client = IpcClient::new(
        dirs::runtime_dir()
            .unwrap_or_else(|| PathBuf::from("/tmp"))
            .join("a11y-daemon.sock")
    );

    client.connect().await?;
    client.ping().await?;
    info!("Daemon is running");
    Ok(())
}

async fn handle_service_command(command: ServiceCommands) -> anyhow::Result<()> {
    match command {
        ServiceCommands::List => {
            let ctx = a11y_core::global().ok_or_else(|| anyhow::anyhow!("Daemon not running"))?;
            for service in ctx.registry().list().await {
                println!("{}", service);
            }
        }
        ServiceCommands::Start { name } => {
            let ctx = a11y_core::global().ok_or_else(|| anyhow::anyhow!("Daemon not running"))?;
            if let Some(service) = ctx.registry().get(&name).await {
                service.start().await?;
                info!("Service {} started", name);
            } else {
                error!("Service {} not found", name);
            }
        }
        ServiceCommands::Stop { name } => {
            let ctx = a11y_core::global().ok_or_else(|| anyhow::anyhow!("Daemon not running"))?;
            if let Some(service) = ctx.registry().get(&name).await {
                service.stop().await?;
                info!("Service {} stopped", name);
            } else {
                error!("Service {} not found", name);
            }
        }
        ServiceCommands::Restart { name } => {
            let ctx = a11y_core::global().ok_or_else(|| anyhow::anyhow!("Daemon not running"))?;
            if let Some(service) = ctx.registry().get(&name).await {
                service.stop().await?;
                service.start().await?;
                info!("Service {} restarted", name);
            } else {
                error!("Service {} not found", name);
            }
        }
        ServiceCommands::Status { name } => {
            let ctx = a11y_core::global().ok_or_else(|| anyhow::anyhow!("Daemon not running"))?;
            if let Some(service) = ctx.registry().get(&name).await {
                let health = service.health_check().await?;
                println!("{}", serde_json::to_string_pretty(&health)?);
            } else {
                error!("Service {} not found", name);
            }
        }
    }
    Ok(())
}

async fn handle_config_command(command: ConfigCommands, config_path: PathBuf) -> anyhow::Result<()> {
    let ctx = a11y_core::global().ok_or_else(|| anyhow::anyhow!("Daemon not running"))?;

    match command {
        ConfigCommands::Show => {
            let config = ctx.config().read().await;
            println!("{}", toml::to_string_pretty(&*config)?);
        }
        ConfigCommands::Edit => {
            // Would open editor
            println!("Edit config at {:?}", config_path);
        }
        ConfigCommands::Validate => {
            let warnings = ctx.config().read().await.validate().await?;
            if warnings.is_empty() {
                println!("Configuration is valid");
            } else {
                for warning in warnings {
                    println!("Warning: {}", warning);
                }
            }
        }
        ConfigCommands::ApplyProfile { name } => {
            ctx.config().read().await.apply_profile(&name).await?;
            info!("Applied profile: {}", name);
        }
    }
    Ok(())
}

async fn handle_test_command(command: TestCommands) -> anyhow::Result<()> {
    let ctx = a11y_core::global().ok_or_else(|| anyhow::anyhow!("Daemon not running"))?;

    match command {
        TestCommands::Run { suite } => {
            if let Some(testing) = ctx.registry().get("testing-tools").await {
                let result = testing.run_suite(&suite).await?;
                println!("{}", serde_json::to_string_pretty(&result)?);
            }
        }
        TestCommands::ListSuites => {
            if let Some(testing) = ctx.registry().get("testing-tools").await {
                let suites = testing.list_suites().await?;
                for suite in suites {
                    println!("{}", suite);
                }
            }
        }
        TestCommands::Wcag { guideline } => {
            if let Some(wcag) = ctx.registry().get("wcag").await {
                if let Some(g) = guideline {
                    let status = wcag.check_guideline(&g).await?;
                    println!("{}: {:?}", g, status);
                } else {
                    let report = wcag.check_all().await?;
                    println!("{}", serde_json::to_string_pretty(&report)?);
                }
            }
        }
        TestCommands::Report { format } => {
            if let Some(testing) = ctx.registry().get("testing-tools").await {
                let fmt = match format.as_str() {
                    "html" => a11y_core::traits::ReportFormat::Html,
                    "json" => a11y_core::traits::ReportFormat::Json,
                    "markdown" => a11y_core::traits::ReportFormat::Markdown,
                    _ => a11y_core::traits::ReportFormat::Json,
                };
                let report = testing.generate_report(fmt).await?;
                println!("{}", report);
            }
        }
    }
    Ok(())
}