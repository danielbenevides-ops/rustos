use anyhow::Result;
use clap::{Parser, Subcommand};
use rustos_qemu_controller::{QemuConfig, QemuInstance};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tokio::time::sleep;
use tracing::{info, warn};

#[derive(Parser)]
#[command(name = "rustos-benchmarks")]
#[command(about = "RUSTOS Performance Benchmarks")]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    #[arg(short, long, default_value = "info")]
    log_level: String,

    #[arg(long, default_value = "/tmp/rustos-benchmarks")]
    output_dir: PathBuf,

    #[arg(long)]
    iso_path: Option<PathBuf>,

    #[arg(long, default_value = "2048")]
    memory_mb: usize,

    #[arg(long, default_value = "2")]
    cpus: usize,

    #[arg(long, default_value = "120")]
    timeout_secs: u64,

    #[arg(long, default_value = "3")]
    iterations: usize,
}

#[derive(Subcommand)]
enum Commands {
    /// Run boot time benchmark
    BootTime,
    /// Run package install time benchmark
    PackageInstall,
    /// Run memory usage benchmark
    MemoryUsage,
    /// Run disk I/O benchmark
    DiskIo,
    /// Run all benchmarks
    All,
    /// List available benchmarks
    List,
}

#[derive(Debug, Serialize, Deserialize)]
struct BenchmarkResult {
    name: String,
    iterations: usize,
    mean_ms: f64,
    min_ms: f64,
    max_ms: f64,
    std_dev_ms: f64,
    unit: String,
    timestamp: String,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    init_logging(&cli.log_level);

    let iso_path = cli.iso_path.unwrap_or_else(|| {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../build/iso/rustos.iso")
    });

    if !iso_path.exists() {
        eprintln!("ISO not found at: {}", iso_path.display());
        std::process::exit(1);
    }

    std::fs::create_dir_all(&cli.output_dir)?;

    let config = QemuConfig {
        memory_mb: cli.memory_mb,
        cpus: cli.cpus,
        kvm: true,
        ..Default::default()
    };

    match cli.command {
        Commands::BootTime => {
            run_boot_time_benchmark(&iso_path, &config, &cli.output_dir, cli.iterations).await?;
        }
        Commands::PackageInstall => {
            run_package_install_benchmark(&iso_path, &config, &cli.output_dir, cli.iterations).await?;
        }
        Commands::MemoryUsage => {
            run_memory_usage_benchmark(&iso_path, &config, &cli.output_dir, cli.iterations).await?;
        }
        Commands::DiskIo => {
            run_disk_io_benchmark(&iso_path, &config, &cli.output_dir, cli.iterations).await?;
        }
        Commands::All => {
            run_boot_time_benchmark(&iso_path, &config, &cli.output_dir, cli.iterations).await?;
            run_package_install_benchmark(&iso_path, &config, &cli.output_dir, cli.iterations).await?;
            run_memory_usage_benchmark(&iso_path, &config, &cli.output_dir, cli.iterations).await?;
            run_disk_io_benchmark(&iso_path, &config, &cli.output_dir, cli.iterations).await?;
        }
        Commands::List => {
            list_benchmarks();
        }
    }

    Ok(())
}

async fn run_boot_time_benchmark(
    iso_path: &PathBuf,
    config: &QemuConfig,
    output_dir: &PathBuf,
    iterations: usize,
) -> Result<()> {
    info!("Running boot time benchmark ({} iterations)", iterations);
    let mut times = Vec::new();

    for i in 1..=iterations {
        info!("Iteration {}/{}", i, iterations);
        let mut qemu = QemuInstance::spawn(iso_path, config.clone(), output_dir.clone()).await?;

        let boot_time = qemu.wait_for_boot(120).await?;
        times.push(boot_time.as_millis() as f64);

        qemu.shutdown().await?;
        sleep(Duration::from_secs(2)).await;
    }

    let result = calculate_stats("boot_time", times, "ms");
    save_result(&result, output_dir)?;
    print_result(&result);

    Ok(())
}

async fn run_package_install_benchmark(
    iso_path: &PathBuf,
    config: &QemuConfig,
    output_dir: &PathBuf,
    iterations: usize,
) -> Result<()> {
    info!("Running package install benchmark ({} iterations)", iterations);
    let mut times = Vec::new();

    for i in 1..=iterations {
        info!("Iteration {}/{}", i, iterations);
        let mut qemu = QemuInstance::spawn(iso_path, config.clone(), output_dir.clone()).await?;

        qemu.wait_for_boot(120).await?;
        qemu.wait_for_login_prompt(60).await?;
        qemu.execute_command("root\n", 10).await?;
        qemu.execute_command("\n", 5).await?;

        let start = Instant::now();
        qemu.execute_command("xbps-install -S\n", 60).await?;
        qemu.execute_command("xbps-install -y curl\n", 180).await?;
        let elapsed = start.elapsed();

        times.push(elapsed.as_millis() as f64);

        qemu.shutdown().await?;
        sleep(Duration::from_secs(2)).await;
    }

    let result = calculate_stats("package_install", times, "ms");
    save_result(&result, output_dir)?;
    print_result(&result);

    Ok(())
}

