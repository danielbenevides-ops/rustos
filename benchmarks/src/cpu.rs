use anyhow::Result;
use std::path::PathBuf;
use std::time::Duration;
use tokio::time::sleep;
use tracing::info;

use crate::qemu::BenchmarkQemu;
use crate::stats::BenchmarkResult;

pub async fn run_cpu_benchmarks(
    profile_name: &str,
    iso_path: &PathBuf,
    iterations: usize,
    qemu_config: &crate::config::QemuConfig,
    output_dir: &PathBuf,
) -> Result<Vec<BenchmarkResult>> {
    info!("Running CPU benchmarks for profile: {} ({} iterations)", profile_name, iterations);

    let mut build_times = Vec::new();
    let mut compression_ratios = Vec::new();
    let mut compression_times = Vec::new();
    let mut decompression_times = Vec::new();
    let mut sha256_times = Vec::new();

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

        // Build time benchmark - compile a small Rust program
        let build_start = std::time::Instant::now();
        let build_script = r#"
cat > /tmp/hello.rs << 'EOF'
fn main() {
    let n = 1000000;
    let mut sum = 0u64;
    for i in 1..=n {
        sum += i * i;
    }
    println!("Sum: {}", sum);
}
EOF
rustc -O /tmp/hello.rs -o /tmp/hello && /tmp/hello
"#;
        let _ = qemu.execute_command(build_script, 180).await?;
        build_times.push(build_start.elapsed().as_millis() as f64);

        // Compression benchmark using zstd
        let test_data = "/var/log/messages";
        if let Ok(output) = qemu.execute_command(&format!("ls -la {}\n", test_data), 5).await {
            if !output.trim().is_empty() {
                // Compression
                let comp_start = std::time::Instant::now();
                let _ = qemu.execute_command(&format!("zstd -19 -T{} {} -o /tmp/test.zst\n", qemu_config.cpus, test_data), 120).await?;
                compression_times.push(comp_start.elapsed().as_millis() as f64);

                // Get compressed size
                let output = qemu.execute_command("ls -la /tmp/test.zst\n", 5).await?;
                if let Some(compressed_size) = parse_file_size(&output) {
                    let original_size = std::fs::metadata(test_data).map(|m| m.len()).unwrap_or(0);
                    if original_size > 0 {
                        compression_ratios.push(original_size as f64 / compressed_size as f64);
                    }
                }

                // Decompression
                let decomp_start = std::time::Instant::now();
                let _ = qemu.execute_command("zstd -d /tmp/test.zst -o /tmp/test_decomp\n", 60).await?;
                decompression_times.push(decomp_start.elapsed().as_millis() as f64);
            }
        }

        // SHA256 benchmark
        let sha_start = std::time::Instant::now();
        let _ = qemu.execute_command("sha256sum /usr/bin/bash\n", 30).await?;
        sha256_times.push(sha_start.elapsed().as_millis() as f64);

        // sysbench CPU benchmark if available
        let _ = qemu.execute_command("which sysbench\n", 5).await?;
        let sb_start = std::time::Instant::now();
        let _ = qemu.execute_command("sysbench cpu --cpu-max-prime=20000 --threads=4 run\n", 120).await?;
        let _ = sb_start.elapsed().as_millis() as f64;

        qemu.shutdown().await?;
        sleep(Duration::from_secs(2)).await;
    }

    let mut results = Vec::new();

    if !build_times.is_empty() {
        results.push(BenchmarkResult::new(
            "cpu_build_time",
            profile_name,
            "cpu",
            build_times,
            "ms",
        ));
    }

    if !compression_ratios.is_empty() {
        results.push(BenchmarkResult::new(
            "cpu_compression_ratio",
            profile_name,
            "cpu",
            compression_ratios,
            "ratio",
        ));
    }

    if !compression_times.is_empty() {
        results.push(BenchmarkResult::new(
            "cpu_compression_time",
            profile_name,
            "cpu",
            compression_times,
            "ms",
        ));
    }

    if !decompression_times.is_empty() {
        results.push(BenchmarkResult::new(
            "cpu_decompression_time",
            profile_name,
            "cpu",
            decompression_times,
            "ms",
        ));
    }

    if !sha256_times.is_empty() {
        results.push(BenchmarkResult::new(
            "cpu_sha256_time",
            profile_name,
            "cpu",
            sha256_times,
            "ms",
        ));
    }

    Ok(results)
}

fn parse_file_size(output: &str) -> Option<u64> {
    // Parse output like: -rw-r--r-- 1 root root 123456 Dec 31 12:00 /tmp/test.zst
    for line in output.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 5 {
            if let Ok(size) = parts[4].parse::<u64>() {
                return Some(size);
            }
        }
    }
    None
}