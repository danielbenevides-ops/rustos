use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use tracing::{info, warn};

mod config;
mod stats;
mod qemu;
mod boot;
mod package;
mod memory;
mod disk;
mod network;
mod cpu;
mod regression;
mod report;
mod utils;

use config::BenchmarkConfig;
use qemu::check_kvm_available;
use regression::{RegressionDetector, generate_void_baselines};
use stats::BenchmarkSuite;
use utils::{init_logging, ensure_output_dir, validate_iso, check_qemu_available};

#[derive(Parser)]
#[command(name = "rustos-benchmarks")]
#[command(about = "RUSTOS Performance Benchmark Suite")]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    #[arg(short, long, default_value = "info")]
    log_level: String,

    #[arg(long, default_value = "/h/rustos/benchmarks/results")]
    output_dir: PathBuf,

    #[arg(long)]
    config: Option<PathBuf>,

    #[arg(long)]
    profile: Option<String>,

    #[arg(long, default_value = "5")]
    iterations: usize,

    #[arg(long, default_value = "4096")]
    memory_mb: usize,

    #[arg(long, default_value = "4")]
    cpus: usize,

    #[arg(long, default_value = "300")]
    timeout_secs: u64,

    #[arg(long)]
    no_kvm: bool,

    #[arg(long)]
    firmware: Option<PathBuf>,

    #[arg(long, default_value = "true")]
    json: bool,

    #[arg(long, default_value = "true")]
    csv: bool,

    #[arg(long, default_value = "true")]
    markdown: bool,

    #[arg(long, default_value = "true")]
    charts: bool,


}

