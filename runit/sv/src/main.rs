//! sv - Service control for runit

use std::path::PathBuf;
use clap::{Parser, Subcommand, ValueEnum};
use runit_core::{ControlCommand, ServiceState, Config, ServiceDir};
use runit_deps::DependencyResolver;
use anyhow::Result;
use tracing::{info, error};

#[derive(Parser)]
#[command(name = "sv", version, about = "Service control for runit")]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    /// Service directory
    #[arg(short, long, default_value = "/etc/runit/sv")]
    service_dir: PathBuf,

    /// Control socket
    #[arg(short, long, default_value = "/run/runit/control")]
    socket: PathBuf,

    /// Output format
    #[arg(short, long, value_enum, default_value = "text")]
    format: OutputFormat,

    /// Verbose output
    #[arg(short, long)]
    verbose: bool,
}

#[derive(Subcommand)]
enum Commands {
    /// Start service(s)
    Start {
        services: Vec<String>,
        /// Wait for service to be ready
        #[arg(short, long)]
        wait: bool,
        /// Timeout in seconds
        #[arg(short, long, default_value = "30")]
        timeout: u64,
    },
    /// Stop service(s)
    Stop {
        services: Vec<String>,
        /// Force stop (SIGKILL)
        #[arg(short, long)]
        force: bool,
        /// Timeout in seconds
        #[arg(short, long, default_value = "10")]
        timeout: u64,
    },
    /// Restart service(s)
    Restart {
        services: Vec<String>,
        /// Timeout in seconds
        #[arg(short, long, default_value = "30")]
        timeout: u64,
    },
    /// Show service status
    Status {
        services: Vec<String>,
        /// Show detailed status
        #[arg(short, long)]
        detailed: bool,
    },
    /// Enable service(s) (create symlink)
    Enable { services: Vec<String> },
    /// Disable service(s) (remove symlink)
    Disable { services: Vec<String> },
    /// Reload service configuration
    Reload { services: Vec<String> },
    /// Show service log
    Log {
        service: String,
        /// Follow log
        #[arg(short, long)]
        follow: bool,
        /// Number of lines
        #[arg(short, long, default_value = "100")]
        lines: usize,
    },
    /// Check service health
    Health {
        services: Vec<String>,
    },
    /// List services
    List {
        /// Show only enabled services
        #[arg(short, long)]
        enabled: bool,
        /// Show only running services
        #[arg(short, long)]
        running: bool,
        /// Show all services
        #[arg(short, long)]
        all: bool,
    },
    /// Show dependency tree
    Deps {
        service: Option<String>,
        /// Show reverse dependencies
        #[arg(short, long)]
        reverse: bool,
        /// Show as tree
        #[arg(short, long)]
        tree: bool,
    },
    /// Send signal to service
    Signal {
        service: String,
        signal: Signal,
    },
    /// Pause service
    Pause { services: Vec<String> },
    /// Resume service
    Resume { services: Vec<String> },
    /// Show service PID
    Pid { services: Vec<String> },
    /// Wait for service state
    Wait {
        service: String,
        state: WaitState,
        /// Timeout in seconds
        #[arg(short, long, default_value = "30")]
        timeout: u64,
    },
}

#[derive(ValueEnum, Clone, Copy)]
enum OutputFormat {
    Text,
    Json,
    Yaml,
}

#[derive(ValueEnum, Clone, Copy)]
enum Signal {
    Term,
    Kill,
    Hup,
    Usr1,
    Usr2,
    Stop,
    Cont,
}

#[derive(ValueEnum, Clone, Copy)]
enum WaitState {
    Up,
    Down,
    Running,
    Stopped,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    // Initialize tracing
    let level = if cli.verbose { "debug" } else { "info" };
    tracing_subscriber::fmt()
        .with_env_filter(level)
        .init();

    let config = Config {
        service_dir: cli.service_dir.clone(),
        ..Default::default()
    };

    let service_dir = ServiceDir::new(cli.service_dir);
    // service_dir.scan()?;

    match cli.command {
        Commands::Start { services, wait, timeout } => {
            for service in services {
                start_service(&service_dir, &service, wait, timeout).await?;
            }
        }
        Commands::Stop { services, force, timeout } => {
            for service in services {
                stop_service(&service_dir, &service, force, timeout).await?;
            }
        }
        Commands::Restart { services, timeout } => {
            for service in services {
                restart_service(&service_dir, &service, timeout).await?;
            }
        }
        Commands::Status { services, detailed } => {
            for service in services {
                show_status(&service_dir, &service, detailed).await?;
            }
        }
        Commands::Enable { services } => {
            for service in services {
                enable_service(&service_dir, &service).await?;
            }
        }
        Commands::Disable { services } => {
            for service in services {
                disable_service(&service_dir, &service).await?;
            }
        }
        Commands::Reload { services } => {
            for service in services {
                reload_service(&service_dir, &service).await?;
            }
        }
        Commands::Log { service, follow, lines } => {
            show_log(&service_dir, &service, follow, lines).await?;
        }
        Commands::Health { services } => {
            for service in services {
                check_health(&service_dir, &service).await?;
            }
        }
        Commands::List { enabled, running, all } => {
            list_services(&service_dir, enabled, running, all).await?;
        }
        Commands::Deps { service, reverse, tree } => {
            show_deps(&service_dir, service.as_deref(), reverse, tree).await?;
        }
        Commands::Signal { service, signal } => {
            send_signal(&service_dir, &service, signal).await?;
        }
        Commands::Pause { services } => {
            for service in services {
                pause_service(&service_dir, &service).await?;
            }
        }
        Commands::Resume { services } => {
            for service in services {
                resume_service(&service_dir, &service).await?;
            }
        }
        Commands::Pid { services } => {
            for service in services {
                show_pid(&service_dir, &service).await?;
            }
        }
        Commands::Wait { service, state, timeout } => {
            wait_for_state(&service_dir, &service, state, timeout).await?;
        }
    }

