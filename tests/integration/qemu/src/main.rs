use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use tracing::{info, warn, Level};
use tracing_subscriber::FmtSubscriber;

use rustos_qemu_controller::{BootTester, QemuConfig, TestProfile, check_kvm_available, get_host_limitation_note};

#[derive(Parser)]
#[command(name = "rustos-qemu-test")]
#[command(about = "RUSTOS QEMU Boot Testing Infrastructure")]
#[command(version = "0.1.0")]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    #[arg(short, long, global = true, default_value = "info")]
    log_level: String,

    #[arg(long, global = true)]
    output_dir: Option<PathBuf>,

    #[arg(long, global = true, default_value = "2048")]
    memory_mb: usize,

    #[arg(long, global = true, default_value = "2")]
    cpus: usize,

    #[arg(long, global = true)]
    no_kvm: bool,

    #[arg(long, global = true)]
    vnc: bool,
}

#[derive(Subcommand)]
enum Commands {
    TestMinimal {
        #[arg(short, long)]
        iso: PathBuf,
    },
    TestBase {
        #[arg(short, long)]
        iso: PathBuf,
    },
    TestDesktop {
        #[arg(short, long)]
        iso: PathBuf,
    },
    TestAll {
        #[arg(long)]
        minimal_iso: Option<PathBuf>,
        #[arg(long)]
        base_iso: Option<PathBuf>,
        #[arg(long)]
        desktop_iso: Option<PathBuf>,
    },
    CheckKvm,
    ListProfiles,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    let log_level = cli.log_level.parse::<Level>().unwrap_or(Level::INFO);
    let subscriber = FmtSubscriber::builder()
        .with_max_level(log_level)
        .finish();
    tracing::subscriber::set_global_default(subscriber).expect("setting default subscriber failed");

    println!("{}", get_host_limitation_note());

    let output_dir = cli.output_dir.unwrap_or_else(|| PathBuf::from("test-results"));
    std::fs::create_dir_all(&output_dir)?;

    let kvm_available = check_kvm_available().await;
    let use_kvm = kvm_available && !cli.no_kvm && cfg!(target_os = "linux");

    let config = QemuConfig {
        kvm: use_kvm,
        memory_mb: cli.memory_mb,
        cpus: cli.cpus,
        monitor_socket: None,
        serial_port: None,
        vnc_port: if cli.vnc { Some(5900) } else { None },
        extra_args: vec![],
        firmware: None,
        disk_image: None,
        enable_vnc: cli.vnc,
        enable_kvm: use_kvm,
    };

    info!("QEMU Config: memory={}MB, cpus={}, kvm={}, vnc={}", 
          config.memory_mb, config.cpus, config.enable_kvm, config.enable_vnc);

    match cli.command {
        Commands::CheckKvm => {
            println!("KVM Available: {}", kvm_available);
            if kvm_available {
                println!("KVM device: /dev/kvm exists");
            } else {
                println!("KVM device: /dev/kvm NOT found");
            }
            let qemu_version = rustos_qemu_controller::get_qemu_version().await?;
            println!("QEMU Version: {}", qemu_version);
        }
        Commands::ListProfiles => {
            println!("Available test profiles:");
            println!("  test-minimal - Minimal test profile (1 package)");
            println!("  base         - Base RUSTOS system (23 packages)");
            println!("  desktop      - Desktop RUSTOS with niri/waybar (49 packages)");
        }
        Commands::TestMinimal { iso } => {
            run_test(TestProfile::test_minimal(iso), config, output_dir).await?;
        }
        Commands::TestBase { iso } => {
            run_test(TestProfile::base(iso), config, output_dir).await?;
        }
        Commands::TestDesktop { iso } => {
            run_test(TestProfile::desktop(iso), config, output_dir).await?;
        }
        Commands::TestAll { minimal_iso, base_iso, desktop_iso } => {
            let mut all_results = Vec::new();

            if let Some(iso) = minimal_iso {
                if iso.exists() {
                    let result = run_test(TestProfile::test_minimal(iso), config.clone(), output_dir.join("test-minimal")).await?;
                    all_results.push(result);
                } else {
                    warn!("Minimal ISO not found: {}", iso.display());
                }
            }

            if let Some(iso) = base_iso {
                if iso.exists() {
                    let result = run_test(TestProfile::base(iso), config.clone(), output_dir.join("base")).await?;
                    all_results.push(result);
                } else {
                    warn!("Base ISO not found: {}", iso.display());
                }
            }

            if let Some(iso) = desktop_iso {
                if iso.exists() {
                    let result = run_test(TestProfile::desktop(iso), config.clone(), output_dir.join("desktop")).await?;
                    all_results.push(result);
                } else {
                    warn!("Desktop ISO not found: {}", iso.display());
                }
            }

            let combined = combine_results(all_results);
            let combined_xml = output_dir.join("junit-combined.xml");
            combined.save_junit_xml(&combined_xml)?;
            info!("Combined JUnit XML saved to: {}", combined_xml.display());
        }
    }

