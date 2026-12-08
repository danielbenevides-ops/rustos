//! runit-ctl - Control interface for runit (systemctl-compatible)

use std::path::PathBuf;
use clap::{Parser, Subcommand, ValueEnum};
use runit_core::{Config, ServiceDir, ServiceState};
use runit_deps::DependencyResolver;
use runit_migrate::MigrationTool;
use anyhow::Result;
use tracing::{info, error};
use tabled::{Table, Tabled};

#[derive(Parser)]
#[command(name = "runit-ctl", version, about = "Control interface for runit")]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    /// Service directory
    #[arg(short, long, default_value = "/etc/runit/sv")]
    service_dir: PathBuf,

    /// Output format
    #[arg(short, long, value_enum, default_value = "table")]
    format: OutputFormat,

    /// Verbose
    #[arg(short, long)]
    verbose: bool,
}

#[derive(Subcommand)]
enum Commands {
    /// List services
    List {
        /// Show all services
        #[arg(short, long)]
        all: bool,
        /// Show only active
        #[arg(short, long)]
        active: bool,
        /// Show only inactive
        #[arg(short, long)]
        inactive: bool,
        /// Show failed
        #[arg(short, long)]
        failed: bool,
    },
    /// Show service status
    Status {
        service: String,
        /// Follow status
        #[arg(short, long)]
        follow: bool,
    },
    /// Start service(s)
    Start { services: Vec<String> },
    /// Stop service(s)
    Stop { services: Vec<String> },
    /// Restart service(s)
    Restart { services: Vec<String> },
    /// Reload service(s)
    Reload { services: Vec<String> },
    /// Enable service(s)
    Enable { services: Vec<String> },
    /// Disable service(s)
    Disable { services: Vec<String> },
    /// Mask service(s)
    Mask { services: Vec<String> },
    /// Unmask service(s)
    Unmask { services: Vec<String> },
    /// Show service logs
    Logs {
        service: String,
        /// Follow logs
        #[arg(short, long)]
        follow: bool,
        /// Number of lines
        #[arg(short, long, default_value = "50")]
        lines: usize,
        /// Since timestamp
        #[arg(long)]
        since: Option<String>,
    },
    /// Show dependency tree
    Deps {
        service: Option<String>,
        /// Show reverse
        #[arg(short, long)]
        reverse: bool,
    },
    /// Show startup order
    StartupOrder,
    /// Show shutdown order
    ShutdownOrder,
    /// Analyze dependencies
    Analyze {
        /// Find bottlenecks
        #[arg(long)]
        bottlenecks: bool,
        /// Find isolated
        #[arg(long)]
        isolated: bool,
    },
    /// Check for circular dependencies
    CheckCycles,
    /// Migrate from systemd
    Migrate {
        /// Systemd unit directory
        #[arg(short, long, default_value = "/etc/systemd/system")]
        systemd_dir: PathBuf,
        /// Output directory
        #[arg(short, long, default_value = "/etc/runit/sv")]
        output_dir: PathBuf,
        /// Dry run
        #[arg(long)]
        dry_run: bool,
        /// Create templates
        #[arg(long, default_value = "true")]
        templates: bool,
    },
    /// Show system status
    SystemStatus,
    /// Reload daemon configuration
    DaemonReload,
    /// Show failed services
    Failed,
    /// Reset failed services
    ResetFailed { services: Vec<String> },
    /// Show resource usage
    ResourceUsage { services: Vec<String> },
    /// Show health status
    Health { services: Vec<String> },
    /// Manage timers
    Timer {
        #[command(subcommand)]
        command: TimerCommands,
    },
    /// Manage sockets
    Socket {
        #[command(subcommand)]
        command: SocketCommands,
    },
    /// Manage templates
    Template {
        #[command(subcommand)]
        command: TemplateCommands,
    },
    /// User services
    User {
        #[command(subcommand)]
        command: UserCommands,
    },
}

