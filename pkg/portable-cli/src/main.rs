//! Portable package manager CLI.

use clap::{Parser, Subcommand, Args};
use colored::*;
use portable_core::{PackageFormat, Architecture, Error, Result};
use portable_installer::{PortableInstaller, InstallerConfig, PackageSource};
use std::path::PathBuf;

mod commands;
mod output;
mod config;

use commands::*;
use config::CliConfig;

#[derive(Parser)]
#[command(name = "portable")]
#[command(about = "Portable package manager - single binary, no root required")]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    /// Configuration file
    #[arg(short, long, global = true)]
    config: Option<PathBuf>,

    /// Verbose output
    #[arg(short, long, global = true)]
    verbose: bool,

    /// Quiet output
    #[arg(short, long, global = true)]
    quiet: bool,

    /// Output format
    #[arg(long, global = true, value_enum, default_value = "auto")]
    output: OutputFormat,

    /// Installation root
    #[arg(long, global = true)]
    root: Option<PathBuf>,
}

#[derive(Subcommand)]
enum Commands {
    /// Install a package
    Install(InstallArgs),
    /// Uninstall a package
    Uninstall(UninstallArgs),
    /// Update packages
    Update(UpdateArgs),
    /// List installed packages
    List(ListArgs),
    /// Search for packages
    Search(SearchArgs),
    /// Show package info
    Info(InfoArgs),
    /// Verify package integrity
    Verify(VerifyArgs),
    /// Manage repositories
    Repo(RepoArgs),
    /// Build a package
    Build(BuildArgs),
    /// Create a delta update
    Delta(DeltaArgs),
    /// Manage sandbox profiles
    Sandbox(SandboxArgs),
    /// Manage desktop integration
    Desktop(DesktopArgs),
    /// Manage atomic updates
    Atomic(AtomicArgs),
    /// Configuration management
    Config(ConfigArgs),
}

#[derive(Args)]
struct InstallArgs {
    /// Package source (file, repository name, or URL)
    #[arg(value_name = "SOURCE")]
    source: String,

    /// Specific version to install
    #[arg(short, long)]
    version: Option<String>,

    /// Force reinstall
    #[arg(short, long)]
    force: bool,

    /// Dry run
    #[arg(long)]
    dry_run: bool,

    /// Skip signature verification
    #[arg(long)]
    no_verify: bool,

    /// Skip dependency check
    #[arg(long)]
    no_deps: bool,

    /// Disable sandbox
    #[arg(long)]
    no_sandbox: bool,

    /// Disable desktop integration
    #[arg(long)]
    no_desktop: bool,
}

#[derive(Args)]
struct UninstallArgs {
    /// Package name
    #[arg(value_name = "PACKAGE")]
    package: String,

    /// Specific version to uninstall
    #[arg(short, long)]
    version: Option<String>,

    /// Remove configuration files
    #[arg(long)]
    remove_config: bool,

    /// Remove user data
    #[arg(long)]
    remove_data: bool,
}

#[derive(Args)]
struct UpdateArgs {
    /// Package name (update all if not specified)
    #[arg(value_name = "PACKAGE")]
    package: Option<String>,

    /// Check for updates only
    #[arg(long)]
    check_only: bool,

    /// Use delta updates
    #[arg(long)]
    delta: bool,
}

#[derive(Args)]
struct ListArgs {
    /// Show all versions
    #[arg(short, long)]
    all: bool,

    /// Filter by package name
    #[arg(short, long)]
    name: Option<String>,

    /// Show package size
    #[arg(long)]
    size: bool,
}

#[derive(Args)]
struct SearchArgs {
    /// Search query
    #[arg(value_name = "QUERY")]
    query: String,

    /// Search in installed packages
    #[arg(short, long)]
    installed: bool,

    /// Show package descriptions
    #[arg(long)]
    description: bool,
}

#[derive(Args)]
struct InfoArgs {
    /// Package name
    #[arg(value_name = "PACKAGE")]
    package: String,

    /// Show dependencies
    #[arg(long)]
    deps: bool,

    /// Show files
    #[arg(long)]
    files: bool,
}

#[derive(Args)]
struct VerifyArgs {
    /// Package file
    #[arg(value_name = "FILE")]
    file: PathBuf,
}

