//! CLI argument parsing for xbps-install

use clap::{Parser, Subcommand, Args};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name = "xbps-install",
    version = "0.60.5",
    about = "XBPS package installer",
    long_about = "Install, update, and remove packages using XBPS"
)]
pub struct Cli {
    /// Root directory
    #[arg(short = 'r', long = "rootdir", global = true)]
    pub rootdir: Option<String>,
    
    /// Configuration directory
    #[arg(short = 'C', long = "confdir", global = true)]
    pub confdir: Option<String>,
    
    /// System configuration directory
    #[arg(short = 'S', long = "sysconfdir", global = true)]
    pub sysconfdir: Option<String>,
    
    /// Cache directory
    #[arg(short = 'c', long = "cachedir", global = true)]
    pub cachedir: Option<String>,
    
    /// Repository URI
    #[arg(short = 'R', long = "repository", global = true)]
    pub repository: Option<String>,
    
    /// Verbose output
    #[arg(short = 'v', long = "verbose", global = true)]
    pub verbose: bool,
    
    /// Debug output
    #[arg(short = 'd', long = "debug", global = true)]
    pub debug: bool,
    
    /// Force operation
    #[arg(short = 'f', long = "force", global = true)]
    pub force: bool,
    
    /// Dry run (no actual changes)
    #[arg(short = 'n', long = "dry-run", global = true)]
    pub dry_run: bool,
    
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Install packages
    Install(InstallArgs),
    
    /// Update packages
    Update(UpdateArgs),
    
    /// Remove packages
    Remove(RemoveArgs),
    
    /// Synchronize repositories
    Sync(SyncArgs),
}

#[derive(Args, Debug)]
pub struct InstallArgs {
    /// Dry run
    #[arg(short = 'n', long = "dry-run")]
    pub dry_run: bool,
    
    /// Force installation
    #[arg(short = 'f', long = "force")]
    pub force: bool,
    
    /// Update package if already installed
    #[arg(short = 'u', long = "update")]
    pub update: bool,
    
    /// Recursively install dependencies
    #[arg(short = 'R', long = "recursive")]
    pub recursive: bool,
    
    /// Ignore file conflicts
    #[arg(long = "ignore-conflicts")]
    pub ignore_conflicts: bool,
    
    /// Download only, don't install
    #[arg(short = 'd', long = "download-only")]
    pub download_only: bool,
    
    /// Assume yes to all prompts
    #[arg(short = 'y', long = "yes")]
    pub yes: bool,
    
    /// Packages to install
    #[arg(num_args = 1..)]
    pub packages: Vec<String>,
}

#[derive(Args, Debug)]
pub struct UpdateArgs {
    /// Dry run
    #[arg(short = 'n', long = "dry-run")]
    pub dry_run: bool,
    
    /// Force update
    #[arg(short = 'f', long = "force")]
    pub force: bool,
    
    /// Recursively update dependencies
    #[arg(short = 'R', long = "recursive")]
    pub recursive: bool,
    
    /// Ignore file conflicts
    #[arg(long = "ignore-conflicts")]
    pub ignore_conflicts: bool,
    
    /// Download only
    #[arg(short = 'd', long = "download-only")]
    pub download_only: bool,
    
    /// Assume yes to all prompts
    #[arg(short = 'y', long = "yes")]
    pub yes: bool,
    
    /// Packages to update (empty = all)
    pub packages: Vec<String>,
}

#[derive(Args, Debug)]
pub struct RemoveArgs {
    /// Dry run
    #[arg(short = 'n', long = "dry-run")]
    pub dry_run: bool,
    
    /// Force removal
    #[arg(short = 'f', long = "force")]
    pub force: bool,
    
    /// Recursively remove dependencies
    #[arg(short = 'R', long = "recursive")]
    pub recursive: bool,
    
    /// Packages to remove
    #[arg(num_args = 1..)]
    pub packages: Vec<String>,
}

#[derive(Args, Debug)]
pub struct SyncArgs {
    /// Dry run
    #[arg(short = 'n', long = "dry-run")]
    pub dry_run: bool,
    
    /// Force sync
    #[arg(short = 'f', long = "force")]
    pub force: bool,
}