async fn run_memory_usage_benchmark(
    iso_path: &PathBuf,
    config: &QemuConfig,
    output_dir: &PathBuf,
    iterations: usize,
) -> Result<()> {
    info!("Running memory usage benchmark ({} iterations)", iterations);
    let mut usages = Vec::new();

    for i in 1..=iterations {
        info!("Iteration {}/{}", i, iterations);
        let mut qemu = QemuInstance::spawn(iso_path, config.clone(), output_dir.clone()).await?;

        qemu.wait_for_boot(120).await?;
        sleep(Duration::from_secs(5)).await;

        if let Ok(metrics) = qemu.collect_performance_metrics().await {
            if let Some(mem) = metrics.memory_usage_mb {
                usages.push(mem as f64);
            }
        }

        qemu.shutdown().await?;
        sleep(Duration::from_secs(2)).await;
    }

    if usages.is_empty() {
        warn!("No memory metrics collected");
        return Ok(());
    }

    let result = calculate_stats("memory_usage", usages, "MB");
    save_result(&result, output_dir)?;
    print_result(&result);

    Ok(())
}

async fn run_disk_io_benchmark(
    iso_path: &PathBuf,
    config: &QemuConfig,
    output_dir: &PathBuf,
    iterations: usize,
) -> Result<()> {
    info!("Running disk I/O benchmark ({} iterations)", iterations);
    let mut read_times = Vec::new();
    let mut write_times = Vec::new();

    for i in 1..=iterations {
        info!("Iteration {}/{}", i, iterations);
        let mut qemu = QemuInstance::spawn(iso_path, config.clone(), output_dir.clone()).await?;

        qemu.wait_for_boot(120).await?;
        qemu.wait_for_login_prompt(60).await?;
        qemu.execute_command("root\n", 10).await?;
        qemu.execute_command("\n", 5).await?;

        // Write test
        let start = Instant::now();
        qemu.execute_command("dd if=/dev/zero of=/tmp/test.img bs=1M count=100 oflag=direct\n", 60).await?;
        let write_time = start.elapsed();
        write_times.push(write_time.as_millis() as f64);

        // Read test
        let start = Instant::now();
        qemu.execute_command("dd if=/tmp/test.img of=/dev/null bs=1M iflag=direct\n", 60).await?;
        let read_time = start.elapsed();
        read_times.push(read_time.as_millis() as f64);

        qemu.execute_command("rm /tmp/test.img\n", 10).await?;
        qemu.shutdown().await?;
        sleep(Duration::from_secs(2)).await;
    }

    let write_result = calculate_stats("disk_write", write_times, "ms");
    let read_result = calculate_stats("disk_read", read_times, "ms");

    save_result(&write_result, output_dir)?;
    save_result(&read_result, output_dir)?;
    print_result(&write_result);
    print_result(&read_result);

    Ok(())
}

fn calculate_stats(name: &str, values: Vec<f64>, unit: &str) -> BenchmarkResult {
    let n = values.len() as f64;
    let sum: f64 = values.iter().sum();
    let mean = sum / n;

    let min = values.iter().fold(f64::INFINITY, |a, &b| a.min(b));
    let max = values.iter().fold(f64::NEG_INFINITY, |a, &b| a.max(b));

    let variance: f64 = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n;
    let std_dev = variance.sqrt();

    BenchmarkResult {
        name: name.to_string(),
        iterations: values.len(),
        mean_ms: mean,
        min_ms: min,
        max_ms: max,
        std_dev_ms: std_dev,
        unit: unit.to_string(),
        timestamp: chrono::Utc::now().to_rfc3339(),
    }
}

fn save_result(result: &BenchmarkResult, output_dir: &PathBuf) -> Result<()> {
    let json_path = output_dir.join(format!("{}-{}.json", result.name, chrono::Utc::now().format("%Y%m%d-%H%M%S")));
    let json = serde_json::to_string_pretty(result)?;
    std::fs::write(&json_path, json)?;
    info!("Saved benchmark result to {}", json_path.display());

    // Also append to CSV
    let csv_path = output_dir.join("benchmarks.csv");
    let mut writer = csv::WriterBuilder::new()
        .has_headers(!csv_path.exists())
        .from_path(&csv_path)?;
    writer.serialize(result)?;
    writer.flush()?;

    Ok(())
}

fn print_result(result: &BenchmarkResult) {
    println!("\n=== {} ===", result.name);
    println!("Iterations: {}", result.iterations);
    println!("Mean: {:.2} {}", result.mean_ms, result.unit);
    println!("Min:  {:.2} {}", result.min_ms, result.unit);
    println!("Max:  {:.2} {}", result.max_ms, result.unit);
    println!("StdDev: {:.2} {}", result.std_dev_ms, result.unit);
}

fn list_benchmarks() {
    println!("Available benchmarks:");
    println!("  boot-time      - Measure kernel to login prompt time");
    println!("  package-install - Measure xbps-install time for a package");
    println!("  memory-usage   - Measure VM memory consumption");
    println!("  disk-io        - Measure disk read/write throughput");
    println!("  all            - Run all benchmarks");
}

fn init_logging(level: &str) {
    use tracing_subscriber::{fmt, EnvFilter};

    let filter = EnvFilter::try_from_default_env()
        .or_else(|_| EnvFilter::try_new(level))
        .unwrap();

    fmt()
        .with_env_filter(filter)
        .with_target(false)
        .init();
}