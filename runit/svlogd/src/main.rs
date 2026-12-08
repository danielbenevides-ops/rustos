//! svlogd - Log daemon for runit services

use std::path::PathBuf;
use clap::Parser;
use runit_log::{LogManager, LogRotationConfig, RotationInterval};
use anyhow::Result;
use tracing::{info, error, warn};
use tokio::signal;
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use flate2::write::GzEncoder;
use flate2::Compression;
use chrono::Local;

#[derive(Parser)]
#[command(name = "svlogd", version, about = "Log daemon for runit")]
struct Cli {
    /// Log directory
    #[arg(default_value = "/var/log/runit")]
    log_dir: PathBuf,

    /// Service name (for service-specific logging)
    #[arg(short, long)]
    service: Option<String>,

    /// Rotation interval
    #[arg(short, long, value_enum, default_value = "daily")]
    interval: RotationIntervalArg,

    /// Max log file size
    #[arg(short, long, default_value = "100M")]
    max_size: String,

    /// Max rotated files
    #[arg(short, long, default_value = "10")]
    max_files: u32,

    /// Compress rotated files
    #[arg(short, long, default_value = "true")]
    compress: bool,

    /// Date format
    #[arg(long, default_value = "%Y-%m-%d")]
    date_format: String,

    /// Run in foreground
    #[arg(short, long)]
    foreground: bool,

    /// Config file
    #[arg(short, long)]
    config: Option<PathBuf>,
}

#[derive(clap::ValueEnum, Clone, Copy)]
enum RotationIntervalArg {
    Hourly,
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

impl From<RotationIntervalArg> for RotationInterval {
    fn from(arg: RotationIntervalArg) -> Self {
        match arg {
            RotationIntervalArg::Hourly => RotationInterval::Hourly,
            RotationIntervalArg::Daily => RotationInterval::Daily,
            RotationIntervalArg::Weekly => RotationInterval::Weekly,
            RotationIntervalArg::Monthly => RotationInterval::Monthly,
            RotationIntervalArg::Yearly => RotationInterval::Yearly,
        }
    }
}

fn parse_size(size: &str) -> u64 {
    let size = size.trim().to_uppercase();
    if size.ends_with('K') {
        size.trim_end_matches('K').parse::<u64>().unwrap_or(0) * 1024
    } else if size.ends_with('M') {
        size.trim_end_matches('M').parse::<u64>().unwrap_or(0) * 1024 * 1024
    } else if size.ends_with('G') {
        size.trim_end_matches('G').parse::<u64>().unwrap_or(0) * 1024 * 1024 * 1024
    } else {
        size.parse::<u64>().unwrap_or(100 * 1024 * 1024)
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    tracing_subscriber::fmt()
        .with_env_filter("info")
        .init();

    let rotation_config = LogRotationConfig {
        interval: cli.interval.into(),
        max_size: parse_size(&cli.max_size),
        max_files: cli.max_files,
        compress: cli.compress,
        date_format: cli.date_format,
        ..Default::default()
    };

    let log_manager = LogManager::new(cli.log_dir.clone(), rotation_config);

    // Initialize service logs if service specified
    if let Some(service) = &cli.service {
        let service_obj = runit_core::Service::new(service);
        log_manager.init_service_logs(&service_obj).await?;
    }

    info!("svlogd started for log directory: {:?}", cli.log_dir);

    if cli.foreground {
        run_foreground(&log_manager, cli.service.as_deref()).await?;
    } else {
        run_daemon(&log_manager, cli.service.as_deref()).await?;
    }

    Ok(())
}

async fn run_foreground(log_manager: &LogManager, service: Option<&str>) -> Result<()> {
    let mut interval = tokio::time::interval(log_manager.rotation_config.interval.duration().to_std().unwrap());
    
    loop {
        tokio::select! {
            _ = interval.tick() => {
                if let Err(e) = log_manager.rotate_all().await {
                    error!("Log rotation failed: {}", e);
                }
            }
            _ = signal::ctrl_c() => {
                info!("Shutting down svlogd");
                break;
            }
        }
    }
    
    Ok(())
}

async fn run_daemon(log_manager: &LogManager, service: Option<&str>) -> Result<()> {
    // In daemon mode, we'd fork and run in background
    // For simplicity, run similar to foreground but detached
    run_foreground(log_manager, service).await
}

// Standalone log processor (for pipe input)
async fn process_stdin_logs(service: &str, log_dir: &PathBuf, rotation_config: LogRotationConfig) -> Result<()> {
    let service_log = log_dir.join(service);
    std::fs::create_dir_all(&service_log)?;
    
    let current_log = service_log.join("current");
    let mut current_file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&current_log)?;
    
    let stdin = std::io::stdin();
    let reader = BufReader::new(stdin.lock());
    
    for line in reader.lines() {
        let line = line?;
        let timestamp = Local::now().format("%Y-%m-%d %H:%M:%S%.3f").to_string();
        let log_line = format!("{} {}\n", timestamp, line);
        
        current_file.write_all(log_line.as_bytes())?;
        current_file.flush()?;
        
        // Check rotation
        let metadata = current_file.metadata()?;
        if metadata.len() > rotation_config.max_size {
            current_file.flush()?;
            drop(current_file);
            
            // Rotate
            let timestamp = Local::now().format(&rotation_config.date_format).to_string();
            let rotated = service_log.join(format!("current.{}", timestamp));
            std::fs::rename(&current_log, &rotated)?;
            
            if rotation_config.compress {
                let input = File::open(&rotated)?;
                let output = File::create(format!("{}.gz", rotated.display()))?;
                let mut encoder = GzEncoder::new(output, Compression::default());
                std::io::copy(&mut BufReader::new(input), &mut encoder)?;
                encoder.finish()?;
                std::fs::remove_file(&rotated)?;
            }
            
            current_file = File::create(&current_log)?;
        }
    }
    
    Ok(())
}