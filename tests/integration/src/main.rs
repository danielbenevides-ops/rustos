use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::time::Instant;
use tracing::{error, info};

mod boot;
mod desktop;
mod network;
mod types;
mod xbps;

use boot::BootTester;
use desktop::DesktopTester;
use network::NetworkTester;
use rustos_qemu_controller::QemuConfig;
use types::{TestContext, TestResult};
use xbps::XbpsTester;

#[derive(Parser)]
#[command(name = "rustos-integration-tests")]
#[command(about = "RUSTOS Integration Test Framework")]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    #[arg(short, long, default_value = "info")]
    log_level: String,

    #[arg(long, default_value = "/tmp/rustos-test-results")]
    output_dir: PathBuf,

    #[arg(long)]
    iso_path: Option<PathBuf>,

    #[arg(long, default_value = "true")]
    kvm: bool,

    #[arg(long, default_value = "2048")]
    memory_mb: usize,

    #[arg(long, default_value = "2")]
    cpus: usize,

    #[arg(long, default_value = "120")]
    boot_timeout_secs: u64,

    #[arg(long, default_value = "300")]
    test_timeout_secs: u64,
}

#[derive(Subcommand)]
enum Commands {
    /// Run all integration tests
    All {
        #[arg(long, default_value = "false")]
        parallel: bool,
    },
    /// Run QEMU boot tests only
    Boot,
    /// Run XBPS package manager tests
    Xbps,
    /// Run desktop environment tests
    Desktop,
    /// Run network connectivity tests
    Network,
    /// Run persistence tests
    Persistence,
    /// List available tests
    List,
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
        error!("ISO not found at: {}", iso_path.display());
        std::process::exit(1);
    }

    let ctx = TestContext {
        iso_path,
        output_dir: cli.output_dir,
        kvm: cli.kvm,
        memory_mb: cli.memory_mb,
        cpus: cli.cpus,
        boot_timeout: std::time::Duration::from_secs(cli.boot_timeout_secs),
        test_timeout: std::time::Duration::from_secs(cli.test_timeout_secs),
        qemu_config: QemuConfig {
            kvm: cli.kvm,
            memory_mb: cli.memory_mb,
            cpus: cli.cpus,
            ..Default::default()
        },
    };

    std::fs::create_dir_all(&ctx.output_dir)?;

    let mut all_results = Vec::new();
    let start_time = Instant::now();

    match cli.command {
        Commands::All { parallel } => {
            info!("Running all integration tests (parallel: {})", parallel);
            all_results.extend(run_boot_tests(&ctx).await?);
            all_results.extend(run_xbps_tests(&ctx).await?);
            all_results.extend(run_desktop_tests(&ctx).await?);
            all_results.extend(run_network_tests(&ctx).await?);
            all_results.extend(run_persistence_tests(&ctx).await?);
        }
        Commands::Boot => {
            info!("Running boot tests only");
            all_results.extend(run_boot_tests(&ctx).await?);
        }
        Commands::Xbps => {
            info!("Running XBPS tests only");
            all_results.extend(run_xbps_tests(&ctx).await?);
        }
        Commands::Desktop => {
            info!("Running desktop tests only");
            all_results.extend(run_desktop_tests(&ctx).await?);
        }
        Commands::Network => {
            info!("Running network tests only");
            all_results.extend(run_network_tests(&ctx).await?);
        }
        Commands::Persistence => {
            info!("Running persistence tests only");
            all_results.extend(run_persistence_tests(&ctx).await?);
        }
        Commands::List => {
            list_tests();
            return Ok(());
        }
    }

    let total_duration = start_time.elapsed();
    generate_junit_report(&ctx.output_dir, &all_results, total_duration)?;
    print_summary(&all_results, total_duration);

    let failed = all_results.iter().filter(|r| !r.passed).count();
    if failed > 0 {
        std::process::exit(1);
    }

    Ok(())
}

async fn run_boot_tests(ctx: &TestContext) -> Result<Vec<TestResult>> {
    let mut results = Vec::new();
    let tester = BootTester::new(ctx.clone());

    info!("=== Running Boot Tests ===");

    results.push(tester.test_qemu_boots().await);
    results.push(tester.test_runit_stage1().await);
    results.push(tester.test_services_start().await);
    results.push(tester.test_login_prompt().await);

    Ok(results)
}

async fn run_xbps_tests(ctx: &TestContext) -> Result<Vec<TestResult>> {
    let mut results = Vec::new();
    let tester = XbpsTester::new(ctx.clone());

    info!("=== Running XBPS Tests ===");

    results.push(tester.test_xbps_sync().await);
    results.push(tester.test_xbps_install().await);
    results.push(tester.test_xbps_remove().await);
    results.push(tester.test_xbps_query().await);
    results.push(tester.test_xbps_pkgdb_check().await);
    results.push(tester.test_xbps_reconfigure().await);

    Ok(results)
}

