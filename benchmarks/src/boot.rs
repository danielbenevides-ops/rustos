use anyhow::Result;
use std::path::PathBuf;
use std::time::Duration;
use tokio::time::sleep;
use tracing::{info, warn};

use crate::qemu::BenchmarkQemu;
use crate::stats::BenchmarkResult;

#[derive(Debug, Clone)]
pub struct BootTimeResults {
    pub grub_time: Vec<f64>,
    pub kernel_time: Vec<f64>,
    pub initramfs_time: Vec<f64>,
    pub runit_stage1_time: Vec<f64>,
    pub service_times: std::collections::HashMap<String, Vec<f64>>,
    pub login_time: Vec<f64>,
    pub desktop_time: Vec<f64>,
    pub total_boot_time: Vec<f64>,
}

impl BootTimeResults {
    pub fn new() -> Self {
        Self {
            grub_time: Vec::new(),
            kernel_time: Vec::new(),
            initramfs_time: Vec::new(),
            runit_stage1_time: Vec::new(),
            service_times: std::collections::HashMap::new(),
            login_time: Vec::new(),
            desktop_time: Vec::new(),
            total_boot_time: Vec::new(),
        }
    }
}

pub async fn run_boot_time_benchmarks(
    profile_name: &str,
    iso_path: &PathBuf,
    iterations: usize,
    qemu_config: &crate::config::QemuConfig,
    output_dir: &PathBuf,
) -> Result<Vec<BenchmarkResult>> {
    info!("Running boot time benchmarks for profile: {} ({} iterations)", profile_name, iterations);

    let mut results = BootTimeResults::new();
    let services = match profile_name {
        "test-minimal" => vec!["dhcpcd", "udevd"],
        "base" => vec!["dhcpcd", "sshd", "udevd"],
        "desktop" => vec!["dhcpcd", "sshd", "udevd", "dbus", "seatd", "pipewire", "wireplumber", "NetworkManager", "elogind"],
        _ => vec!["dhcpcd", "udevd"],
    };

    for i in 1..=iterations {
        info!("Iteration {}/{}", i, iterations);

        let mut qemu = BenchmarkQemu::spawn(
            iso_path,
            qemu_config.memory_mb,
            qemu_config.cpus,
            qemu_config.kvm,
            output_dir,
            qemu_config.firmware.clone(),
        ).await?;

        let total_start = std::time::Instant::now();

        // Measure GRUB time
        match qemu.wait_for_grub(30).await {
            Ok(t) => results.grub_time.push(t.as_millis() as f64),
            Err(e) => warn!("GRUB detection failed: {}", e),
        }

        // Measure kernel time
        match qemu.wait_for_kernel(60).await {
            Ok(t) => results.kernel_time.push(t.as_millis() as f64),
            Err(e) => warn!("Kernel detection failed: {}", e),
        }

        // Measure initramfs time
        match qemu.wait_for_initramfs(60).await {
            Ok(t) => results.initramfs_time.push(t.as_millis() as f64),
            Err(e) => warn!("Initramfs detection failed: {}", e),
        }

        // Measure runit stage 1 time
        match qemu.wait_for_runit_stage1(60).await {
            Ok(t) => results.runit_stage1_time.push(t.as_millis() as f64),
            Err(e) => warn!("Runit stage 1 detection failed: {}", e),
        }

        // Measure service startup times
        for service in &services {
            match qemu.wait_for_service(service, 60).await {
                Ok(t) => results.service_times.entry(service.to_string()).or_default().push(t.as_millis() as f64),
                Err(e) => warn!("Service {} detection failed: {}", service, e),
            }
        }

        // Measure login prompt time
        match qemu.wait_for_login_prompt(120).await {
            Ok(t) => results.login_time.push(t.as_millis() as f64),
            Err(e) => warn!("Login prompt detection failed: {}", e),
        }

        // Measure desktop time (for desktop profile)
        if profile_name == "desktop" {
            match qemu.wait_for_desktop(120).await {
                Ok(t) => results.desktop_time.push(t.as_millis() as f64),
                Err(e) => warn!("Desktop detection failed: {}", e),
            }
        }

        let total_time = total_start.elapsed();
        results.total_boot_time.push(total_time.as_millis() as f64);

        qemu.shutdown().await?;
        sleep(Duration::from_secs(2)).await;
    }

    // Convert to BenchmarkResult
    let mut benchmark_results = Vec::new();

    if !results.grub_time.is_empty() {
        benchmark_results.push(BenchmarkResult::new(
            "boot_grub",
            profile_name,
            "boot_time",
            results.grub_time,
            "ms",
        ));
    }

    if !results.kernel_time.is_empty() {
        benchmark_results.push(BenchmarkResult::new(
            "boot_kernel",
            profile_name,
            "boot_time",
            results.kernel_time,
            "ms",
        ));
    }

    if !results.initramfs_time.is_empty() {
        benchmark_results.push(BenchmarkResult::new(
            "boot_initramfs",
            profile_name,
            "boot_time",
            results.initramfs_time,
            "ms",
        ));
    }

    if !results.runit_stage1_time.is_empty() {
        benchmark_results.push(BenchmarkResult::new(
            "boot_runit_stage1",
            profile_name,
            "boot_time",
            results.runit_stage1_time,
            "ms",
        ));
    }

    for (service, times) in results.service_times {
        benchmark_results.push(BenchmarkResult::new(
            format!("boot_service_{}", service),
            profile_name,
            "boot_time",
            times,
            "ms",
        ));
    }

    if !results.login_time.is_empty() {
        benchmark_results.push(BenchmarkResult::new(
            "boot_login_prompt",
            profile_name,
            "boot_time",
            results.login_time,
            "ms",
        ));
    }

    if !results.desktop_time.is_empty() {
        benchmark_results.push(BenchmarkResult::new(
            "boot_desktop",
            profile_name,
            "boot_time",
            results.desktop_time,
            "ms",
        ));
    }

    if !results.total_boot_time.is_empty() {
        benchmark_results.push(BenchmarkResult::new(
            "boot_total",
            profile_name,
            "boot_time",
            results.total_boot_time,
            "ms",
        ));
    }

    Ok(benchmark_results)
}