//! runsvdir - Service directory supervisor for runit

use std::path::PathBuf;
use clap::Parser;
use runit_core::{Config, ServiceDir, Supervisor, SupervisionTree, Service, ServiceState, ServiceStatus};
use runit_deps::{DependencyResolver, StartupPlanner};
use runit_health::HealthManager;
use runit_cgroups::CgroupManager;
use runit_log::LogManager;
use runit_template::TemplateManager;
use runit_activator::SocketActivator;
use runit_timer::TimerManager;
use runit_user::UserServiceManager;
use runit_prometheus::PrometheusExporter;
use anyhow::Result;
use tracing::{info, error, warn, debug};
use tokio::signal;
use std::sync::Arc;
use tokio::sync::RwLock;
use signal_hook::consts::{SIGTERM, SIGINT, SIGHUP, SIGCHLD};
use signal_hook_tokio::Signals;

#[derive(Parser)]
#[command(name = "runsvdir", version, about = "Service directory supervisor")]
struct Cli {
    /// Service directory
    #[arg(short, long, default_value = "/etc/runit/sv")]
    service_dir: PathBuf,

    /// Log directory
    #[arg(short, long, default_value = "/var/log/runit")]
    log_dir: PathBuf,

    /// Control socket
    #[arg(short, long, default_value = "/run/runit/control")]
    control_socket: PathBuf,

    /// PID file
    #[arg(long, default_value = "/run/runit/runit.pid")]
    pid_file: PathBuf,

    /// Enable parallel startup
    #[arg(long, default_value = "true")]
    parallel: bool,

    /// Max parallel services
    #[arg(long, default_value = "0")]
    max_parallel: usize,

    /// Enable cgroups v2
    #[arg(long, default_value = "true")]
    cgroups: bool,

    /// Enable health checks
    #[arg(long, default_value = "true")]
    health: bool,

    /// Enable log rotation
    #[arg(long, default_value = "true")]
    log_rotation: bool,

    /// Enable Prometheus metrics
    #[arg(long, default_value = "false")]
    prometheus: bool,

    /// Prometheus address
    #[arg(long, default_value = "127.0.0.1:9090")]
    prometheus_addr: String,

    /// Run in foreground
    #[arg(short, long)]
    foreground: bool,

    /// User mode (per-user services)
    #[arg(long)]
    user: bool,

    /// Config file
    #[arg(short, long)]
    config: Option<PathBuf>,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    tracing_subscriber::fmt()
        .with_env_filter("info")
        .init();

    info!("Starting runsvdir");
    info!("Service directory: {:?}", cli.service_dir);
    info!("Log directory: {:?}", cli.log_dir);

    // Create runtime directories
    std::fs::create_dir_all("/run/runit")?;
    std::fs::create_dir_all("/run/runit/sockets")?;
    std::fs::create_dir_all("/run/runit/timers")?;
    std::fs::create_dir_all(&cli.log_dir)?;

    // Write PID file
    std::fs::write(&cli.pid_file, std::process::id().to_string())?;

    // Load configuration
    let config = if let Some(config_path) = cli.config {
        load_config(&config_path)?
    } else {
        Config {
            service_dir: cli.service_dir.clone(),
            log_dir: cli.log_dir.clone(),
            control_socket: cli.control_socket.clone(),
            parallel_startup: cli.parallel,
            max_parallel: if cli.max_parallel > 0 { cli.max_parallel } else { num_cpus::get() },
            cgroups_v2: cli.cgroups,
            health_checks: cli.health,
            log_rotation: cli.log_rotation,
            prometheus: runit_prometheus::ExporterConfig {
                enabled: cli.prometheus,
                address: cli.prometheus_addr.parse().unwrap(),
                ..Default::default()
            },
            ..Default::default()
        }
    };

    // Initialize components
    let service_dir = ServiceDir::new(config.service_dir.clone());
    service_dir.scan()?;

    let log_manager = LogManager::new(config.log_dir.clone(), config.log_rotation_config.clone());
    
    let cgroup_manager = if config.cgroups_v2 {
        Some(CgroupManager::new(runit_cgroups::CgroupConfig {
            root_path: config.cgroups_root.clone(),
            enabled: true,
            ..Default::default()
        })?)
    } else {
        None
    };

    let template_manager = TemplateManager::new(
        config.templates_dir.clone(),
        config.service_dir.join("enabled"),
    )?;

    let socket_activator = SocketActivator::new(runit_activator::ActivationConfig {
        socket_dir: config.socket_dir.clone(),
        ..Default::default()
    })?;

    let timer_manager = TimerManager::new(runit_timer::TimerConfig {
        timer_dir: config.timer_dir.clone(),
        ..Default::default()
    })?;

    let health_manager = HealthManager::new(
        runit_health::MonitorConfig::default(),
        runit_health::RestartConfig::default(),
    );

