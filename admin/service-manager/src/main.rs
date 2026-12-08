use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use tracing::{info, warn};

mod runit;
mod tui;
mod gui;
mod service;

use runit::RunitManager;
use service::Service;

#[derive(Parser)]
#[command(name = "svcmgr", version, about = "Service manager for runit")]
struct Cli {
    #[command(subcommand)]
    command: Command,

    /// Runit service directory
    #[arg(short, long, default_value = "/etc/runit/sv")]
    sv_dir: PathBuf,

    /// Runit run directory
    #[arg(short, long, default_value = "/run/runit")]
    run_dir: PathBuf,

    /// Use TUI mode (default)
    #[arg(long)]
    tui: bool,

    /// Use GUI mode
    #[arg(long)]
    gui: bool,

    /// Verbose output
    #[arg(short, long)]
    verbose: bool,
}

#[derive(Subcommand)]
enum Command {
    /// List all services
    List {
        /// Show only enabled services
        #[arg(long)]
        enabled: bool,
        /// Show only running services
        #[arg(long)]
        running: bool,
    },
    /// Show service status
    Status {
        service: String,
    },
    /// Start a service
    Start {
        service: String,
    },
    /// Stop a service
    Stop {
        service: String,
    },
    /// Restart a service
    Restart {
        service: String,
    },
    /// Enable a service (create symlink)
    Enable {
        service: String,
    },
    /// Disable a service (remove symlink)
    Disable {
        service: String,
    },
    /// Show service logs
    Logs {
        service: String,
        /// Follow logs
        #[arg(short, long)]
        follow: bool,
        /// Number of lines to show
        #[arg(short, long, default_value = "100")]
        lines: usize,
    },
    /// Run interactive TUI
    Interactive,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    if cli.verbose {
        tracing_subscriber::fmt::init();
    }

    let manager = RunitManager::new(cli.sv_dir, cli.run_dir);

    match cli.command {
        Command::List { enabled, running } => {
            let services = manager.list_services()?;
            for svc in services {
                if enabled && !svc.enabled { continue; }
                if running && !svc.running { continue; }
                println!("{}", svc);
            }
        }
        Command::Status { service } => {
            let svc = manager.get_service(&service)?;
            println!("{}", svc.detailed_status());
        }
        Command::Start { service } => {
            manager.start_service(&service)?;
            info!("Service '{}' started", service);
        }
        Command::Stop { service } => {
            manager.stop_service(&service)?;
            info!("Service '{}' stopped", service);
        }
        Command::Restart { service } => {
            manager.restart_service(&service)?;
            info!("Service '{}' restarted", service);
        }
        Command::Enable { service } => {
            manager.enable_service(&service)?;
            info!("Service '{}' enabled", service);
        }
        Command::Disable { service } => {
            manager.disable_service(&service)?;
            info!("Service '{}' disabled", service);
        }
        Command::Logs { service, follow, lines } => {
            manager.show_logs(&service, follow, lines).await?;
        }
        Command::Interactive => {
            if cli.gui {
                gui::run_gui(manager).await?;
            } else {
                tui::run_tui(manager).await?;
            }
        }
    }

    Ok(())
}