#[derive(Subcommand)]
enum RepoArgs {
    /// Add a repository
    Add(RepoAddArgs),
    /// Remove a repository
    Remove(RepoRemoveArgs),
    /// List repositories
    List,
    /// Update repositories
    Update,
    /// Sync a mirror
    Sync(RepoSyncArgs),
}

#[derive(Args)]
struct RepoAddArgs {
    /// Repository name
    #[arg(value_name = "NAME")]
    name: String,
    /// Repository URL
    #[arg(value_name = "URL")]
    url: String,
    /// Channel (stable, testing, unstable)
    #[arg(short, long, default_value = "stable")]
    channel: String,
    /// Priority
    #[arg(short, long, default_value = "0")]
    priority: i32,
}

#[derive(Args)]
struct RepoRemoveArgs {
    /// Repository name
    #[arg(value_name = "NAME")]
    name: String,
}

#[derive(Args)]
struct RepoSyncArgs {
    /// Mirror name
    #[arg(value_name = "NAME")]
    name: String,
}

#[derive(Args)]
struct BuildArgs {
    /// Source directory
    #[arg(short, long, value_name = "DIR")]
    source: PathBuf,

    /// Output file
    #[arg(short, long, value_name = "FILE")]
    output: PathBuf,

    /// Package format
    #[arg(short, long, value_enum, default_value = "portable")]
    format: PackageFormat,

    /// Package name
    #[arg(long)]
    name: Option<String>,

    /// Package version
    #[arg(long)]
    version: Option<String>,

    /// Architecture
    #[arg(long, value_enum, default_value = "host")]
    arch: Architecture,

    /// Desktop entry file
    #[arg(long)]
    desktop: Option<PathBuf>,

    /// Icon file
    #[arg(long)]
    icon: Option<PathBuf>,
}

#[derive(Args)]
struct DeltaArgs {
    #[command(subcommand)]
    command: DeltaCommand,
}

#[derive(Subcommand)]
enum DeltaCommand {
    /// Generate delta between two packages
    Generate(DeltaGenerateArgs),
    /// Apply delta to package
    Apply(DeltaApplyArgs),
    /// List available deltas
    List(DeltaListArgs),
}

#[derive(Args)]
struct DeltaGenerateArgs {
    /// Old package
    #[arg(value_name = "OLD")]
    old: PathBuf,
    /// New package
    #[arg(value_name = "NEW")]
    new: PathBuf,
    /// Output delta file
    #[arg(short, long, value_name = "FILE")]
    output: PathBuf,
    /// Algorithm (bsdiff, courgette, zstd)
    #[arg(long, default_value = "bsdiff")]
    algorithm: String,
}

#[derive(Args)]
struct DeltaApplyArgs {
    /// Old package
    #[arg(value_name = "OLD")]
    old: PathBuf,
    /// Delta file
    #[arg(value_name = "DELTA")]
    delta: PathBuf,
    /// Output new package
    #[arg(short, long, value_name = "FILE")]
    output: PathBuf,
}

#[derive(Args)]
struct DeltaListArgs {
    /// Package name
    #[arg(value_name = "PACKAGE")]
    package: String,
    /// Architecture
    #[arg(long, value_enum)]
    arch: Option<Architecture>,
}

#[derive(Args)]
struct SandboxArgs {
    #[command(subcommand)]
    command: SandboxCommand,
}

#[derive(Subcommand)]
enum SandboxCommand {
    /// List profiles
    List,
    /// Show profile
    Show(SandboxShowArgs),
    /// Create profile
    Create(SandboxCreateArgs),
    /// Apply profile
    Apply(SandboxApplyArgs),
}

#[derive(Args)]
struct SandboxShowArgs {
    /// Profile name
    #[arg(value_name = "NAME")]
    name: String,
}

#[derive(Args)]
struct SandboxCreateArgs {
    /// Profile name
    #[arg(value_name = "NAME")]
    name: String,
    /// Base profile (minimal, standard, permissive)
    #[arg(long, default_value = "standard")]
    base: String,
    /// Network access (none, restricted, unrestricted)
    #[arg(long)]
    network: Option<String>,
    /// Filesystem access (readonly, standard, unrestricted)
    #[arg(long)]
    filesystem: Option<String>,
}

#[derive(Args)]
struct SandboxApplyArgs {
    /// Profile name
    #[arg(value_name = "NAME")]
    name: String,
    /// Command to run
    #[arg(value_name = "COMMAND")]
    command: String,
    /// Command arguments
    #[arg(value_name = "ARGS")]
    args: Vec<String>,
}

