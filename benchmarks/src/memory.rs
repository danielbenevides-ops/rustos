use anyhow::Result;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;
use tokio::time::sleep;
use tracing::info;

use crate::qemu::BenchmarkQemu;
use crate::stats::BenchmarkResult;

pub async fn run_memory_benchmarks(
    profile_name: &str,
    iso_path: &PathBuf,
    iterations: usize,
    qemu_config: &crate::config::QemuConfig,
    output_dir: &PathBuf,
) -> Result<Vec<BenchmarkResult>> {
    info!("Running memory usage benchmarks for profile: {} ({} iterations)", profile_name, iterations);

    let mut base_memory = Vec::new();
    let mut service_memory: HashMap<String, Vec<f64>> = HashMap::new();
    let mut desktop_memory = Vec::new();

    // Determine which services to measure based on profile
    let services = match profile_name {
        "test-minimal" => vec!["runit", "udevd", "dhcpcd"],
        "base" => vec!["runit", "udevd", "dhcpcd", "sshd"],
        "desktop" => vec!["runit", "udevd", "dhcpcd", "sshd", "dbus", "seatd", "pipewire", "wireplumber", "NetworkManager", "elogind", "niri", "waybar", "foot"],
        _ => vec!["runit", "udevd", "dhcpcd"],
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

        qemu.wait_for_login_prompt(120).await?;
        qemu.login("root", None).await?;

        // Wait for system to stabilize
        sleep(Duration::from_secs(5)).await;

        // Collect base memory usage
        if let Ok(Some(mem)) = qemu.collect_memory_metrics().await {
            base_memory.push(mem as f64);
            info!("Base memory: {} MB", mem);
        }

        // Collect per-service memory usage
        for service in &services {
            if let Ok(mem_mb) = get_service_memory(&mut qemu, service).await {
                service_memory.entry(service.to_string()).or_default().push(mem_mb as f64);
                info!("Service {} memory: {} MB", service, mem_mb);
            }
        }

        // For desktop profile, measure desktop environment memory
        if profile_name == "desktop" {
            // Start desktop environment
            let _ = qemu.execute_command("niri &\n", 30).await?;
            let _ = qemu.execute_command("waybar &\n", 10).await?;
            let _ = qemu.execute_command("foot &\n", 10).await?;
            sleep(Duration::from_secs(10)).await;

            if let Ok(Some(mem)) = qemu.collect_memory_metrics().await {
                desktop_memory.push(mem as f64);
                info!("Desktop memory: {} MB", mem);
            }
        }

        qemu.shutdown().await?;
        sleep(Duration::from_secs(2)).await;
    }

    let mut results = Vec::new();

    if !base_memory.is_empty() {
        results.push(BenchmarkResult::new(
            "memory_base",
            profile_name,
            "memory_usage",
            base_memory,
            "MB",
        ));
    }

    for (service, times) in service_memory {
        if !times.is_empty() {
            results.push(BenchmarkResult::new(
                format!("memory_service_{}", service),
                profile_name,
                "memory_usage",
                times,
                "MB",
            ));
        }
    }

    if !desktop_memory.is_empty() {
        results.push(BenchmarkResult::new(
            "memory_desktop",
            profile_name,
            "memory_usage",
            desktop_memory,
            "MB",
        ));
    }

    Ok(results)
}

async fn get_service_memory(qemu: &mut BenchmarkQemu, service: &str) -> Result<u64> {
    // Use ps to get memory usage of a specific service
    let output = qemu.execute_command(&format!("ps -o rss= -C {}\n", service), 10).await?;
    
    // Parse RSS (resident set size) in KB, convert to MB
    for line in output.lines() {
        let line = line.trim();
        if let Ok(rss_kb) = line.parse::<u64>() {
            return Ok(rss_kb / 1024);
        }
    }

    // Alternative: use pidof + /proc/<pid>/status
    let output = qemu.execute_command(&format!("pidof {}\n", service), 5).await?;
    for line in output.lines() {
        let pid = line.trim();
        if !pid.is_empty() {
            let output = qemu.execute_command(&format!("cat /proc/{}/status | grep VmRSS\n", pid), 5).await?;
            for status_line in output.lines() {
                if status_line.starts_with("VmRSS:") {
                    let parts: Vec<&str> = status_line.split_whitespace().collect();
                    if parts.len() >= 2 {
                        if let Ok(kb) = parts[1].parse::<u64>() {
                            return Ok(kb / 1024);
                        }
                    }
                }
            }
        }
    }

    // Fallback: use systemctl status or service status
    let output = qemu.execute_command(&format!("systemctl show {} --property=MemoryCurrent\n", service), 10).await?;
    for line in output.lines() {
        if line.starts_with("MemoryCurrent=") {
            let bytes_str = line.strip_prefix("MemoryCurrent=").unwrap_or("0");
            if let Ok(bytes) = bytes_str.parse::<u64>() {
                return Ok(bytes / 1024 / 1024);
            }
        }
    }

    Ok(0)
}