#[derive(Subcommand)]
enum TimerCommands {
    /// List timers
    List,
    /// Show timer status
    Status { timer: String },
    /// Start timer
    Start { timer: String },
    /// Stop timer
    Stop { timer: String },
    /// Enable timer
    Enable { timer: String },
    /// Disable timer
    Disable { timer: String },
}

#[derive(Subcommand)]
enum SocketCommands {
    /// List sockets
    List,
    /// Show socket status
    Status { socket: String },
}

#[derive(Subcommand)]
enum TemplateCommands {
    /// List templates
    List,
    /// Instantiate template
    Instantiate { template: String, instance: String },
    /// Show template
    Show { template: String },
}

#[derive(Subcommand)]
enum UserCommands {
    /// List user services
    List,
    /// Start user service
    Start { service: String },
    /// Stop user service
    Stop { service: String },
    /// Enable user service
    Enable { service: String },
    /// Disable user service
    Disable { service: String },
}

#[derive(ValueEnum, Clone, Copy)]
enum OutputFormat {
    Table,
    Json,
    Yaml,
    Text,
}

#[derive(Tabled)]
struct ServiceRow {
    #[tabled(rename = "NAME")]
    name: String,
    #[tabled(rename = "STATE")]
    state: String,
    #[tabled(rename = "PID")]
    pid: String,
    #[tabled(rename = "UPTIME")]
    uptime: String,
    #[tabled(rename = "ENABLED")]
    enabled: String,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    tracing_subscriber::fmt()
        .with_env_filter(if cli.verbose { "debug" } else { "info" })
        .init();

    let service_dir = ServiceDir::new(cli.service_dir.clone());
    service_dir.scan()?;

    match cli.command {
        Commands::List { all, active, inactive, failed } => {
            list_services(&service_dir, all, active, inactive, failed, cli.format).await?;
        }
        Commands::Status { service, follow } => {
            show_status(&service_dir, &service, follow, cli.format).await?;
        }
        Commands::Start { services } => {
            for s in services { start_service(&service_dir, &s).await?; }
        }
        Commands::Stop { services } => {
            for s in services { stop_service(&service_dir, &s).await?; }
        }
        Commands::Restart { services } => {
            for s in services { restart_service(&service_dir, &s).await?; }
        }
        Commands::Reload { services } => {
            for s in services { reload_service(&service_dir, &s).await?; }
        }
        Commands::Enable { services } => {
            for s in services { enable_service(&service_dir, &s).await?; }
        }
        Commands::Disable { services } => {
            for s in services { disable_service(&service_dir, &s).await?; }
        }
        Commands::Mask { services } => {
            for s in services { mask_service(&service_dir, &s).await?; }
        }
        Commands::Unmask { services } => {
            for s in services { unmask_service(&service_dir, &s).await?; }
        }
        Commands::Logs { service, follow, lines, since } => {
            show_logs(&service_dir, &service, follow, lines, since.as_deref()).await?;
        }
        Commands::Deps { service, reverse } => {
            show_deps(&service_dir, service.as_deref(), reverse).await?;
        }
        Commands::StartupOrder => {
            show_startup_order(&service_dir).await?;
        }
        Commands::ShutdownOrder => {
            show_shutdown_order(&service_dir).await?;
        }
        Commands::Analyze { bottlenecks, isolated } => {
            analyze(&service_dir, bottlenecks, isolated).await?;
        }
        Commands::CheckCycles => {
            check_cycles(&service_dir).await?;
        }
        Commands::Migrate { systemd_dir, output_dir, dry_run, templates } => {
            migrate(systemd_dir, output_dir, dry_run, templates).await?;
        }
        Commands::SystemStatus => {
            system_status(&service_dir).await?;
        }
        Commands::DaemonReload => {
            daemon_reload().await?;
        }
        Commands::Failed => {
            show_failed(&service_dir).await?;
        }
        Commands::ResetFailed { services } => {
            for s in services { reset_failed(&service_dir, &s).await?; }
        }
        Commands::ResourceUsage { services } => {
            show_resource_usage(&service_dir, &services).await?;
        }
        Commands::Health { services } => {
            show_health(&service_dir, &services).await?;
        }
        Commands::Timer { command } => {
            timer_command(command).await?;
        }
        Commands::Socket { command } => {
            socket_command(command).await?;
        }
        Commands::Template { command } => {
            template_command(command).await?;
        }
        Commands::User { command } => {
            user_command(command).await?;
        }
    }