    let prometheus_exporter = if config.prometheus.enabled {
        Some(PrometheusExporter::new(config.prometheus.clone())?)
    } else {
        None
    };

    // Build dependency graph
    let mut resolver = DependencyResolver::new();
    for (name, service) in &service_dir.services {
        resolver.add_service(service.clone())?;
        
        // Initialize logs
        log_manager.init_service_logs(service).await?;
        
        // Register health checks
        health_manager.register(service)?;
        
        // Register sockets
        socket_activator.register_service_sockets(service).await?;
        
        // Create cgroup
        if let Some(ref cgroup_mgr) = cgroup_manager {
            cgroup_mgr.create_service_cgroup(service).await?;
        }
    }

    // Load templates
    template_manager.load_templates().await?;

    // Load timers
    timer_manager.load_timers().await?;

    // Start Prometheus exporter
    if let Some(mut exporter) = prometheus_exporter {
        exporter.start().await?;
    }

    // Plan startup
    let planner = StartupPlanner::new(config.max_parallel, config.default_start_timeout);
    for (_, service) in &service_dir.services {
        planner.add_service(service.clone())?;
    }
    
    let startup_plan = planner.plan()?;

    // Start services in parallel stages
    info!("Starting services in {} stages", startup_plan.stages.len());
    for (stage_idx, stage) in startup_plan.stages.iter().enumerate() {
        info!("Starting stage {} with {} services", stage_idx + 1, stage.services.len());
        
        let mut handles = Vec::new();
        for service_name in &stage.services {
            if let Some(service) = service_dir.services.get(service_name) {
                if service.enabled || service.static_service {
                    let handle = start_service_with_deps(
                        service.clone(),
                        &service_dir,
                        &log_manager,
                        cgroup_manager.as_ref(),
                        &socket_activator,
                        &health_manager,
                    );
                    handles.push(handle);
                }
            }
        }
        
        // Wait for all services in this stage
        for handle in handles {
            if let Err(e) = handle.await {
                error!("Service start failed: {}", e);
                if stage.critical {
                    error!("Critical service failed, stopping");
                    break;
                }
            }
        }
    }

    // Start timers
    timer_manager.start_all().await?;

    info!("All services started, entering supervision loop");

    // Setup signal handling
    let mut signals = Signals::new([SIGTERM, SIGINT, SIGHUP, SIGCHLD])?;
    
    // Supervision loop
    loop {
        tokio::select! {
            _ = signals.next() => {
                // Handle signals
            }
            _ = signal::ctrl_c() => {
                info!("Received Ctrl+C, shutting down");
                break;
            }
        }
    }

    // Shutdown
    info!("Shutting down services");
    
    // Stop timers
    timer_manager.stop_all().await?;
    
    // Stop services in reverse order
    let shutdown_planner = runit_deps::ShutdownPlanner::new(config.max_parallel, config.default_stop_timeout);
    for (_, service) in &service_dir.services {
        shutdown_planner.add_service(service.clone())?;
    }
    
    let running: Vec<String> = service_dir.services.keys().cloned().collect();
    let shutdown_plan = shutdown_planner.plan(&running)?;
    
    for stage in shutdown_plan.stages {
        let mut handles = Vec::new();
        for service_name in &stage.services {
            let handle = stop_service(service_name, &service_dir, true);
            handles.push(handle);
        }
        
        for handle in handles {
            let _ = handle.await;
        }
    }

    // Cleanup
    if let Some(cgroup_mgr) = cgroup_manager {
        for service_name in service_dir.services.keys() {
            cgroup_mgr.remove_service_cgroup(service_name).await?;
        }
    }

    // Remove PID file
    let _ = std::fs::remove_file(&cli.pid_file);

    info!("runsvdir stopped");
    Ok(())
}

async fn start_service_with_deps(
    service: Service,
    service_dir: &ServiceDir,
    log_manager: &LogManager,
    cgroup_manager: Option<&CgroupManager>,
    socket_activator: &SocketActivator,
    health_manager: &HealthManager,
) -> Result<()> {
    // This would actually spawn the service process
    // For now, just log
    info!("Starting service: {}", service.name);
    
    // Activate sockets if needed
    if service.service_type == runit_core::ServiceType::Socket {
        // Get sockets and pass FDs to service
    }
    
    // Add to cgroup
    if let Some(cgroup_mgr) = cgroup_manager {
        cgroup_mgr.add_process(&service.name, 0).await?; // PID would be actual
    }
    
    Ok(())
}

async fn stop_service(name: &str, service_dir: &ServiceDir, force: bool) -> Result<()> {
    info!("Stopping service: {}", name);
    Ok(())
}

fn load_config(path: &PathBuf) -> Result<Config> {
    let content = std::fs::read_to_string(path)?;
    Ok(toml::from_str(&content)?)
}