#[derive(Subcommand)]
enum Commands {
    /// Run boot time benchmarks
    BootTime,
    /// Run package management benchmarks
    PackageMgmt,
    /// Run memory usage benchmarks
    MemoryUsage,
    /// Run disk I/O benchmarks
    DiskIo,
    /// Run network benchmarks
    Network,
    /// Run CPU benchmarks
    Cpu,
    /// Run all benchmarks
    All,
    /// List available profiles
    ListProfiles,
    /// Generate report from existing results
    Report {
        #[arg(long)]
        results_dir: PathBuf,
    },
    /// Run regression detection against baselines
    Regression {
        #[arg(long)]
        baseline_file: Option<PathBuf>,
        #[arg(long, default_value = "10.0")]
        tolerance: f64,
    },
    /// Generate Void Linux baseline file
    GenerateBaselines {
        #[arg(long)]
        output: PathBuf,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    init_logging(&cli.log_level);

    // Load or create config early for list-profiles
    let mut config = BenchmarkConfig::load_or_default(cli.config.as_ref())?;
    
    // Filter profiles if specified
    if let Some(profile_name) = cli.profile {
        config.profiles.retain(|p| p.name == profile_name);
        if config.profiles.is_empty() {
            anyhow::bail!("Profile '{}' not found", profile_name);
        }
    }

    if matches!(cli.command, Commands::ListProfiles) {
        list_profiles(&config);
        return Ok(());
    }

    if matches!(cli.command, Commands::Report { .. }) {
        ensure_output_dir(&cli.output_dir)?;
        if let Commands::Report { results_dir } = cli.command {
            generate_report_from_dir(&results_dir, &cli.output_dir).await?;
        }
        return Ok(());
    }

    if matches!(cli.command, Commands::GenerateBaselines { .. }) {
        if let Commands::GenerateBaselines { output } = cli.command {
            generate_baseline_file(&output)?;
        }
        return Ok(());
    }

    // Check prerequisites
    check_qemu_available()?;
    
    let kvm_available = check_kvm_available().await;
    if !kvm_available && !cli.no_kvm {
        warn!("KVM not available, falling back to TCG (will be slower)");
    }

    let use_kvm = kvm_available && !cli.no_kvm;

    // Override with CLI args
    config.iterations = cli.iterations;
    config.qemu.memory_mb = cli.memory_mb;
    config.qemu.cpus = cli.cpus;
    config.qemu.timeout_secs = cli.timeout_secs;
    config.qemu.kvm = use_kvm;
    config.qemu.firmware = cli.firmware;
    config.output.directory = cli.output_dir.clone();
    config.output.json = cli.json;
    config.output.csv = cli.csv;
    config.output.markdown = cli.markdown;
    config.output.charts = cli.charts;

    ensure_output_dir(&cli.output_dir)?;

    // Validate ISOs
    for profile in &config.profiles {
        validate_iso(&profile.iso_path)?;
    }

    let mut suite = BenchmarkSuite::new();

    match cli.command {
        Commands::BootTime => {
            run_boot_benchmarks(&config, &mut suite).await?;
        }
        Commands::PackageMgmt => {
            run_package_benchmarks(&config, &mut suite).await?;
        }
        Commands::MemoryUsage => {
            run_memory_benchmarks(&config, &mut suite).await?;
        }
        Commands::DiskIo => {
            run_disk_benchmarks(&config, &mut suite).await?;
        }
        Commands::Network => {
            run_network_benchmarks(&config, &mut suite).await?;
        }
        Commands::Cpu => {
            run_cpu_benchmarks(&config, &mut suite).await?;
        }
        Commands::All => {
            run_boot_benchmarks(&config, &mut suite).await?;
            run_package_benchmarks(&config, &mut suite).await?;
            run_memory_benchmarks(&config, &mut suite).await?;
            run_disk_benchmarks(&config, &mut suite).await?;
            run_network_benchmarks(&config, &mut suite).await?;
            run_cpu_benchmarks(&config, &mut suite).await?;
        }
        Commands::Regression { baseline_file, tolerance } => {
            run_regression_detection(&config, &mut suite, baseline_file, tolerance).await?;
            return Ok(());
        }
        Commands::GenerateBaselines { output } => {
            generate_baseline_file(&output)?;
            return Ok(());
        }
        Commands::ListProfiles => {
            list_profiles(&config);
            return Ok(());
        }
        Commands::Report { .. } => unreachable!(),
    }

    // Save results
    if config.output.json {
        report::save_json_results(&suite, &cli.output_dir)?;
    }
    if config.output.csv {
        report::save_csv_results(&suite, &cli.output_dir)?;
    }
    if config.output.markdown {
        report::generate_markdown_report(&suite, &cli.output_dir)?;
    }
    if config.output.charts {
        report::generate_charts(&suite, &cli.output_dir)?;
    }

    // Print summary
    print_summary(&suite);

    Ok(())
}

async fn run_boot_benchmarks(config: &BenchmarkConfig, suite: &mut BenchmarkSuite) -> Result<()> {
    info!("Running boot time benchmarks for {} profiles", config.profiles.len());

    for profile in &config.profiles {
        let results = boot::run_boot_time_benchmarks(
            &profile.name,
            &profile.iso_path,
            config.iterations,
            &config.qemu,
            &config.output.directory,
        ).await?;

        for result in results {
            result.print();
            suite.add_result(result);
        }
    }

    Ok(())
}

async fn run_package_benchmarks(config: &BenchmarkConfig, suite: &mut BenchmarkSuite) -> Result<()> {
    info!("Running package management benchmarks for {} profiles", config.profiles.len());

    for profile in &config.profiles {
        let results = package::run_package_benchmarks(
            &profile.name,
            &profile.iso_path,
            config.iterations,
            &config.qemu,
            &config.output.directory,
        ).await?;

        for result in results {
            result.print();
            suite.add_result(result);
        }
    }

    Ok(())
}

async fn run_memory_benchmarks(config: &BenchmarkConfig, suite: &mut BenchmarkSuite) -> Result<()> {
    info!("Running memory usage benchmarks for {} profiles", config.profiles.len());

    for profile in &config.profiles {
        let results = memory::run_memory_benchmarks(
            &profile.name,
            &profile.iso_path,
            config.iterations,
            &config.qemu,
            &config.output.directory,
        ).await?;

        for result in results {
            result.print();
            suite.add_result(result);
        }
    }

    Ok(())
}

async fn run_disk_benchmarks(config: &BenchmarkConfig, suite: &mut BenchmarkSuite) -> Result<()> {
    info!("Running disk I/O benchmarks for {} profiles", config.profiles.len());

    for profile in &config.profiles {
        let results = disk::run_disk_io_benchmarks(
            &profile.name,
            &profile.iso_path,
            config.iterations,
            &config.qemu,
            &config.output.directory,
        ).await?;

        for result in results {
            result.print();
            suite.add_result(result);
        }
    }

    Ok(())
}

async fn run_network_benchmarks(config: &BenchmarkConfig, suite: &mut BenchmarkSuite) -> Result<()> {
    info!("Running network benchmarks for {} profiles", config.profiles.len());

    for profile in &config.profiles {
        let results = network::run_network_benchmarks(
            &profile.name,
            &profile.iso_path,
            config.iterations,
            &config.qemu,
            &config.output.directory,
        ).await?;

        for result in results {
            result.print();
            suite.add_result(result);
        }
    }

    Ok(())
}

async fn run_cpu_benchmarks(config: &BenchmarkConfig, suite: &mut BenchmarkSuite) -> Result<()> {
    info!("Running CPU benchmarks for {} profiles", config.profiles.len());

    for profile in &config.profiles {
        let results = cpu::run_cpu_benchmarks(
            &profile.name,
            &profile.iso_path,
            config.iterations,
            &config.qemu,
            &config.output.directory,
        ).await?;

        for result in results {
            result.print();
            suite.add_result(result);
        }
    }

    Ok(())
}

async fn run_regression_detection(
    config: &BenchmarkConfig,
    suite: &mut BenchmarkSuite,
    baseline_file: Option<PathBuf>,
    tolerance: f64,
) -> Result<()> {
    info!("Running regression detection with tolerance: {}%", tolerance);

    // First run all benchmarks to get current results
    run_boot_benchmarks(config, suite).await?;
    run_package_benchmarks(config, suite).await?;
    run_memory_benchmarks(config, suite).await?;
    run_disk_benchmarks(config, suite).await?;
    run_network_benchmarks(config, suite).await?;
    run_cpu_benchmarks(config, suite).await?;

    // Load or generate baselines
    let mut detector = RegressionDetector::new(tolerance);
    
    if let Some(baseline_path) = baseline_file {
        detector.load_baselines(&baseline_path)?;
    } else {
        // Use built-in Void Linux baselines
        let void_baselines = generate_void_baselines();
        detector.baselines = void_baselines;
    }

    // Detect regressions
    let reports = detector.detect_regressions(suite);
    
    for report in &reports {
        detector.print_report(report);
    }

    // Save regression report
    let report_path = config.output.directory.join(format!("regression_report_{}.json", chrono::Utc::now().format("%Y%m%d_%H%M%S")));
    let json = serde_json::to_string_pretty(&reports)?;
    std::fs::write(&report_path, json)?;
    info!("Regression report saved to {}", report_path.display());

    // Exit with error code if critical regressions found
    let has_critical = reports.iter().any(|r| {
        r.regressions.iter().any(|reg| matches!(reg.severity, regression::RegressionSeverity::Critical))
    });
    
    if has_critical {
        anyhow::bail!("Critical regressions detected!");
    }

    Ok(())
}

fn generate_baseline_file(output: &PathBuf) -> Result<()> {
    info!("Generating Void Linux baseline file at {}", output.display());
    
    let baselines = generate_void_baselines();
    let json = serde_json::to_string_pretty(&baselines)?;
    std::fs::write(output, json)?;
    
    println!("Baseline file generated at {}", output.display());
    Ok(())
}

async fn generate_report_from_dir(results_dir: &PathBuf, output_dir: &PathBuf) -> Result<()> {
    info!("Generating report from {}", results_dir.display());
    
    // Find latest JSON results file
    let entries = std::fs::read_dir(results_dir)?;
    let mut json_files: Vec<_> = entries
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().map_or(false, |ext| ext == "json"))
        .collect();
    