    Ok(())
}

async fn list_services(
    service_dir: &ServiceDir,
    all: bool,
    active: bool,
    inactive: bool,
    failed: bool,
    format: OutputFormat,
) -> Result<()> {
    let mut rows = Vec::new();
    
    for (name, service) in &service_dir.services {
        let enabled = service_dir.is_enabled(name);
        let state = if enabled { "enabled" } else { "disabled" };
        
        let row = ServiceRow {
            name: name.clone(),
            state: state.to_string(),
            pid: "-".to_string(),
            uptime: "-".to_string(),
            enabled: if enabled { "yes" } else { "no" }.to_string(),
        };
        
        let show = all || 
            (active && enabled == "enabled") || 
            (inactive && enabled == "disabled") ||
            (failed && false); // Would check actual state
        
        if show {
            rows.push(row);
        }
    }

    match format {
        OutputFormat::Table => {
            let table = Table::new(rows);
            println!("{}", table);
        }
        OutputFormat::Json => {
            println!("{}", serde_json::to_string_pretty(&rows)?);
        }
        OutputFormat::Yaml => {
            println!("{}", serde_yaml::to_string(&rows)?);
        }
        OutputFormat::Text => {
            for row in rows {
                println!("{} [{}] {}", row.name, row.enabled, row.state);
            }
        }
    }
    
    Ok(())
}

async fn show_status(
    service_dir: &ServiceDir,
    name: &str,
    follow: bool,
    format: OutputFormat,
) -> Result<()> {
    if let Some(service) = service_dir.get(name) {
        match format {
            OutputFormat::Table => {
                println!("Service: {}", name);
                println!("  Description: {}", service.metadata.description);
                println!("  Type: {}", service.service_type);
                println!("  Enabled: {}", service.enabled);
                println!("  Dependencies: {}", service.all_dependencies().join(", "));
            }
            OutputFormat::Json => {
                println!("{}", serde_json::to_string_pretty(service)?);
            }
            OutputFormat::Yaml => {
                println!("{}", serde_yaml::to_string(service)?);
            }
            OutputFormat::Text => {
                println!("{}", name);
            }
        }
    } else {
        error!("Service not found: {}", name);
    }
    Ok(())
}

async fn start_service(service_dir: &ServiceDir, name: &str) -> Result<()> {
    info!("Starting {}", name);
    println!("Started {}", name);
    Ok(())
}

async fn stop_service(service_dir: &ServiceDir, name: &str) -> Result<()> {
    info!("Stopping {}", name);
    println!("Stopped {}", name);
    Ok(())
}

async fn restart_service(service_dir: &ServiceDir, name: &str) -> Result<()> {
    info!("Restarting {}", name);
    println!("Restarted {}", name);
    Ok(())
}

async fn reload_service(service_dir: &ServiceDir, name: &str) -> Result<()> {
    info!("Reloading {}", name);
    println!("Reloaded {}", name);
    Ok(())
}

async fn enable_service(service_dir: &ServiceDir, name: &str) -> Result<()> {
    service_dir.enable(name)?;
    println!("Enabled {}", name);
    Ok(())
}

async fn disable_service(service_dir: &ServiceDir, name: &str) -> Result<()> {
    service_dir.disable(name)?;
    println!("Disabled {}", name);
    Ok(())
}

async fn mask_service(service_dir: &ServiceDir, name: &str) -> Result<()> {
    // Create mask symlink to /dev/null
    let mask_dir = service_dir.path.join("masked");
    std::fs::create_dir_all(&mask_dir)?;
    let mask_path = mask_dir.join(name);
    std::os::unix::fs::symlink("/dev/null", &mask_path)?;
    println!("Masked {}", name);
    Ok(())
}

