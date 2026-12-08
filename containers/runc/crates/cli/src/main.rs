//! CLI for rustos-runc - Pure Rust OCI runtime

use clap::{Parser, Subcommand, Args};
use rustos_runc_runtime::{Runtime, ContainerId};
use rustos_runc_spec::{load_spec, SpecError};
use oci_spec::runtime::Spec;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::{info, error, Level};
use tracing_subscriber::FmtSubscriber;
use anyhow::{Result, Context};

#[derive(Parser)]
#[command(name = "rustos-runc")]
#[command(about = "Pure Rust OCI runtime - runc alternative", long_about = None)]
#[command(version = "0.1.0")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
    
    /// Root directory for container state
    #[arg(long, global = true, default_value = "/run/rustos-runc")]
    root: PathBuf,
    
    /// Run in rootless mode
    #[arg(long, global = true)]
    rootless: bool,
    
    /// Log level
    #[arg(long, global = true, default_value = "info")]
    log_level: String,
}

#[derive(Subcommand)]
enum Commands {
    /// Create a container
    Create(CreateArgs),
    
    /// Start a created container
    Start(StartArgs),
    
    /// Run a container (create + start)
    Run(RunArgs),
    
    /// Execute a command in a running container
    Exec(ExecArgs),
    
    /// Kill a container
    Kill(KillArgs),
    
    /// Delete a container
    Delete(DeleteArgs),
    
    /// Get container state
    State(StateArgs),
    
    /// List containers
    List(ListArgs),
    
    /// Pause a container
    Pause(PauseArgs),
    
    /// Resume a paused container
    Resume(ResumeArgs),
    
    /// Checkpoint a container
    Checkpoint(CheckpointArgs),
    
    /// Restore a container from checkpoint
    Restore(RestoreArgs),
    
    /// Generate spec template
    Spec(SpecArgs),
    
    /// Validate spec
    Validate(ValidateArgs),
}

#[derive(Args)]
struct CreateArgs {
    /// Container ID
    container_id: String,
    
    /// Bundle path (directory containing config.json)
    #[arg(short, long, default_value = ".")]
    bundle: PathBuf,
    
    /// Path to config.json (alternative to bundle)
    #[arg(long)]
    config: Option<PathBuf>,
}

#[derive(Args)]
struct StartArgs {
    /// Container ID
    container_id: String,
}

#[derive(Args)]
struct RunArgs {
    /// Container ID
    container_id: String,
    
    /// Bundle path
    #[arg(short, long, default_value = ".")]
    bundle: PathBuf,
    
    /// Detach mode
    #[arg(short, long)]
    detach: bool,
}

#[derive(Args)]
struct ExecArgs {
    /// Container ID
    container_id: String,
    
    /// Command to execute
    #[arg(required = true, num_args = 1..)]
    command: Vec<String>,
    
    /// Detach mode
    #[arg(short, long)]
    detach: bool,
    
    /// User to run as
    #[arg(long)]
    user: Option<String>,
    
    /// Environment variables
    #[arg(short, long)]
    env: Vec<String>,
    
    /// Working directory
    #[arg(long)]
    cwd: Option<String>,
}

#[derive(Args)]
struct KillArgs {
    /// Container ID
    container_id: String,
    
    /// Signal to send
    #[arg(short, long, default_value = "SIGTERM")]
    signal: String,
}

#[derive(Args)]
struct DeleteArgs {
    /// Container ID
    container_id: String,
    
    /// Force delete running container
    #[arg(short, long)]
    force: bool,
}

#[derive(Args)]
struct StateArgs {
    /// Container ID
    container_id: String,
}

#[derive(Args)]
struct ListArgs {
    /// Output format (json, table)
    #[arg(short, long, default_value = "table")]
    format: String,
}

#[derive(Args)]
struct PauseArgs {
    /// Container ID
    container_id: String,
}

#[derive(Args)]
struct ResumeArgs {
    /// Container ID
    container_id: String,
}

#[derive(Args)]
struct CheckpointArgs {
    /// Container ID
    container_id: String,
    
    /// Image directory
    #[arg(short, long)]
    image_dir: PathBuf,
    
    /// Leave running after checkpoint
    #[arg(long)]
    leave_running: bool,
}