    json_files.sort_by_key(|e| e.metadata().ok().and_then(|m| m.modified().ok()));
    
    if let Some(latest) = json_files.last() {
        let content = std::fs::read_to_string(latest.path())?;
        let suite: BenchmarkSuite = serde_json::from_str(&content)?;
        
        ensure_output_dir(output_dir)?;
        
        report::generate_markdown_report(&suite, output_dir)?;
        report::generate_charts(&suite, output_dir)?;
        
        info!("Report generated in {}", output_dir.display());
    } else {
        warn!("No JSON results found in {}", results_dir.display());
    }
    
    Ok(())
}

fn list_profiles(config: &BenchmarkConfig) {
    println!("Available profiles:");
    for profile in &config.profiles {
        let exists = if profile.iso_path.exists() { "✓" } else { "✗" };
        println!("  {} {} - {}", exists, profile.name, profile.description);
    }
}

fn print_summary(suite: &BenchmarkSuite) {
    println!("\n{}", "=".repeat(60));
    println!("BENCHMARK SUMMARY");
    println!("{}", "=".repeat(60));
    println!("Total benchmarks: {}", suite.summary.total_benchmarks);
    println!("Total iterations: {}", suite.summary.total_iterations);
    println!("Profiles tested: {}", suite.summary.profiles_tested.join(", "));
    println!("Categories tested: {}", suite.summary.categories_tested.join(", "));
    println!("{}", "=".repeat(60));
}