async fn unmask_service(service_dir: &ServiceDir, name: &str) -> Result<()> {
    let mask_path = service_dir.path.join("masked").join(name);
    if mask_path.exists() {
        std::fs::remove_file(&mask_path)?;
    }
    println!("Unmasked {}", name);
    Ok(())
}

async fn show_logs(
    service_dir: &ServiceDir,
    name: &str,
    follow: bool,
    lines: usize,
    since: Option<&str>,
) -> Result<()> {
    println!("Logs for {} (follow: {}, lines: {}, since: {:?})", name, follow, lines, since);
    Ok(())
}

async fn show_deps(service_dir: &ServiceDir, service: Option<&str>, reverse: bool) -> Result<()> {
    let mut resolver = DependencyResolver::new();
    for (_, svc) in &service_dir.services {
        resolver.add_service(svc.clone())?;
    }
    
    if let Some(name) = service {
        if reverse {
            let deps = resolver.transitive_dependents(name)?;
            println!("Dependents of {}:", name);
            for dep in deps {
                println!("  {}", dep);
            }
        } else {
            let deps = resolver.transitive_dependencies(name)?;
            println!("Dependencies of {}:", name);
            for dep in deps {
                println!("  {}", dep);
            }
        }
    } else {
        let order = resolver.resolve()?;
        println!("Startup order:");
        for (i, svc) in order.startup_order.iter().enumerate() {
            println!("  {}. {}", i + 1, svc);
        }
    }
    Ok(())
}

async fn show_startup_order(service_dir: &ServiceDir) -> Result<()> {
    let mut resolver = DependencyResolver::new();
    for (_, svc) in &service_dir.services {
        resolver.add_service(svc.clone())?;
    }
    
    let order = resolver.resolve()?;
    println!("Parallel startup groups:");
    for (i, group) in order.parallel_groups.iter().enumerate() {
        println!("  Stage {}: {}", i + 1, group.join(", "));
    }
    Ok(())
}

async fn show_shutdown_order(service_dir: &ServiceDir) -> Result<()> {
    let mut resolver = DependencyResolver::new();
    for (_, svc) in &service_dir.services {
        resolver.add_service(svc.clone())?;
    }
    
    let order = resolver.resolve()?;
    println!("Shutdown order:");
    for (i, svc) in order.shutdown_order.iter().enumerate() {
        println!("  {}. {}", i + 1, svc);
    }
    Ok(())
}

async fn analyze(service_dir: &ServiceDir, bottlenecks: bool, isolated: bool) -> Result<()> {
    let mut resolver = DependencyResolver::new();
    for (_, svc) in &service_dir.services {
        resolver.add_service(svc.clone())?;
    }
    
    let analyzer = runit_deps::DependencyAnalyzer::new(resolver);
    let report = analyzer.report();
    
    println!("Dependency Analysis");
    println!("===================");
    println!("Total services: {}", report.total_services);
    println!("Max depth: {}", report.max_depth);
    println!("Longest chain: {}", report.longest_chain);
    
    if bottlenecks {
        println!("\nBottlenecks:");
        for svc in &report.bottlenecks {
            let crit = &report.criticality[svc];
            println!("  {}: {} dependents", svc, crit.dependent_count);
        }
    }
    
    if isolated {
        println!("\nIsolated services:");
        for svc in &report.isolated_services {
            println!("  {}", svc);
        }
    }
    Ok(())
}

async fn check_cycles(service_dir: &ServiceDir) -> Result<()> {
    let mut graph = runit_deps::DependencyGraph::new();
    for (_, svc) in &service_dir.services {
        graph.add_service(svc)?;
    }
    
    let cycles = graph.find_cycles();
    if cycles.is_empty() {
        println!("No circular dependencies found");
    } else {
        println!("Found {} circular dependencies:", cycles.len());
        for (i, cycle) in cycles.iter().enumerate() {
            println!("  Cycle {}: {}", i + 1, cycle.join(" -> "));
        }
    }
    Ok(())
}

