//! svlogd - Log daemon for runit

use std::path::PathBuf;
use std::sync::Arc;
use clap::Parser;
use runit_log::{Svlogd, SvlogdConfig, LogRotator, RotationConfig, RotationPolicy};
use signal_hook::consts::{SIGTERM, SIGINT, SIGHUP, SIGUSR1};
use signal_hook_tokio::Signals;
use tokio::sync::mpsc;
use tracing::{error, info, Level};
use tracing_subscriber::FmtSubscriber;

#[derive(Parser)]
#[command(name = "svlogd", version, about = "Log daemon for runit")]
struct Cli {
    /// Log directory
    #[arg(short, long, default_value = "/var/log/runit")]
    log_dir: PathBuf,

    /// Service name (for per-service logging)
    #[arg(short, long)]
    service: Option<String>,

    /// Maximum log file size
    #[arg(long, default_value = "100M")]
    max_size: String,

    /// Maximum number of rotated files
    #[arg(long, default_value = "10")]
    max_files: u32,

    /// Rotate interval
    #[arg(long, default_value = "daily")]
    rotate_interval: RotationInterval,

    /// Compress rotated files
    #[arg(long, default_value = "true")]
    compress: bool,

    /// Timestamp format
    #[arg(long, default_value = "%Y-%m-%d_%H-%M-%S")]
    timestamp_format: String,

    /// Log prefix
    #[arg(long)]
    prefix: Option<String>,

    /// Filter script
    #[arg(long)]
    filter: Option<String>,

    /// Processor script
    #[arg(long)]
    processor: Option<String>,

    /// Log level
    #[arg(short, long, default_value = "info")]
    log_level: Level,
}

#[derive(clap::ValueEnum, Clone, Copy)]
enum RotationInterval {
    Hourly,
    Daily,
    Weekly,
    Monthly,
}

impl From<RotationInterval> for RotationPolicy {
    fn from(v: RotationInterval) -> Self {
        match v {
            RotationInterval::Hourly => RotationPolicy::Hourly,
            RotationInterval::Daily => RotationPolicy::Daily,
            RotationInterval::Weekly => RotationPolicy::Weekly,
            RotationInterval::Monthly => RotationPolicy::Monthly,
        }
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    let subscriber = FmtSubscriber::builder()
        .with_max_level(cli.log_level)
        .finish();
    tracing::subscriber::set_global_default(subscriber)?;

    // Parse max size
    let max_size = parse_size(&cli.max_size)?;

    // Create log directory
    let log_dir = if let Some(service) = &cli.service {
        cli.log_dir.join(service)
    } else {
        cli.log_dir
    };
    tokio::fs::create_dir_all(&log_dir).await?;

    // Create svlogd config
    let config = SvlogdConfig {
        log_dir: log_dir.clone(),
        max_size,
        max_files: cli.max_files,
        rotate_interval: std::time::Duration::from_secs(match cli.rotate_interval {
            RotationInterval::Hourly => 3600,
            RotationInterval::Daily => 86400,
            RotationInterval::Weekly => 604800,
            RotationInterval::Monthly => 2592000,
        }),
        compress: cli.compress,
        timestamp_format: cli.timestamp_format,
        prefix: cli.prefix,
        filter_script: cli.filter,
        processor_script: cli.processor,
        notify_on_rotate: false,
    };

    // Create and start svlogd
    let mut svlogd = Svlogd::new(config)?;
    svlogd.start().await?;

    info!("svlogd started for {:?}", log_dir);

    // Set up signal handling
    let signals = Signals::new([SIGTERM, SIGINT, SIGHUP, SIGUSR1])?;
    let mut signals = signals.fuse();

    let (shutdown_tx, mut shutdown_rx) = mpsc::channel(1);
    let svlogd = Arc::new(tokio::sync::Mutex::new(svlogd));

    // Handle signals
    tokio::spawn(async move {
        while let Some(signal) = signals.next().await {
            match signal {
                SIGTERM | SIGINT => {
                    info!("Received shutdown signal");
                    let _ = shutdown_tx.send(()).await;
                }
                SIGHUP => {
                    info!("Received SIGHUP, rotating logs");
                    let svlogd = svlogd.lock().await;
                    if let Err(e) = svlogd.rotate().await {
                        error!("Failed to rotate logs: {}", e);
                    }
                }
                SIGUSR1 => {
                    info!("Received SIGUSR1, flushing logs");
                    // Flush would be implemented
                }
                _ => {}
            }
        }
    });

    // Wait for shutdown
    shutdown_rx.recv().await;

    // Stop svlogd
    let mut svlogd = svlogd.lock().await;
    svlogd.stop().await?;

    info!("svlogd stopped");
    Ok(())
}

fn parse_size(s: &str) -> anyhow::Result<u64> {
    let s = s.trim().to_uppercase();
    let (num_str, unit) = if s.ends_with("KB") || s.ends_with("MB") || s.ends_with("GB") || s.ends_with("TB") || s.ends_with("PB") {
        (&s[..s.len()-2], &s[s.len()-2..])
    } else if s.ends_with('B') || s.ends_with('K') || s.ends_with('M') || s.ends_with('G') || s.ends_with('T') || s.ends_with('P') {
        (&s[..s.len()-1], &s[s.len()-1..])
    } else {
        return Err(anyhow::anyhow!("Invalid size format: {}", s));
    };

    let num: f64 = num_str.parse()?;
    let multiplier = match unit {
        "B" => 1.0,
        "K" | "KB" => 1024.0,
        "M" | "MB" => 1024.0 * 1024.0,
        "G" | "GB" => 1024.0 * 1024.0 * 1024.0,
        "T" | "TB" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        "P" | "PB" => 1024.0 * 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => return Err(anyhow::anyhow!("Invalid unit: {}", unit)),
    };

    Ok((num * multiplier) as u64)
}