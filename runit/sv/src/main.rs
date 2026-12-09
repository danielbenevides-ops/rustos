//! sv - Service control for runit

use std::path::PathBuf;
use clap::{Parser, Subcommand, ValueEnum};
use clap_complete::Shell;
use runit_core::{ControlCommand, Error, Result, ServiceState};
use runit_core::ipc::ControlClient;
use tracing::{error, info, Level};
use tracing_subscriber::FmtSubscriber;

#[derive(Parser)]
#[command(name = "sv", version, about = "Service control for runit", long_about = None)]
struct Cli {
    /// Control socket path
    #[arg(short, long, global = true, default_value = "/run/runit/control")]
    socket: PathBuf,

    /// Service directory
    #[arg(short, long, global = true, default_value = "/etc/runit/sv")]
    service_dir: PathBuf,

    /// Log level
    #[arg(short, long, global = true, default_value = "info")]
    log_level: Level,

    /// Output format
    #[arg(short, long, global = true, default_value = "text")]
    format: OutputFormat,

    /// Subcommand
    #[command(subcommand)]
    command: Commands,
}

#[derive(ValueEnum, Clone, Copy)]
enum OutputFormat {
    Text,
    Json,
    Yaml,
}

#[derive(Subcommand)]
enum Commands {
    /// Start a service
    Start {
        /// Service name(s)
        services: Vec<String>,
    },
    /// Stop a service
    Stop {
        /// Service name(s)
        services: Vec<String>,
        /// Force stop (send SIGKILL)
        #[arg(short, long)]
        force: bool,
    },
    /// Restart a service
    Restart {
        /// Service name(s)
        services: Vec<String>,
    },
    /// Send signal to service
    Signal {
        /// Signal to send
        signal: SignalType,
        /// Service name(s)
        services: Vec<String>,
    },
    /// Get service status
    Status {
        /// Service name(s) (empty for all)
        services: Vec<String>,
        /// Show detailed status
        #[arg(short, long)]
        verbose: bool,
    },
    /// Enable a service
    Enable {
        /// Service name(s)
        services: Vec<String>,
    },
    /// Disable a service
    Disable {
        /// Service name(s)
        services: Vec<String>,
    },
    /// Reload service configuration
    Reload {
        /// Service name(s)
        services: Vec<String>,
    },
    /// Check service health
    Health {
        /// Service name(s)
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
    },
    /// Show service dependencies
    Deps {
        /// Service name
        service: String,
        /// Show reverse dependencies
        #[arg(short, long)]
        reverse: bool,
    },
    /// Show service tree
    Tree {
        /// Root service
        service: Option<String>,
    },
    /// Follow service logs
    Logs {
        /// Service name
        service: String,
        /// Number of lines to show
        #[arg(short, long, default_value = "100")]
        lines: usize,
        /// Follow output
        #[arg(short, long)]
        follow: bool,
    },
    /// Generate shell completions
    Completions {
        /// Shell type
        shell: Shell,
    },
}

#[derive(ValueEnum, Clone, Copy)]
enum SignalType {
    Term,
    Kill,
    Hup,
    Usr1,
    Usr2,
    Pause,
    Resume,
}

