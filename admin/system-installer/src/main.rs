use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use tracing::{info, warn};

mod partition;
mod bootloader;
mod user_setup;
mod config;
mod tui;

use partition::PartitionManager;
use bootloader::BootloaderManager;
use user_setup::UserSetupManager;
use config::InstallConfig;

#[derive(Parser)]
#[command(name = "installer", version, about = "System installer")]
struct Cli {
    #[command(subcommand)]
    command: Command,

    /// Verbose output
    #[arg(short, long)]
    verbose: bool,

    /// Use TUI mode
    #[arg(long)]
    tui: bool,

    /// Config file
    #[arg(short, long)]
    config: Option<PathBuf>,
}

#[derive(Subcommand)]
enum Command {
    /// Disk partitioning
    Disk {
        #[command(subcommand)]
        command: DiskCommand,
    },
    /// Bootloader installation
    Bootloader {
        #[command(subcommand)]
        command: BootloaderCommand,
    },
    /// User setup
    User {
        #[command(subcommand)]
        command: UserCommand,
    },
    /// Installation
    Install {
        /// Target disk
        #[arg(short, long)]
        disk: String,
        /// Configuration file
        #[arg(short, long)]
        config: Option<PathBuf>,
        /// Dry run
        #[arg(long)]
        dry_run: bool,
    },
    /// Run interactive TUI
    Interactive,
}

#[derive(Subcommand)]
enum DiskCommand {
    /// List disks
    List,
    /// Show disk info
    Info { disk: String },
    /// Create partition layout
    Layout { disk: String, layout: String },
    /// Wipe disk
    Wipe { disk: String },
}

#[derive(Subcommand)]
enum BootloaderCommand {
    /// Install bootloader
    Install { disk: String, efi: bool },
    /// Update bootloader
    Update { disk: String },
    /// Show bootloader info
    Info { disk: String },
}

#[derive(Subcommand)]
enum UserCommand {
    /// Create user
    Create { username: String, password: Option<String>, sudo: bool },
    /// Set root password
    RootPass { password: Option<String> },
    /// Configure sudo
    Sudo { username: String, nopasswd: bool },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    if cli.verbose {
        tracing_subscriber::fmt::init();
    }

    let partition_mgr = PartitionManager::new();
    let bootloader_mgr = BootloaderManager::new();
    let user_mgr = UserSetupManager::new();
    let config = cli.config.map(|p| InstallConfig::load(&p)).transpose()?.unwrap_or_default();

    match cli.command {
        Command::Disk { command } => {
            match command {
                DiskCommand::List => {
                    let disks = partition_mgr.list_disks()?;
                    for disk in disks {
                        println!("{}", disk);
                    }
                }
                DiskCommand::Info { disk } => {
                    let info = partition_mgr.get_disk_info(&disk)?;
                    println!("{}", info);
                }
                DiskCommand::Layout { disk, layout } => {
                    partition_mgr.create_layout(&disk, &layout, config.dry_run)?;
                }
                DiskCommand::Wipe { disk } => {
                    partition_mgr.wipe_disk(&disk, config.dry_run)?;
                }
            }
        }
        Command::Bootloader { command } => {
            match command {
                BootloaderCommand::Install { disk, efi } => {
                    bootloader_mgr.install(&disk, efi, config.dry_run)?;
                }
                BootloaderCommand::Update { disk } => {
                    bootloader_mgr.update(&disk, config.dry_run)?;
                }
                BootloaderCommand::Info { disk } => {
                    let info = bootloader_mgr.get_info(&disk)?;
                    println!("{}", info);
                }
            }
        }
        Command::User { command } => {
            match command {
                UserCommand::Create { username, password, sudo } => {
                    user_mgr.create_user(&username, password.as_deref(), sudo)?;
                }
                UserCommand::RootPass { password } => {
                    user_mgr.set_root_password(password.as_deref())?;
                }
                UserCommand::Sudo { username, nopasswd } => {
                    user_mgr.configure_sudo(&username, nopasswd)?;
                }
            }
        }
        Command::Install { disk, config: config_file, dry_run } => {
            let install_config = config_file
                .map(|p| InstallConfig::load(&p))
                .transpose()?
                .unwrap_or_else(|| InstallConfig { dry_run, ..Default::default() });
            
            run_installation(&disk, &install_config, partition_mgr, bootloader_mgr, user_mgr).await?;
        }
        Command::Interactive => {
            tui::run_tui(partition_mgr, bootloader_mgr, user_mgr, config).await?;
        }
    }

    Ok(())
}

async fn run_installation(
    disk: &str,
    config: &InstallConfig,
    partition_mgr: PartitionManager,
    bootloader_mgr: BootloaderManager,
    user_mgr: UserSetupManager,
) -> Result<()> {
    info!("Starting installation to {}", disk);
    
    if config.dry_run {
        info!("DRY RUN MODE - No changes will be made");
    }

    // Partition disk
    info!("Partitioning disk...");
    partition_mgr.create_layout(disk, &config.partition_layout, config.dry_run)?;

    // Format partitions
    info!("Formatting partitions...");
    partition_mgr.format_partitions(disk, &config.partition_layout, config.dry_run)?;

    // Mount partitions
    info!("Mounting partitions...");
    partition_mgr.mount_partitions(disk, &config.partition_layout, config.dry_run)?;

    // Install base system
    info!("Installing base system...");
    // This would call xbps-install or similar

    // Configure system
    info!("Configuring system...");
    // fstab, hostname, network, etc.

    // Install bootloader
    info!("Installing bootloader...");
    bootloader_mgr.install(disk, config.efi, config.dry_run)?;

    // Setup users
    info!("Setting up users...");
    if let Some(root_pass) = &config.root_password {
        user_mgr.set_root_password(Some(root_pass))?;
    }
    for user in &config.users {
        user_mgr.create_user(&user.username, user.password.as_deref(), user.sudo)?;
    }

    info!("Installation complete!");
    Ok(())
}