    Ok(())
}

async fn run_test(profile: TestProfile, config: QemuConfig, output_dir: PathBuf) -> Result<rustos_qemu_controller::TestSuiteResult> {
    info!("Starting test for profile: {}", profile.name);
    info!("ISO: {}", profile.iso_path.display());
    info!("Output directory: {}", output_dir.display());

    if !profile.iso_path.exists() {
        anyhow::bail!("ISO not found: {}", profile.iso_path.display());
    }

    let mut tester = BootTester::new(profile, config, output_dir.clone()).await?;

    let result = tester.run_all_tests().await?;

    tester.shutdown().await?;

    let junit_path = output_dir.join(format!("junit-{}.xml", result.name.replace(' ', "-").to_lowercase()));
    result.save_junit_xml(&junit_path)?;
    info!("JUnit XML saved to: {}", junit_path.display());

    let log_path = output_dir.join(format!("test-{}.log", result.name.replace(' ', "-").to_lowercase()));
    save_test_log(&result, &log_path)?;
    info!("Test log saved to: {}", log_path.display());

    println!("\n=== Test Summary ===");
    println!("Profile: {}", result.name);
    println!("Total duration: {:.2}s", result.total_duration_ms as f64 / 1000.0);
    println!("Tests passed: {}", result.passed);
    println!("Tests failed: {}", result.failed);
    println!("JUnit XML: {}", junit_path.display());

    for test in &result.tests {
        let status = if test.success { "PASS" } else { "FAIL" };
        println!("  [{}] {} ({}ms)", status, test.test_name, test.duration_ms);
    }

    if result.failed > 0 {
        anyhow::bail!("{} test(s) failed", result.failed);
    }

    Ok(result)
}

fn save_test_log(result: &rustos_qemu_controller::TestSuiteResult, path: &PathBuf) -> Result<()> {
    let mut log = String::new();
    log.push_str(&format!("Test Suite: {}\n", result.name));
    log.push_str(&format!("Timestamp: {}\n", result.timestamp));
    log.push_str(&format!("Hostname: {}\n", result.hostname));
    log.push_str(&format!("KVM Available: {}\n", result.kvm_available));
    log.push_str(&format!("QEMU Version: {}\n", result.qemu_version));
    log.push_str(&format!("Total Duration: {}ms\n", result.total_duration_ms));
    log.push_str(&format!("Passed: {}\n", result.passed));
    log.push_str(&format!("Failed: {}\n", result.failed));
    log.push_str("\n--- Test Details ---\n\n");

    for test in &result.tests {
        log.push_str(&format!("Test: {}\n", test.test_name));
        log.push_str(&format!("  Profile: {}\n", test.profile_name));
        log.push_str(&format!("  Success: {}\n", test.success));
        log.push_str(&format!("  Duration: {}ms\n", test.duration_ms));
        log.push_str(&format!("  Message: {}\n", test.message));
        if let Some(output) = &test.output {
            log.push_str(&format!("  Output:\n{}\n", output));
        }
        log.push_str("\n");
    }

    std::fs::write(path, log)?;
    Ok(())
}

fn combine_results(results: Vec<rustos_qemu_controller::TestSuiteResult>) -> rustos_qemu_controller::TestSuiteResult {
    let mut all_tests = Vec::new();
    let mut total_duration = 0u64;
    let mut total_passed = 0;
    let mut total_failed = 0;

    // Capture first result for metadata before iterating
    let first_kvm = results.first().map(|r| r.kvm_available).unwrap_or(false);
    let first_qemu_version = results.first().map(|r| r.qemu_version.clone()).unwrap_or_default();

    for suite in &results {
        all_tests.extend(suite.tests.clone());
        total_duration += suite.total_duration_ms;
        total_passed += suite.passed;
        total_failed += suite.failed;
    }

    rustos_qemu_controller::TestSuiteResult {
        name: "RUSTOS Boot Test - All Profiles".to_string(),
        timestamp: chrono::Utc::now().to_rfc3339(),
        hostname: hostname::get().unwrap_or_default().to_string_lossy().to_string(),
        kvm_available: first_kvm,
        qemu_version: first_qemu_version,
        tests: all_tests,
        total_duration_ms: total_duration,
        passed: total_passed,
        failed: total_failed,
    }
}