#[derive(Args)]
struct RestoreArgs {
    /// Container ID
    container_id: String,
    
    /// Image directory
    #[arg(short, long)]
    image_dir: PathBuf,
}

#[derive(Args)]
struct SpecArgs {
    /// Output file
    #[arg(short, long)]
    output: Option<PathBuf>,
}

#[derive(Args)]
struct ValidateArgs {
    /// Config file to validate
    config: PathBuf,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    
    // Initialize logging
    let log_level = cli.log_level.parse::<Level>().unwrap_or(Level::INFO);
    let subscriber = FmtSubscriber::builder()
        .with_max_level(log_level)
        .finish();
    tracing::subscriber::set_global_default(subscriber)
        .context("Failed to set global subscriber")?;
    
    // Create runtime
    let runtime = Runtime::new(cli.root.clone(), cli.rootless);
    
    // Execute command
    let result = match cli.command {
        Commands::Create(args) => cmd_create(&runtime, args).await,
        Commands::Start(args) => cmd_start(&runtime, args).await,
        Commands::Run(args) => cmd_run(&runtime, args).await,
        Commands::Exec(args) => cmd_exec(&runtime, args).await,
        Commands::Kill(args) => cmd_kill(&runtime, args).await,
        Commands::Delete(args) => cmd_delete(&runtime, args).await,
        Commands::State(args) => cmd_state(&runtime, args).await,
        Commands::List(args) => cmd_list(&runtime, args).await,
        Commands::Pause(args) => cmd_pause(&runtime, args).await,
        Commands::Resume(args) => cmd_resume(&runtime, args).await,
        Commands::Checkpoint(args) => cmd_checkpoint(&runtime, args).await,
        Commands::Restore(args) => cmd_restore(&runtime, args).await,
        Commands::Spec(args) => cmd_spec(args).await,
        Commands::Validate(args) => cmd_validate(args).await,
    };
    
    if let Err(e) = result {
        error!("Command failed: {}", e);
        std::process::exit(1);
    }
    
    Ok(())
}

async fn cmd_create(runtime: &Runtime, args: CreateArgs) -> Result<()> {
    let spec = load_spec_from_args(&args.bundle, args.config.as_deref())?;
    runtime.create(&args.container_id, &spec).await?;
    println!("Container {} created", args.container_id);
    Ok(())
}

async fn cmd_start(runtime: &Runtime, args: StartArgs) -> Result<()> {
    runtime.start(&args.container_id).await?;
    println!("Container {} started", args.container_id);
    Ok(())
}

async fn cmd_run(runtime: &Runtime, args: RunArgs) -> Result<()> {
    let spec = load_spec_from_args(&args.bundle, None)?;
    runtime.run(&args.container_id, &spec).await?;
    
    if !args.detach {
        // Wait for container to finish
        loop {
            let state = runtime.state(&args.container_id).await?;
            if state.is_stopped() {
                break;
            }
            tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
        }
    }
    
    println!("Container {} running", args.container_id);
    Ok(())
}

async fn cmd_exec(runtime: &Runtime, args: ExecArgs) -> Result<()> {
    let process = build_exec_process(&args)?;
    let exec = runtime.exec(&args.container_id, &process, args.detach).await?;
    
    if !args.detach {
        let exit_code = exec.wait().await?;
        println!("Exec exited with code: {}", exit_code);
    } else {
        println!("Exec started: {}", exec.id());
    }
    
    Ok(())
}

async fn cmd_kill(runtime: &Runtime, args: KillArgs) -> Result<()> {
    let signal = parse_signal(&args.signal)?;
    runtime.kill(&args.container_id, signal).await?;
    println!("Signal {} sent to container {}", args.signal, args.container_id);
    Ok(())
}

async fn cmd_delete(runtime: &Runtime, args: DeleteArgs) -> Result<()> {
    runtime.delete(&args.container_id, args.force).await?;
    println!("Container {} deleted", args.container_id);
    Ok(())
}

async fn cmd_state(runtime: &Runtime, args: StateArgs) -> Result<()> {
    let state = runtime.state(&args.container_id).await?;
    println!("Container: {}", args.container_id);
    println!("State: {:?}", state);
    Ok(())
}