#[derive(Args)]
struct DesktopArgs {
    #[command(subcommand)]
    command: DesktopCommand,
}

#[derive(Subcommand)]
enum DesktopCommand {
    /// Install desktop integration for package
    Install(DesktopInstallArgs),
    /// Uninstall desktop integration
    Uninstall(DesktopUninstallArgs),
    /// Update databases
    Update,
}

#[derive(Args)]
struct DesktopInstallArgs {
    /// Package file
    #[arg(value_name = "FILE")]
    file: PathBuf,
    /// System-wide install
    #[arg(long)]
    system: bool,
}

#[derive(Args)]
struct DesktopUninstallArgs {
    /// Package name
    #[arg(value_name = "PACKAGE")]
    package: String,
    /// System-wide uninstall
    #[arg(long)]
    system: bool,
}

#[derive(Args)]
struct AtomicArgs {
    #[command(subcommand)]
    command: AtomicCommand,
}

#[derive(Subcommand)]
enum AtomicCommand {
    /// Prepare update
    Prepare(AtomicPrepareArgs),
    /// Switch to new partition
    Switch(AtomicSwitchArgs),
    /// Verify active partition
    Verify,
    /// Commit update
    Commit,
    /// Rollback update
    Rollback,
    /// Show status
    Status,
}

#[derive(Args)]
struct AtomicPrepareArgs {
    /// Package file
    #[arg(value_name = "FILE")]
    file: PathBuf,
    /// Partition layout directory
    #[arg(long, value_name = "DIR")]
    layout: PathBuf,
}

#[derive(Args)]
struct AtomicSwitchArgs {
    /// Partition layout directory
    #[arg(long, value_name = "DIR")]
    layout: PathBuf,
}

#[derive(Subcommand)]
enum ConfigCommand {
    /// Show config
    Show,
    /// Set config value
    Set(ConfigSetArgs),
    /// Get config value
    Get(ConfigGetArgs),
    /// Edit config
    Edit,
}

#[derive(Args)]
struct ConfigSetArgs {
    /// Key
    #[arg(value_name = "KEY")]
    key: String,
    /// Value
    #[arg(value_name = "VALUE")]
    value: String,
}

#[derive(Args)]
struct ConfigGetArgs {
    /// Key
    #[arg(value_name = "KEY")]
    key: String,
}

#[derive(Args)]
struct ConfigArgs {
    #[command(subcommand)]
    command: ConfigCommand,
}

#[derive(clap::ValueEnum, Clone, Debug)]
enum OutputFormat {
    Auto,
    Json,
    Table,
    Plain,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    // Initialize logging
    let level = if cli.verbose {
        tracing::Level::DEBUG
    } else if cli.quiet {
        tracing::Level::ERROR
    } else {
        tracing::Level::INFO
    };
    
    tracing_subscriber::fmt()
        .with_max_level(level)
        .init();

    // Load config
    let config_path = cli.config.unwrap_or_else(|| {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("portable/config.json")
    });
    
    let cli_config = CliConfig::load(&config_path).await.unwrap_or_default();

    // Create installer
    let mut installer_config = InstallerConfig::default();
    if let Some(root) = cli.root {
        installer_config = installer_config.with_root(root);
    }
    installer_config = installer_config.with_force(cli.force);
    installer_config = installer_config.with_dry_run(cli.dry_run);

    let installer = PortableInstaller::new(installer_config);

    // Execute command
    match cli.command {
        Commands::Install(args) => install_command(&installer, args).await,
        Commands::Uninstall(args) => uninstall_command(&installer, args).await,
        Commands::Update(args) => update_command(&installer, args).await,
        Commands::List(args) => list_command(&installer, args).await,
        Commands::Search(args) => search_command(&installer, args).await,
        Commands::Info(args) => info_command(&installer, args).await,
        Commands::Verify(args) => verify_command(&installer, args).await,
        Commands::Repo(args) => repo_command(&installer, args).await,
        Commands::Build(args) => build_command(&installer, args).await,
        Commands::Delta(args) => delta_command(&installer, args).await,
        Commands::Sandbox(args) => sandbox_command(&installer, args).await,
        Commands::Desktop(args) => desktop_command(&installer, args).await,
        Commands::Atomic(args) => atomic_command(&installer, args).await,
        Commands::Config(args) => config_command(&installer, args).await,
    }
}