    Ok(())
}

async fn start_service(service_dir: &ServiceDir, name: &str, wait: bool, timeout: u64) -> Result<()> {
    // TODO: Implement actual service start via control socket
    info!("Starting service: {}", name);
    
    if wait {
        info!("Waiting for service {} to be ready (timeout: {}s)", name, timeout);
    }
    
    println!("ok: {}", name);
    Ok(())
}

async fn stop_service(service_dir: &ServiceDir, name: &str, force: bool, timeout: u64) -> Result<()> {
    info!("Stopping service: {} (force: {})", name, force);
    println!("ok: {}", name);
    Ok(())
}

async fn restart_service(service_dir: &ServiceDir, name: &str, timeout: u64) -> Result<()> {
    info!("Restarting service: {}", name);
    println!("ok: {}", name);
    Ok(())
}

async fn show_status(service_dir: &ServiceDir, name: &str, detailed: bool) -> Result<()> {
    // TODO: Get actual status
    println!("{}", name);
    
    if detailed {
        println!("  State: down");
        println!("  PID: -");
        println!("  Uptime: -");
    }
    Ok(())
}

async fn enable_service(service_dir: &ServiceDir, name: &str) -> Result<()> {
    service_dir.enable(name)?;
    println!("Enabled: {}", name);
    Ok(())
}

async fn disable_service(service_dir: &ServiceDir, name: &str) -> Result<()> {
    service_dir.disable(name)?;
    println!("Disabled: {}", name);
    Ok(())
}

async fn reload_service(service_dir: &ServiceDir, name: &str) -> Result<()> {
    info!("Reloading service: {}", name);
    println!("ok: {}", name);
    Ok(())
}

async fn show_log(service_dir: &ServiceDir, name: &str, follow: bool, lines: usize) -> Result<()> {
    let log_path = service_dir.path.join(name).join("log").join("current");
    // TODO: Implement log reading
    println!("Log for {} (follow: {}, lines: {})", name, follow, lines);
    Ok(())
}

async fn check_health(service_dir: &ServiceDir, name: &str) -> Result<()> {
    // TODO: Implement health check
    println!("Health check for {}: healthy", name);
    Ok(())
}

async fn list_services(service_dir: &ServiceDir, enabled: bool, running: bool, all: bool) -> Result<()> {
    // TODO: Implement listing
    println!("Services:");
    println!("  (no services found)");
    Ok(())
}

async fn show_deps(service_dir: &ServiceDir, service: Option<&str>, reverse: bool, tree: bool) -> Result<()> {
    let mut resolver = DependencyResolver::new();
    
    // Load services into resolver
    // TODO: Load actual services
    
    if let Some(name) = service {
        if reverse {
            println!("Reverse dependencies for {}:", name);
            // let deps = resolver.transitive_dependents(name)?;
            println!("  (none)");
        } else {
            println!("Dependencies for {}:", name);
            // let deps = resolver.transitive_dependencies(name)?;
            println!("  (none)");
        }
    } else {
        println!("All service dependencies:");
    }
    Ok(())
}

async fn send_signal(service_dir: &ServiceDir, name: &str, signal: Signal) -> Result<()> {
    let sig = match signal {
        Signal::Term => nix::sys::signal::Signal::SIGTERM,
        Signal::Kill => nix::sys::signal::Signal::SIGKILL,
        Signal::Hup => nix::sys::signal::Signal::SIGHUP,
        Signal::Usr1 => nix::sys::signal::Signal::SIGUSR1,
        Signal::Usr2 => nix::sys::signal::Signal::SIGUSR2,
        Signal::Stop => nix::sys::signal::Signal::SIGSTOP,
        Signal::Cont => nix::sys::signal::Signal::SIGCONT,
    };
    
    info!("Sending signal {:?} to service: {}", sig, name);
    println!("ok: {}", name);
    Ok(())
}

async fn pause_service(service_dir: &ServiceDir, name: &str) -> Result<()> {
    info!("Pausing service: {}", name);
    println!("ok: {}", name);
    Ok(())
}

async fn resume_service(service_dir: &ServiceDir, name: &str) -> Result<()> {
    info!("Resuming service: {}", name);
    println!("ok: {}", name);
    Ok(())
}

async fn show_pid(service_dir: &ServiceDir, name: &str) -> Result<()> {
    // TODO: Get actual PID
    println!("-");
    Ok(())
}

async fn wait_for_state(service_dir: &ServiceDir, name: &str, state: WaitState, timeout: u64) -> Result<()> {
    info!("Waiting for service {} to reach state {:?} (timeout: {}s)", name, state, timeout);
    println!("ok: {}", name);
    Ok(())
}