impl SignalType {
    fn to_control_command(self) -> ControlCommand {
        match self {
            SignalType::Term => ControlCommand::Term,
            SignalType::Kill => ControlCommand::Kill,
            SignalType::Hup => ControlCommand::Hup,
            SignalType::Usr1 => ControlCommand::Usr1,
            SignalType::Usr2 => ControlCommand::Usr2,
            SignalType::Pause => ControlCommand::Pause,
            SignalType::Resume => ControlCommand::Resume,
        }
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    // Initialize tracing
    let subscriber = FmtSubscriber::builder()
        .with_max_level(cli.log_level)
        .finish();
    tracing::subscriber::set_global_default(subscriber)
        .expect("Failed to set tracing subscriber");

    // Handle completions
    if let Commands::Completions { shell } = cli.command {
        let mut cmd = Cli::command();
        clap_complete::generate(shell, &mut cmd, "sv", &mut std::io::stdout());
        return Ok(());
    }

    // Create control client
    let mut client = ControlClient::new(&cli.socket);

    // Execute command
    match cli.command {
        Commands::Start { services } => {
            for service in services {
                match client.start(&service).await {
                    Ok(resp) => print_response(&resp, cli.format),
                    Err(e) => error!("Failed to start {}: {}", service, e),
                }
            }
        }
        Commands::Stop { services, force } => {
            for service in services {
                match client.stop(&service, force).await {
                    Ok(resp) => print_response(&resp, cli.format),
                    Err(e) => error!("Failed to stop {}: {}", service, e),
                }
            }
        }
        Commands::Restart { services } => {
            for service in services {
                match client.restart(&service).await {
                    Ok(resp) => print_response(&resp, cli.format),
                    Err(e) => error!("Failed to restart {}: {}", service, e),
                }
            }
        }
        Commands::Signal { signal, services } => {
            let cmd = signal.to_control_command();
            for service in services {
                match client.signal(&service, cmd).await {
                    Ok(resp) => print_response(&resp, cli.format),
                    Err(e) => error!("Failed to send signal to {}: {}", service, e),
                }
            }
        }
        Commands::Status { services, verbose } => {
            if services.is_empty() {
                // List all
                match client.list().await {
                    Ok(list) => print_service_list(&list, cli.format),
                    Err(e) => error!("Failed to list services: {}", e),
                }
            } else {
                for service in services {
                    match client.status(&service).await {
                        Ok(status) => print_status(&status, verbose, cli.format),
                        Err(e) => error!("Failed to get status for {}: {}", service, e),
                    }
                }
            }
        }
        Commands::Enable { services } => {
            for service in services {
                match client.enable(&service).await {
                    Ok(resp) => print_response(&resp, cli.format),
                    Err(e) => error!("Failed to enable {}: {}", service, e),
                }
            }
        }
        Commands::Disable { services } => {
            for service in services {
                match client.disable(&service).await {
                    Ok(resp) => print_response(&resp, cli.format),
                    Err(e) => error!("Failed to disable {}: {}", service, e),
                }
            }
        }
        Commands::Reload { services } => {
            for service in services {
                match client.reload(&service).await {
                    Ok(resp) => print_response(&resp, cli.format),
                    Err(e) => error!("Failed to reload {}: {}", service, e),
                }
            }
        }
        Commands::Health { services } => {
            for service in services {
                // Would call health check endpoint
                info!("Health check for {}", service);
            }
        }
        Commands::List { enabled, running } => {
            match client.list().await {
                Ok(list) => {
                    let filtered: Vec<_> = list.into_iter()
                        .filter(|s| {
                            // Would filter based on flags
                            true
                        })
                        .collect();
                    print_service_list(&filtered, cli.format);
                }
                Err(e) => error!("Failed to list services: {}", e),
            }
        }
        Commands::Deps { service, reverse } => {
            // Would query dependency graph
            info!("Dependencies for {} (reverse: {})", service, reverse);
        }
        Commands::Tree { service } => {
            // Would show service tree
            info!("Service tree for {:?}", service);
        }
        Commands::Logs { service, lines, follow } => {
            // Would tail logs
            info!("Logs for {} (lines: {}, follow: {})", service, lines, follow);
        }
        Commands::Completions { .. } => unreachable!(),
    }

    Ok(())
}

fn print_response(resp: &runit_core::ipc::ControlResponse, format: OutputFormat) {
    match format {
        OutputFormat::Json => {
            println!("{}", serde_json::to_string_pretty(resp).unwrap());
        }
        OutputFormat::Yaml => {
            println!("{}", serde_yaml::to_string(resp).unwrap());
        }
        OutputFormat::Text => {
            if resp.success {
                println!("OK");
                if let Some(data) = &resp.data {
                    println!("{}", serde_json::to_string_pretty(data).unwrap());
                }
            } else {
                eprintln!("ERROR: {}", resp.error.as_deref().unwrap_or("Unknown error"));
            }
        }
    }
}

fn print_status(status: &runit_core::ServiceStatus, verbose: bool, format: OutputFormat) {
    match format {
        OutputFormat::Json => {
            println!("{}", serde_json::to_string_pretty(status).unwrap());
        }
        OutputFormat::Yaml => {
            println!("{}", serde_yaml::to_string(status).unwrap());
        }
        OutputFormat::Text => {
            println!("Service: {}", status.name);
            println!("State: {}", status.state);
            if let Some(pid) = status.pid {
                println!("PID: {}", pid);
            }
            if let Some(code) = status.exit_code {
                println!("Exit code: {}", code);
            }
            if let Some(started) = status.started_at {
                println!("Started: {}", started.format("%Y-%m-%d %H:%M:%S UTC"));
            }
            if let Some(uptime) = status.uptime {
                println!("Uptime: {}s", uptime);
            }
            println!("Restarts: {}", status.restart_count);
            println!("Enabled: {}", status.enabled);
            println!("Supervised: {}", status.supervised);
            if verbose {
                println!("Dependencies: {:?}", status.dependencies);
            }
        }
    }
}

fn print_service_list(list: &[String], format: OutputFormat) {
    match format {
        OutputFormat::Json => {
            println!("{}", serde_json::to_string_pretty(list).unwrap());
        }
        OutputFormat::Yaml => {
            println!("{}", serde_yaml::to_string(list).unwrap());
        }
        OutputFormat::Text => {
            for service in list {
                println!("{}", service);
            }
        }
    }
}