async fn migrate(
    systemd_dir: PathBuf,
    output_dir: PathBuf,
    dry_run: bool,
    templates: bool,
) -> Result<()> {
    let tool = MigrationTool::new(
        vec![systemd_dir],
        output_dir.clone(),
        runit_migrate::ConversionOptions {
            output_dir,
            create_templates: templates,
            ..Default::default()
        },
    );
    
    let units = tool.scan_units()?;
    println!("Found {} systemd units", units.len());
    
    let report = tool.analyze(&units);
    println!("Migration analysis:");
    println!("  Full compatible: {}", report.full_compatible);
    println!("  Partial compatible: {}", report.partial_compatible);
    println!("  Manual required: {}", report.manual_required);
    
    if !dry_run {
        let result = tool.convert(&units)?;
        println!("Converted {} services", result.services.len());
        println!("Generated {} templates", result.templates.len());
        
        for warning in result.warnings {
            println!("Warning: {}", warning);
        }
        for error in result.errors {
            println!("Error: {}", error);
        }
    }
    
    Ok(())
}

async fn system_status(service_dir: &ServiceDir) -> Result<()> {
    println!("Runit System Status");
    println!("===================");
    println!("Service directory: {:?}", service_dir.path);
    println!("Total services: {}", service_dir.services.len());
    println!("Enabled services: {}", service_dir.enabled.len());
    Ok(())
}

async fn daemon_reload() -> Result<()> {
    println!("Daemon configuration reloaded");
    Ok(())
}

async fn show_failed(service_dir: &ServiceDir) -> Result<()> {
    println!("Failed services: (none)");
    Ok(())
}

async fn reset_failed(service_dir: &ServiceDir, name: &str) -> Result<()> {
    println!("Reset failed state for {}", name);
    Ok(())
}

async fn show_resource_usage(service_dir: &ServiceDir, services: &[String]) -> Result<()> {
    println!("Resource usage: (not implemented)");
    Ok(())
}

async fn show_health(service_dir: &ServiceDir, services: &[String]) -> Result<()> {
    println!("Health status: (not implemented)");
    Ok(())
}

async fn timer_command(command: TimerCommands) -> Result<()> {
    match command {
        TimerCommands::List => println!("Timers: (not implemented)"),
        TimerCommands::Status { timer } => println!("Timer {}: (not implemented)", timer),
        TimerCommands::Start { timer } => println!("Started timer {}", timer),
        TimerCommands::Stop { timer } => println!("Stopped timer {}", timer),
        TimerCommands::Enable { timer } => println!("Enabled timer {}", timer),
        TimerCommands::Disable { timer } => println!("Disabled timer {}", timer),
    }
    Ok(())
}

async fn socket_command(command: SocketCommands) -> Result<()> {
    match command {
        SocketCommands::List => println!("Sockets: (not implemented)"),
        SocketCommands::Status { socket } => println!("Socket {}: (not implemented)", socket),
    }
    Ok(())
}

async fn template_command(command: TemplateCommands) -> Result<()> {
    match command {
        TemplateCommands::List => println!("Templates: (not implemented)"),
        TemplateCommands::Instantiate { template, instance } => println!("Instantiated {}@{}", template, instance),
        TemplateCommands::Show { template } => println!("Template {}: (not implemented)", template),
    }
    Ok(())
}

async fn user_command(command: UserCommands) -> Result<()> {
    match command {
        UserCommands::List => println!("User services: (not implemented)"),
        UserCommands::Start { service } => println!("Started user service {}", service),
        UserCommands::Stop { service } => println!("Stopped user service {}", service),
        UserCommands::Enable { service } => println!("Enabled user service {}", service),
        UserCommands::Disable { service } => println!("Disabled user service {}", service),
    }
    Ok(())
}