async fn cmd_list(runtime: &Runtime, args: ListArgs) -> Result<()> {
    let containers = runtime.list().await;
    
    match args.format.as_str() {
        "json" => {
            println!("{}", serde_json::to_string_pretty(&containers)?);
        }
        "table" | _ => {
            println!("{:<30} {:<15} {:<10} {}", "ID", "STATE", "PID", "CREATED");
            println!("{}", "-".repeat(80));
            for c in containers {
                let pid = c.pid.map(|p| p.to_string()).unwrap_or_else(|| "-".to_string());
                println!("{:<30} {:<15} {:<10} {:?}", c.id, c.state, pid, c.created_at);
            }
        }
    }
    
    Ok(())
}

async fn cmd_pause(runtime: &Runtime, args: PauseArgs) -> Result<()> {
    runtime.pause(&args.container_id).await?;
    println!("Container {} paused", args.container_id);
    Ok(())
}

async fn cmd_resume(runtime: &Runtime, args: ResumeArgs) -> Result<()> {
    runtime.resume(&args.container_id).await?;
    println!("Container {} resumed", args.container_id);
    Ok(())
}

async fn cmd_checkpoint(runtime: &Runtime, args: CheckpointArgs) -> Result<()> {
    runtime.checkpoint(&args.container_id, &args.image_dir).await?;
    println!("Container {} checkpointed to {}", args.container_id, args.image_dir.display());
    Ok(())
}

async fn cmd_restore(runtime: &Runtime, args: RestoreArgs) -> Result<()> {
    runtime.restore(&args.container_id, &args.image_dir).await?;
    println!("Container {} restored from {}", args.container_id, args.image_dir.display());
    Ok(())
}

async fn cmd_spec(args: SpecArgs) -> Result<()> {
    let template = rustos_runc_runtime::spec::generate_spec_template();
    
    if let Some(output) = args.output {
        std::fs::write(output, template)?;
    } else {
        println!("{}", template);
    }
    
    Ok(())
}

async fn cmd_validate(args: ValidateArgs) -> Result<()> {
    let spec = load_spec(&args.config)?;
    rustos_runc_spec::validate_spec(&spec)?;
    println!("Spec is valid");
    Ok(())
}

fn load_spec_from_args(bundle: &Path, config: Option<&Path>) -> Result<Spec> {
    if let Some(config_path) = config {
        load_spec(config_path)
    } else {
        let config_path = bundle.join("config.json");
        load_spec(&config_path)
    }
}

fn build_exec_process(args: &ExecArgs) -> Result<oci_spec::runtime::Process> {
    let mut builder = oci_spec::runtime::ProcessBuilder::default();
    
    builder.args(args.command.clone());
    
    if let Some(user) = &args.user {
        builder.user(user.clone());
    }
    
    if !args.env.is_empty() {
        builder.env(args.env.clone());
    }
    
    if let Some(cwd) = &args.cwd {
        builder.cwd(cwd.clone());
    }
    
    builder.build()
        .map_err(|e| anyhow::anyhow!("Failed to build process spec: {}", e))
}

fn load_spec(path: &Path) -> Result<Spec> {
    let content = std::fs::read_to_string(path)?;
    let spec: Spec = serde_json::from_str(&content)?;
    Ok(spec)
}

fn parse_signal(signal: &str) -> Result<nix::sys::signal::Signal> {
    use nix::sys::signal::Signal;
    
    match signal.to_uppercase().as_str() {
        "SIGTERM" => Ok(Signal::SIGTERM),
        "SIGKILL" => Ok(Signal::SIGKILL),
        "SIGINT" => Ok(Signal::SIGINT),
        "SIGHUP" => Ok(Signal::SIGHUP),
        "SIGQUIT" => Ok(Signal::SIGQUIT),
        "SIGUSR1" => Ok(Signal::SIGUSR1),
        "SIGUSR2" => Ok(Signal::SIGUSR2),
        "SIGCONT" => Ok(Signal::SIGCONT),
        "SIGSTOP" => Ok(Signal::SIGSTOP),
        _ => Err(anyhow::anyhow!("Unknown signal: {}", signal)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_parse_signal() {
        assert!(parse_signal("SIGTERM").is_ok());
        assert!(parse_signal("SIGKILL").is_ok());
        assert!(parse_signal("INVALID").is_err());
    }
}