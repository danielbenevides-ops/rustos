//! runsvdir - Service directory supervisor for runit

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use clap::Parser;
use runit_core::{Config, Service, ServiceState, Error, Result};
use runit_core::supervise::{Supervisor, SupervisionTree};
use runit_core::config::ConfigManager;
use runit_core::ipc::ControlSocket;
use runit_deps::{DependencyResolver, StartupPlanner};
use runit_health::{HealthManager, MonitorConfig, RestartConfig};
use runit_cgroups::{CgroupManager, CgroupConfig};
use runit_log::{LogManager, RotationConfig};
use runit_prometheus::{PrometheusManager, ExporterConfig};
use signal_hook::consts::{SIGTERM, SIGINT, SIGHUP, SIGCHLD};
use signal_hook_tokio::Signals;
use tokio::sync::{mpsc, RwLock};
use tracing::{error, info, warn, Level};
use tracing_subscriber::FmtSubscriber;

#[derive(Parser)]
#[command(name = "runsvdir", version, about = "Service directory supervisor for runit")]
struct Cli {
    /// Service directory
    #[arg(short, long, default_value = "/etc/runit/sv")]
    service_dir: PathBuf,

    /// Log directory
    #[arg(long, default_value = "/var/log/runit")]
    log_dir: PathBuf,

    /// Control socket
    #[arg(long, default_value = "/run/runit/control")]
    control_socket: PathBuf,

    /// PID file
    #[arg(long, default_value = "/run/runit/runit.pid")]
    pid_file: PathBuf,

    /// Config file
    #[arg(short, long)]
    config: Option<PathBuf>,

    /// Parallel startup
    #[arg(long, default_value = "true")]
    parallel: bool,

    /// Max parallel jobs
    #[arg(long)]
    max_parallel: Option<usize>,

    /// Enable cgroups v2
    #[arg(long, default_value = "true")]
    cgroups: bool,

    /// Enable health checks
    #[arg(long, default_value = "true")]
    health_checks: bool,

    /// Enable log rotation
    #[arg(long, default_value = "true")]
    log_rotation: bool,

    /// Enable Prometheus metrics
    #[arg(long)]
    prometheus: bool,

    /// Prometheus address
    #[arg(long, default_value = "127.0.0.1:9090")]
    prometheus_addr: String,

    /// Log level
    #[arg(short, long, default_value = "info")]
    log_level: Level,

    /// Run in foreground
    #[arg(short, long)]
    foreground: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    let subscriber = FmtSubscriber::builder()
        .with_max_level(cli.log_level)
        .finish();
    tracing::subscriber::set_global_default(subscriber)?;

    // Load configuration
    let config = if let Some(config_path) = cli.config {
        ConfigManager::new(config_path).await?.get().await
    } else {
        Config {
            service_dir: cli.service_dir.clone(),
            log_dir: cli.log_dir.clone(),
            control_socket: cli.control_socket.clone(),
            pid_file: cli.pid_file.clone(),
            parallel_startup: cli.parallel,
            max_parallel: cli.max_parallel.unwrap_or_else(num_cpus::get),
            cgroups_v2: cli.cgroups,
            health_checks: cli.health_checks,
            log_rotation: cli.log_rotation,
            ..Default::default()
        }
    };

    // Write PID file
    if !cli.foreground {
        runit_core::util::write_pid_file(&cli.pid_file)?;
    }

    info!("Starting runsvdir with service directory: {:?}", cli.service_dir);

    // Create supervision tree
    let tree = SupervisionTree::new(cli.service_dir.clone());

    // Load services
    tree.root().load_services().await?;

    // Create health manager
    let health_manager = Arc::new(HealthManager::new(
        MonitorConfig::default(),
        RestartConfig::default(),
    ));

    // Register services for health monitoring
    let services = tree.root().list_services().await;
    for name in &services {
        if let Some(svc) = tree.root().get_service(name).await {
            health_manager.register(&svc.service.read().await).await?;
        }
    }

    // Start health monitoring
    if config.health_checks {
        health_manager.start_monitoring().await?;
    }

    // Create cgroup manager
    let cgroup_manager = if config.cgroups_v2 {
        Some(Arc::new(CgroupManager::new(CgroupConfig::default())?))
    } else {
        None
    };

    // Create log manager
    let log_manager = if config.log_rotation {
        Some(Arc::new(LogManager::new(
            config.log_dir.clone(),
            RotationConfig::default(),
        )))
    } else {
        None
    };

    // Create Prometheus manager
    let prometheus_manager = if cli.prometheus {
        Some(Arc::new(PrometheusManager::new(ExporterConfig {
            address: cli.prometheus_addr.parse().unwrap(),
            ..Default::default()
        })?))
    } else {
        None
    };

    // Start Prometheus
    if let Some(prom) = &prometheus_manager {
        prom.start().await?;
    }

    // Create startup planner
    let planner = StartupPlanner::new(
        config.max_parallel,
        Duration::from_secs(30),
    );

    // Add services to planner
    for name in &services {
        if let Some(svc) = tree.root().get_service(name).await {
            planner.add_service(svc.service.read().await.clone())?;
        }
    }

    // Generate startup plan
    let plan = planner.plan()?;
    info!("Startup plan: {} stages", plan.stages.len());

    // Execute startup plan
    let started = planner.execute(&plan, |name| async move {
        tree.root().start_service(name).await
    }).await?;

    info!("Started {} services", started.len());

    // Start control socket
    let mut control_socket = ControlSocket::new(&config.control_socket);
    control_socket.start().await?;

    let (cmd_tx, mut cmd_rx) = mpsc::channel(100);
    let control_socket_handle = tokio::spawn(async move {
        control_socket.run(cmd_rx).await
    });

    // Set up signal handling
    let signals = Signals::new([SIGTERM, SIGINT, SIGHUP, SIGCHLD])?;
    let mut signals = signals.fuse();

    let (shutdown_tx, mut shutdown_rx) = mpsc::channel(1);

    // Handle signals
    tokio::spawn(async move {
        while let Some(signal) = signals.next().await {
            match signal {
                SIGTERM | SIGINT => {
                    info!("Received shutdown signal");
                    let _ = shutdown_tx.send(()).await;
                }
                SIGHUP => {
                    info!("Received SIGHUP, reloading configuration");
                    // Would reload config
                }
                SIGCHLD => {
                    // Child process exited - handled by tokio
                }
                _ => {}
            }
        }
    });

    // Wait for shutdown
    shutdown_rx.recv().await;

    info!("Shutting down runsvdir...");

    // Stop all services
    tree.stop_all(true).await?;

    // Stop health monitoring
    health_manager.stop_monitoring().await?;

    // Stop Prometheus
    if let Some(prom) = prometheus_manager {
        prom.stop().await?;
    }

    // Stop control socket
    control_socket.shutdown();
    control_socket_handle.abort();

    // Remove PID file
    if !cli.foreground {
        runit_core::util::remove_pid_file(&cli.pid_file)?;
    }

    info!("runsvdir stopped");
    Ok(())
}