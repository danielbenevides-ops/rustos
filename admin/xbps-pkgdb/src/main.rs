use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use tracing::{info, warn};

mod backup;
mod restore;
mod schema;

use backup::{Backup, list_packages, verify_backup};
use restore::Restore;

#[derive(Parser)]
#[command(name = "xbps-pkgdb", version, about = "xbps package database backup/restore")]
struct Cli {
    #[command(subcommand)]
    command: Command,

    /// Path to xbps database directory
    #[arg(short, long, default_value = "/var/db/xbps")]
    db_path: PathBuf,

    /// Backup/restore file path
    #[arg(short, long)]
    file: Option<PathBuf>,

    /// Compression algorithm
    #[arg(short, long, default_value = "zstd")]
    compression: Compression,

    /// Verbose output
    #[arg(short, long)]
    verbose: bool,
}

#[derive(Subcommand)]
enum Command {
    /// Backup the package database
    Backup {
        /// Include package files in backup
        #[arg(long)]
        include_files: bool,
    },
    /// Restore the package database
    Restore {
        /// Force restore even if database exists
        #[arg(long)]
        force: bool,
    },
    /// Verify backup integrity
    Verify,
    /// List packages in backup
    List,
}

#[derive(clap::ValueEnum, Clone, Copy)]
enum Compression {
    None,
    Gzip,
    Zstd,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    if cli.verbose {
        tracing_subscriber::fmt::init();
    }

    let db_path = cli.db_path;
    let backup_file = cli.file.unwrap_or_else(|| {
        let timestamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
        PathBuf::from(format!("xbps-pkgdb-backup-{}.tar{}", timestamp, cli.compression.extension()))
    });

    match cli.command {
        Command::Backup { include_files } => {
            let backup = Backup::new(db_path, backup_file, cli.compression, include_files);
            backup.run().await?;
        }
        Command::Restore { force } => {
            let restore = Restore::new(db_path, backup_file, force);
            restore.run().await?;
        }
        Command::Verify => {
            backup::verify_backup(&backup_file, cli.compression).await?;
        }
        Command::List => {
            backup::list_packages(&backup_file, cli.compression).await?;
        }
    }

    Ok(())
}

impl Compression {
    fn extension(&self) -> &'static str {
        match self {
            Compression::None => ".tar",
            Compression::Gzip => ".tar.gz",
            Compression::Zstd => ".tar.zst",
        }
    }
}