async fn run_desktop_tests(ctx: &TestContext) -> Result<Vec<TestResult>> {
    let mut results = Vec::new();
    let tester = DesktopTester::new(ctx.clone());

    info!("=== Running Desktop Tests ===");

    results.push(tester.test_niri_starts().await);
    results.push(tester.test_waybar_renders().await);
    results.push(tester.test_foot_opens().await);
    results.push(tester.test_yamiwall_displays().await);
    results.push(tester.test_waybar_audio_visualizer().await);
    results.push(tester.test_foot_transparency().await);
    results.push(tester.test_keyboard_shortcuts().await);
    results.push(tester.test_workspace_switching().await);
    results.push(tester.test_window_management().await);

    Ok(results)
}

async fn run_network_tests(ctx: &TestContext) -> Result<Vec<TestResult>> {
    let mut results = Vec::new();
    let tester = NetworkTester::new(ctx.clone());

    info!("=== Running Network Tests ===");

    results.push(tester.test_dhcpcd_gets_ip().await);
    results.push(tester.test_dns_resolution().await);
    results.push(tester.test_http_fetch().await);

    Ok(results)
}

async fn run_persistence_tests(ctx: &TestContext) -> Result<Vec<TestResult>> {
    let mut results = Vec::new();
    let tester = XbpsTester::new(ctx.clone());

    info!("=== Running Persistence Tests ===");

    results.push(tester.test_package_persists_after_reboot().await);
    results.push(tester.test_config_persists_after_reboot().await);

    Ok(results)
}

fn list_tests() {
    println!("Available test suites:");
    println!("  boot        - QEMU boot verification tests");
    println!("  xbps        - XBPS package manager tests");
    println!("  desktop     - Desktop environment tests (niri, waybar, foot, yamiwall)");
    println!("  network     - Network connectivity tests");
    println!("  persistence - Persistence across reboot tests");
    println!("  all         - Run all test suites");
}

fn init_logging(level: &str) {
    use tracing_subscriber::{fmt, EnvFilter};

    let filter = EnvFilter::try_from_default_env()
        .or_else(|_| EnvFilter::try_new(level))
        .unwrap();

    fmt()
        .with_env_filter(filter)
        .with_target(false)
        .with_thread_ids(false)
        .with_file(false)
        .with_line_number(false)
        .init();
}

fn generate_junit_report(
    output_dir: &PathBuf,
    results: &[TestResult],
    total_duration: std::time::Duration,
) -> Result<()> {
    use std::io::Write;
    use std::fs::File;

    let output_path = output_dir.join("junit-results.xml");
    let mut file = File::create(&output_path)?;

    writeln!(file, r#"<?xml version="1.0" encoding="UTF-8"?>"#)?;
    writeln!(file, r#"<testsuites name="RUSTOS Integration Tests" time="{:.3}">"#, total_duration.as_secs_f64())?;
    writeln!(file, r#"  <testsuite name="integration" tests="{}" failures="{}" time="{:.3}">"#,
        results.len(),
        results.iter().filter(|r| !r.passed).count(),
        total_duration.as_secs_f64()
    )?;

    for result in results {
        writeln!(file, r#"    <testcase name="{}" time="{:.3}">"#, 
            escape_xml(&result.name), result.duration.as_secs_f64())?;
        
        if !result.passed {
            let msg = escape_xml(result.message.as_deref().unwrap_or("Test failed"));
            writeln!(file, r#"      <failure message="{}">{}"</failure>"#, msg, msg)?;
        }
        
        for log in &result.logs {
            writeln!(file, r#"      <system-out>{}</system-out>"#, escape_xml(log))?;
        }
        
        writeln!(file, r#"    </testcase>"#)?;
    }

    writeln!(file, r#"  </testsuite>"#)?;
    writeln!(file, r#"</testsuites>"#)?;

    info!("JUnit report written to: {}", output_path.display());

    Ok(())
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
     .replace('<', "&lt;")
     .replace('>', "&gt;")
     .replace('"', "&quot;")
     .replace('\'', "&apos;")
}

fn print_summary(results: &[TestResult], total_duration: std::time::Duration) {
    let passed = results.iter().filter(|r| r.passed).count();
    let failed = results.iter().filter(|r| !r.passed).count();

    println!("\n=== Test Summary ===");
    println!("Total:  {}", results.len());
    println!("Passed: {}", passed);
    println!("Failed: {}", failed);
    println!("Duration: {:.2}s", total_duration.as_secs_f64());
    println!();

    for result in results {
        let status = if result.passed { "✓ PASS" } else { "✗ FAIL" };
        println!("  {} {} ({:.2}s)", status, result.name, result.duration.as_secs_f64());
        if let Some(msg) = &result.message {
            println!("    └─ {}", msg);
        }
    }
}