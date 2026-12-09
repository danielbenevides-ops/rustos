use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use tracing::{info, warn};

mod btrfs_snap;
mod zfs_snap;
mod btrbk;
mod tui;

use btrfs_snap::BtrfsSnapshotManager;
use zfs_snap::ZfsSnapshotManager;
use btrbk::BtrbkManager;

#[derive(Parser)]
#[command(name = "snapmgr", version, about = "System snapshot/rollback manager")]
struct Cli {
    #[command(subcommand)]
    command: Command,

    /// Verbose output
    #[arg(short, long)]
    verbose: bool,

    /// Use TUI mode
    #[arg(long)]
    tui: bool,
}

#[derive(Subcommand)]
enum Command {
    /// Btrfs snapshot management
    Btrfs {
        #[command(subcommand)]
        command: BtrfsCommand,
    },
    /// ZFS snapshot management
    Zfs {
        #[command(subcommand)]
        command: ZfsCommand,
    },
    /// Btrbk management
    Btrbk {
        #[command(subcommand)]
        command: BtrbkCommand,
    },
    /// List all snapshots
    List {
        /// Filesystem type
        #[arg(short, long)]
        fs_type: Option<String>,
    },
    /// Run interactive TUI
    Interactive,
}

#[derive(Subcommand)]
enum BtrfsCommand {
    /// Create snapshot
    Create {
        path: String,
        name: String,
        /// Read-only snapshot
        #[arg(long)]
        readonly: bool,
    },
    /// Delete snapshot
    Delete { path: String },
    /// List snapshots
    List { path: String },
    /// Rollback to snapshot
    Rollback { path: String },
    /// Show snapshot info
    Info { path: String },
    /// Send snapshot
    Send { path: String, output: String },
    /// Receive snapshot
    Receive { path: String, input: String },
}

#[derive(Subcommand)]
enum ZfsCommand {
    /// Create snapshot
    Create {
        dataset: String,
        name: String,
        /// Recursive
        #[arg(long)]
        recursive: bool,
    },
    /// Delete snapshot
    Delete { snapshot: String },
    /// List snapshots
    List { dataset: Option<String> },
    /// Rollback to snapshot
    Rollback { snapshot: String },
    /// Clone snapshot
    Clone { snapshot: String, new_dataset: String },
    /// Send snapshot
    Send { snapshot: String, output: String },
    /// Receive snapshot
    Receive { dataset: String, input: String },
    /// Hold snapshot
    Hold { snapshot: String, tag: String },
    /// Release hold
    Release { snapshot: String, tag: String },
}

#[derive(Subcommand)]
enum BtrbkCommand {
    /// Run backup
    Run {
        /// Config file
        #[arg(short, long)]
        config: Option<PathBuf>,
    },
    /// List backups
    List {
        /// Config file
        #[arg(short, long)]
        config: Option<PathBuf>,
    },
    /// Show config
    Config {
        /// Config file
        #[arg(short, long)]
        config: Option<PathBuf>,
    },
    /// Check config
    Check {
        /// Config file
        #[arg(short, long)]
        config: Option<PathBuf>,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    if cli.verbose {
        tracing_subscriber::fmt::init();
    }

    let btrfs_mgr = BtrfsSnapshotManager::new();
    let zfs_mgr = ZfsSnapshotManager::new();
    let btrbk_mgr = BtrbkManager::new();

    match cli.command {
        Command::Btrfs { command } => {
            match command {
                BtrfsCommand::Create { path, name, readonly } => {
                    btrfs_mgr.create_snapshot(&path, &name, readonly)?;
                    info!("Btrfs snapshot created: {}/{}", path, name);
                }
                BtrfsCommand::Delete { path } => {
                    btrfs_mgr.delete_snapshot(&path)?;
                    info!("Btrfs snapshot deleted: {}", path);
                }
                BtrfsCommand::List { path } => {
                    let snaps = btrfs_mgr.list_snapshots(&path)?;
                    for snap in snaps {
                        println!("{}", snap);
                    }
                }
                BtrfsCommand::Rollback { path } => {
                    btrfs_mgr.rollback_snapshot(&path)?;
                    info!("Btrfs snapshot rolled back: {}", path);
                }
                BtrfsCommand::Info { path } => {
                    let info = btrfs_mgr.get_snapshot_info(&path)?;
                    println!("{}", info);
                }
                BtrfsCommand::Send { path, output } => {
                    btrfs_mgr.send_snapshot(&path, &output)?;
                }
                BtrfsCommand::Receive { path, input } => {
                    btrfs_mgr.receive_snapshot(&path, &input)?;
                }
            }
        }
        Command::Zfs { command } => {
            match command {
                ZfsCommand::Create { dataset, name, recursive } => {
                    zfs_mgr.create_snapshot(&dataset, &name, recursive)?;
                    info!("ZFS snapshot created: {}@{}", dataset, name);
                }
                ZfsCommand::Delete { snapshot } => {
                    zfs_mgr.delete_snapshot(&snapshot)?;
                    info!("ZFS snapshot deleted: {}", snapshot);
                }
                ZfsCommand::List { dataset } => {
                    let snaps = zfs_mgr.list_snapshots(dataset.as_deref())?;
                    for snap in snaps {
                        println!("{}", snap);
                    }
                }
                ZfsCommand::Rollback { snapshot } => {
                    zfs_mgr.rollback_snapshot(&snapshot)?;
                    info!("ZFS snapshot rolled back: {}", snapshot);
                }
                ZfsCommand::Clone { snapshot, new_dataset } => {
                    zfs_mgr.clone_snapshot(&snapshot, &new_dataset)?;
                }
                ZfsCommand::Send { snapshot, output } => {
                    zfs_mgr.send_snapshot(&snapshot, &output)?;
                }
                ZfsCommand::Receive { dataset, input } => {
                    zfs_mgr.receive_snapshot(&dataset, &input)?;
                }
                ZfsCommand::Hold { snapshot, tag } => {
                    zfs_mgr.hold_snapshot(&snapshot, &tag)?;
                }
                ZfsCommand::Release { snapshot, tag } => {
                    zfs_mgr.release_snapshot(&snapshot, &tag)?;
                }
            }
        }
        Command::Btrbk { command } => {
            match command {
                BtrbkCommand::Run { config } => {
                    btrbk_mgr.run_backup(config.as_deref())?;
                }
                BtrbkCommand::List { config } => {
                    let backups = btrbk_mgr.list_backups(config.as_deref())?;
                    for backup in backups {
                        println!("{}", backup);
                    }
                }
                BtrbkCommand::Config { config } => {
                    let cfg = btrbk_mgr.get_config(config.as_deref())?;
                    println!("{}", cfg);
                }
                BtrbkCommand::Check { config } => {
                    btrbk_mgr.check_config(config.as_deref())?;
                }
            }
        }
        Command::List { fs_type } => {
            match fs_type.as_deref() {
                Some("btrfs") => {
                    // Would need a path
                    println!("Specify path for btrfs");
                }
                Some("zfs") => {
                    let snaps = zfs_mgr.list_snapshots(None)?;
                    for snap in snaps {
                        println!("{}", snap);
                    }
                }
                _ => {
                    // Try both
                    let zfs_snaps = zfs_mgr.list_snapshots(None).unwrap_or_default();
                    for snap in zfs_snaps {
                        println!("ZFS: {}", snap);
                    }
                }
            }
        }
        Command::Interactive => {
            tui::run_tui(btrfs_mgr, zfs_mgr, btrbk_mgr).await?;
        }
    }

    Ok(())
}