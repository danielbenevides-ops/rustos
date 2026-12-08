mod config;
mod dhcpv4;
mod dhcpv6;
mod hook;
mod interface;
mod ipv4ll;
mod ndp;
mod packet;
mod privsep;
mod state;

use clap::Parser;
use config::Config;
use dhcpv4::Dhcpv4Client;
use dhcpv6::Dhcpv6Client;
use interface::InterfaceManager;
use privsep::Privsep;
use state::{DaemonState, StateEvent};
use std::sync::Arc;
use tokio::signal;
#[cfg(unix)]
use tokio::signal::unix;
use tracing::{error, info, warn};

#[derive(Parser, Debug)]
#[command(name = "dhcpcd", version, about = "DHCP client daemon")]
struct Args {
    /// Configuration file
    #[arg(short, long, default_value = "/etc/dhcpcd.conf")]
    config: String,

    /// Run in foreground (no daemonize)
    #[arg(short = 'f', long)]
    foreground: bool,

    /// Test configuration and exit
    #[arg(short = 'T', long)]
    test_config: bool,

    /// Release leases and exit
    #[arg(short = 'k', long)]
    release: bool,

    /// Interfaces to configure (default: all)
    #[arg(short = 'i', long, value_delimiter = ',')]
    interfaces: Option<Vec<String>>,

    /// Log level
    #[arg(short = 'L', long, default_value = "info")]
    log_level: String,

    /// PID file
    #[arg(short = 'p', long, default_value = "/run/dhcpcd.pid")]
    pidfile: String,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();

    // Initialize logging
    init_logging(&args.log_level)?;

    // Load configuration
    let config = Config::load(&args.config)?;

    if args.test_config {
        println!("Configuration OK");
        return Ok(());
    }

    info!("Starting dhcpcd {}", env!("CARGO_PKG_VERSION"));

    // Initialize privilege separation
    let privsep = Privsep::new()?;

    // Create interface manager
    let iface_mgr = Arc::new(InterfaceManager::new(config.clone()).await?);

    // Create daemon state
    let state = Arc::new(DaemonState::new(config.clone(), iface_mgr.clone()));

    // Set up signal handlers - cross platform
    #[cfg(unix)]
    #[cfg(unix)]
    let (mut sigterm, mut sigint, mut sighup) = (
        signal::unix::signal(signal::unix::SignalKind::terminate()).ok(),
        signal::unix::signal(signal::unix::SignalKind::interrupt()).ok(),
        signal::unix::signal(signal::unix::SignalKind::hangup()).ok(),
    );
    
    #[cfg(not(unix))]
    let (mut sigterm, mut sigint, mut sighup): (Option<()>, Option<()>, Option<()>) = (None, None, None);
    
    // Fallback for Windows
    #[cfg(windows)]
    let ctrl_c_future = || signal::ctrl_c();
    #[cfg(not(windows))]
    let ctrl_c_future = || std::future::pending::<()>();

    // Start DHCP clients for each interface
    for iface in iface_mgr.get_managed_interfaces().await {
        let state_clone = state.clone();
        let iface_name = iface.name.clone();
        
        tokio::spawn(async move {
            if let Err(e) = run_dhcp_client(state_clone, iface_name).await {
                error!("DHCP client error: {}", e);
            }
        });
    }

    // Main event loop
    loop {
        tokio::select! {
            _ = async {
                #[cfg(unix)]
                if let Some(ref mut s) = sigterm { s.recv().await; }
                #[cfg(not(unix))]
                std::future::pending::<()>().await;
            } => {
                info!("Received SIGTERM, shutting down");
                break;
            }
            _ = async {
                #[cfg(unix)]
                if let Some(ref mut s) = sigint { s.recv().await; }
                #[cfg(not(unix))]
                std::future::pending::<()>().await;
            } => {
                info!("Received SIGINT, shutting down");
                break;
            }
            _ = async {
                #[cfg(unix)]
                if let Some(ref mut s) = sighup { s.recv().await; }
                #[cfg(not(unix))]
                std::future::pending::<()>().await;
            } => {
                info!("Received SIGHUP, reloading config");
                if let Ok(new_config) = Config::load(&args.config) {
                    state.reload_config(new_config).await;
                }
            }
            _ = ctrl_c_future() => {
                info!("Received Ctrl+C, shutting down");
                break;
            }
            event = state.next_event() => {
                if let Some(event) = event {
                    if let Err(e) = state.handle_event(event).await {
                        error!("Error handling event: {}", e);
                    }
                }
            }
        }
    }

    // Cleanup: release leases
    state.release_all_leases().await?;

    info!("dhcpcd stopped");
    Ok(())
}

async fn run_dhcp_client(state: Arc<DaemonState>, iface_name: String) -> Result<(), Box<dyn std::error::Error>> {
    let config = state.config().await;
    
    if config.ipv4_enabled() {
        let mut client = Dhcpv4Client::new(state.clone(), iface_name.clone()).await?;
        client.run().await?;
    }

    if config.ipv6_enabled() {
        let mut client = Dhcpv6Client::new(state.clone(), iface_name.clone()).await?;
        client.run().await?;
    }

    Ok(())
}

fn init_logging(level: &str) -> Result<(), Box<dyn std::error::Error>> {
    use tracing_subscriber::{EnvFilter, FmtSubscriber};
    
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new(level));
    
    let subscriber = FmtSubscriber::builder()
        .with_env_filter(filter)
        .with_target(false)
        .with_thread_ids(false)
        .with_thread_names(false)
        .finish();
    
    tracing::subscriber::set_global_default(subscriber)?;
    Ok(())
}