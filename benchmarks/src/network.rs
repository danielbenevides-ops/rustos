use anyhow::Result;
use std::path::PathBuf;
use std::time::Duration;
use tokio::time::sleep;
use tracing::info;

use crate::qemu::BenchmarkQemu;
use crate::stats::BenchmarkResult;

pub async fn run_network_benchmarks(
    profile_name: &str,
    iso_path: &PathBuf,
    iterations: usize,
    qemu_config: &crate::config::QemuConfig,
    output_dir: &PathBuf,
) -> Result<Vec<BenchmarkResult>> {
    info!("Running network benchmarks for profile: {} ({} iterations)", profile_name, iterations);

    let mut dhcpcd_lease_times = Vec::new();
    let mut dns_resolution_times = Vec::new();
    let mut download_throughput = Vec::new();
    let mut upload_throughput = Vec::new();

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

        // Wait for dhcpcd to get lease
        let dhcp_start = std::time::Instant::now();
        let mut dhcp_detected = false;
        for _ in 0..60 {
            let output = qemu.execute_command("ip addr show\n", 5).await?;
            if output.contains("inet ") && output.contains("global") {
                dhcp_detected = true;
                break;
            }
            sleep(Duration::from_secs(1)).await;
        }
        if dhcp_detected {
            dhcpcd_lease_times.push(dhcp_start.elapsed().as_millis() as f64);
            info!("dhcpcd lease obtained in {:.2} ms", dhcp_start.elapsed().as_millis() as f64);
        }

        // DNS resolution test
        let dns_start = std::time::Instant::now();
        let _ = qemu.execute_command("resolvectl query example.com\n", 10).await?;
        dns_resolution_times.push(dns_start.elapsed().as_millis() as f64);

        // Network throughput test using iperf3 (if available) or wget/curl
        // Download test
        let dl_start = std::time::Instant::now();
        let _ = qemu.execute_command("wget -q -O /dev/null http://speedtest.tele2.net/10MB.zip\n", 60).await?;
        let dl_time = dl_start.elapsed().as_secs_f64();
        if dl_time > 0.0 {
            let mbps = (10.0 * 8.0) / dl_time; // 10 MB * 8 bits/byte / seconds
            download_throughput.push(mbps);
        }

        // Upload test (using a simple POST)
        let ul_start = std::time::Instant::now();
        let _ = qemu.execute_command("dd if=/dev/zero bs=1M count=10 | curl -s -X POST --data-binary @- http://httpbin.org/post > /dev/null\n", 60).await?;
        let ul_time = ul_start.elapsed().as_secs_f64();
        if ul_time > 0.0 {
            let mbps = (10.0 * 8.0) / ul_time;
            upload_throughput.push(mbps);
        }

        qemu.shutdown().await?;
        sleep(Duration::from_secs(2)).await;
    }

    let mut results = Vec::new();

    if !dhcpcd_lease_times.is_empty() {
        results.push(BenchmarkResult::new(
            "network_dhcpcd_lease",
            profile_name,
            "network",
            dhcpcd_lease_times,
            "ms",
        ));
    }

    if !dns_resolution_times.is_empty() {
        results.push(BenchmarkResult::new(
            "network_dns_resolution",
            profile_name,
            "network",
            dns_resolution_times,
            "ms",
        ));
    }

    if !download_throughput.is_empty() {
        results.push(BenchmarkResult::new(
            "network_download_throughput",
            profile_name,
            "network",
            download_throughput,
            "Mbps",
        ));
    }

    if !upload_throughput.is_empty() {
        results.push(BenchmarkResult::new(
            "network_upload_throughput",
            profile_name,
            "network",
            upload_throughput,
            "Mbps",
        ));
    }

    Ok(results)
}