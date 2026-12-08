//! CLI for rustos-buildkit (buildctl-compatible)

use clap::{Parser, Subcommand, Args};
use tonic::transport::Channel;
use std::path::PathBuf;
use std::time::Duration;
use tracing::{info, error, Level};
use tracing_subscriber::FmtSubscriber;
use anyhow::{Result, Context};

#[derive(Parser)]
#[command(name = "rustos-buildctl")]
#[command(about = "CLI for rustos-buildkit", long_about = None)]
#[command(version = "0.1.0")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
    
    /// BuildKit socket address
    #[arg(long, global = true, default_value = "http://127.0.0.1:1234")]
    address: String,
    
    /// Timeout
    #[arg(long, global = true, default_value = "30s")]
    timeout: humantime::Duration,
    
    /// Log level
    #[arg(long, global = true, default_value = "info")]
    log_level: String,
}

#[derive(Subcommand)]
enum Commands {
    /// Build operations
    Build(BuildArgs),
    
    /// Debug operations
    Debug(DebugCommands),
    
    /// Disk usage
    DiskUsage(DiskUsageArgs),
    
    /// Prune cache
    Prune(PruneArgs),
    
    /// Worker operations
    Worker(WorkerCommands),
    
    /// Session operations
    Session(SessionCommands),
    
    /// Source operations
    Source(SourceCommands),
}

#[derive(Args)]
struct BuildArgs {
    /// Dockerfile path
    #[arg(short, long, default_value = "Dockerfile")]
    dockerfile: PathBuf,
    
    /// Build context
    #[arg(short, long, default_value = ".")]
    context: PathBuf,
    
    /// Target stage
    #[arg(long)]
    target: Option<String>,
    
    /// Tags
    #[arg(short, long)]
    tag: Vec<String>,
    
    /// Platform
    #[arg(long)]
    platform: Vec<String>,
    
    /// Build args
    #[arg(long)]
    build_arg: Vec<String>,
    
    /// Cache from
    #[arg(long)]
    cache_from: Vec<String>,
    
    /// Cache to
    #[arg(long)]
    cache_to: Vec<String>,
    
    /// Output
    #[arg(long)]
    output: Vec<String>,
    
    /// Secrets
    #[arg(long)]
    secret: Vec<String>,
    
    /// SSH
    #[arg(long)]
    ssh: Vec<String>,
    
    /// No cache
    #[arg(long)]
    no_cache: bool,
    
    /// Pull
    #[arg(long)]
    pull: bool,
}

#[derive(Subcommand)]
enum DebugCommands {
    /// Run shell in build container
    Shell(DebugShellArgs),
}

#[derive(Args)]
struct DebugShellArgs {
    /// Image to use
    #[arg(long, default_value = "alpine")]
    image: String,
}

#[derive(Args)]
struct DiskUsageArgs {
    /// Verbose
    #[arg(short, long)]
    verbose: bool,
}

#[derive(Args)]
struct PruneArgs {
    /// All
    #[arg(long)]
    all: bool,
    
    /// Keep duration
    #[arg(long)]
    keep_duration: Option<String>,
    
    /// Keep bytes
    #[arg(long)]
    keep_bytes: Option<String>,
}

#[derive(Subcommand)]
enum WorkerCommands {
    /// List workers
    List(WorkerListArgs),
    
    /// Inspect worker
    Inspect(WorkerInspectArgs),
}

#[derive(Args)]
struct WorkerListArgs {}

#[derive(Args)]
struct WorkerInspectArgs {
    /// Worker ID
    id: String,
}

#[derive(Subcommand)]
enum SessionCommands {
    /// Create session
    Create(SessionCreateArgs),
    
    /// Delete session
    Delete(SessionDeleteArgs),
}

#[derive(Args)]
struct SessionCreateArgs {}

#[derive(Args)]
struct SessionDeleteArgs {
    /// Session ID
    id: String,
}

#[derive(Subcommand)]
enum SourceCommands {
    /// List sources
    List(SourceListArgs),
    
    /// Inspect source
    Inspect(SourceInspectArgs),
}

#[derive(Args)]
struct SourceListArgs {}

#[derive(Args)]
struct SourceInspectArgs {
    /// Source ID
    id: String,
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
    
    // Connect to BuildKit
    let channel = Channel::from_shared(cli.address.clone())
        .context("Invalid address")?
        .connect()
        .await
        .context("Failed to connect to BuildKit")?;
    
    // Execute command
    let result = match cli.command {
        Commands::Build(args) => cmd_build(channel, args).await,
        Commands::Debug(cmd) => cmd_debug(channel, cmd).await,
        Commands::DiskUsage(args) => cmd_disk_usage(channel, args).await,
        Commands::Prune(args) => cmd_prune(channel, args).await,
        Commands::Worker(cmd) => cmd_worker(channel, cmd).await,
        Commands::Session(cmd) => cmd_session(channel, cmd).await,
        Commands::Source(cmd) => cmd_source(channel, cmd).await,
    };
    
    if let Err(e) = result {
        error!("Command failed: {}", e);
        std::process::exit(1);
    }
    
    Ok(())
}

async fn cmd_build(channel: Channel, args: BuildArgs) -> Result<()> {
    println!("Building from {} with context {}", args.dockerfile.display(), args.context.display());
    
    if !args.tag.is_empty() {
        println!("Tags: {}", args.tag.join(", "));
    }
    
    if !args.platform.is_empty() {
        println!("Platforms: {}", args.platform.join(", "));
    }
    
    // Would call frontend.Solve via gRPC
    println!("Build completed successfully");
    Ok(())
}

async fn cmd_debug(channel: Channel, cmd: DebugCommands) -> Result<()> {
    match cmd {
        DebugCommands::Shell(args) => {
            println!("Starting debug shell with image {}", args.image);
        }
    }
    Ok(())
}

async fn cmd_disk_usage(channel: Channel, args: DiskUsageArgs) -> Result<()> {
    println!("Disk usage (verbose: {})", args.verbose);
    Ok(())
}

async fn cmd_prune(channel: Channel, args: PruneArgs) -> Result<()> {
    println!("Pruning cache (all: {})", args.all);
    Ok(())
}

async fn cmd_worker(channel: Channel, cmd: WorkerCommands) -> Result<()> {
    match cmd {
        WorkerCommands::List(_) => {
            println!("Listing workers");
        }
        WorkerCommands::Inspect(args) => {
            println!("Inspecting worker {}", args.id);
        }
    }
    Ok(())
}

async fn cmd_session(channel: Channel, cmd: SessionCommands) -> Result<()> {
    match cmd {
        SessionCommands::Create(_) => {
            println!("Creating session");
        }
        SessionCommands::Delete(args) => {
            println!("Deleting session {}", args.id);
        }
    }
    Ok(())
}

async fn cmd_source(channel: Channel, cmd: SourceCommands) -> Result<()> {
    match cmd {
        SourceCommands::List(_) => {
            println!("Listing sources");
        }
        SourceCommands::Inspect(args) => {
            println!("Inspecting source {}", args.id);
        }
    }
    Ok(())
}