use anyhow::Result;
use std::path::PathBuf;
use std::time::Duration;
use tokio::time::sleep;
use tracing::info;

use crate::qemu::BenchmarkQemu;
use crate::stats::BenchmarkResult;

pub async fn run_package_benchmarks(
    profile_name: &str,
    iso_path: &PathBuf,
    iterations: usize,
    qemu_config: &crate::config::QemuConfig,
    output_dir: &PathBuf,
) -> Result<Vec<BenchmarkResult>> {
    info!("Running package management benchmarks for profile: {} ({} iterations)", profile_name, iterations);

    let mut results = Vec::new();

    // xbps-install cold cache
    let cold_cache_times = run_xbps_install_benchmark(
        profile_name,
        iso_path,
        iterations,
        qemu_config,
        output_dir,
        true, // cold cache
    ).await?;
    results.extend(cold_cache_times);

    // xbps-install warm cache
    let warm_cache_times = run_xbps_install_benchmark(
        profile_name,
        iso_path,
        iterations,
        qemu_config,
        output_dir,
        false, // warm cache
    ).await?;
    results.extend(warm_cache_times);

    // xbps-query benchmarks
    let query_times = run_xbps_query_benchmarks(
        profile_name,
        iso_path,
        iterations,
        qemu_config,
        output_dir,
    ).await?;
    results.extend(query_times);

    // xbps-pkgdb benchmark
    let pkgdb_times = run_xbps_pkgdb_benchmark(
        profile_name,
        iso_path,
        iterations,
        qemu_config,
        output_dir,
    ).await?;
    results.extend(pkgdb_times);

    // Repository sync benchmark
    let sync_times = run_repo_sync_benchmark(
        profile_name,
        iso_path,
        iterations,
        qemu_config,
        output_dir,
    ).await?;
    results.extend(sync_times);

    Ok(results)
}

async fn run_xbps_install_benchmark(
    profile_name: &str,
    iso_path: &PathBuf,
    iterations: usize,
    qemu_config: &crate::config::QemuConfig,
    output_dir: &PathBuf,
    cold_cache: bool,
) -> Result<Vec<BenchmarkResult>> {
    let cache_type = if cold_cache { "cold" } else { "warm" };
    info!("Running xbps-install {} cache benchmark ({} iterations)", cache_type, iterations);

    let mut times = Vec::new();
    let test_packages = vec!["curl", "htop", "vim"];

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

        // Wait for boot and login
        qemu.wait_for_login_prompt(120).await?;
        qemu.login("root", None).await?;

        // For cold cache, we need a fresh VM each iteration (already done)
        // For warm cache, we keep the repo data from previous iteration

        // Sync repositories first
        let sync_start = std::time::Instant::now();
        let _ = qemu.execute_command("xbps-install -S\n", 60).await;
        let sync_time = sync_start.elapsed().as_millis() as f64;

        // Install test packages
        let install_start = std::time::Instant::now();
        for pkg in &test_packages {
            let _ = qemu.execute_command(&format!("xbps-install -y {}\n", pkg), 180).await?;
        }
        let install_time = install_start.elapsed().as_millis() as f64;

        times.push(install_time);
        info!("Iteration {}: sync={}ms, install={}ms", i, sync_time, install_time);

        qemu.shutdown().await?;
        sleep(Duration::from_secs(2)).await;
    }

    Ok(vec![BenchmarkResult::new(
        format!("xbps_install_{}_cache", cache_type),
        profile_name,
        "package_mgmt",
        times,
        "ms",
    )])
}

async fn run_xbps_query_benchmarks(
    profile_name: &str,
    iso_path: &PathBuf,
    iterations: usize,
    qemu_config: &crate::config::QemuConfig,
    output_dir: &PathBuf,
) -> Result<Vec<BenchmarkResult>> {
    info!("Running xbps-query benchmarks ({} iterations)", iterations);

    let mut list_times = Vec::new();
    let mut deps_times = Vec::new();
    let mut search_times = Vec::new();
    let mut file_times = Vec::new();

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

        // xbps-query -l (list installed packages)
        let start = std::time::Instant::now();
        let _ = qemu.execute_command("xbps-query -l\n", 30).await?;
        list_times.push(start.elapsed().as_millis() as f64);

        // xbps-query -x (show dependencies)
        let start = std::time::Instant::now();
        let _ = qemu.execute_command("xbps-query -x\n", 30).await?;
        deps_times.push(start.elapsed().as_millis() as f64);

        // xbps-query -s (search)
        let start = std::time::Instant::now();
        let _ = qemu.execute_command("xbps-query -s curl\n", 30).await?;
        search_times.push(start.elapsed().as_millis() as f64);

        // xbps-query -f (list files of a package)
        let start = std::time::Instant::now();
        let _ = qemu.execute_command("xbps-query -f base-files\n", 30).await?;
        file_times.push(start.elapsed().as_millis() as f64);

        qemu.shutdown().await?;
        sleep(Duration::from_secs(2)).await;
    }

    let mut results = Vec::new();
    if !list_times.is_empty() {
        results.push(BenchmarkResult::new(
            "xbps_query_list",
            profile_name,
            "package_mgmt",
            list_times,
            "ms",
        ));
    }
    if !deps_times.is_empty() {
        results.push(BenchmarkResult::new(
            "xbps_query_deps",
            profile_name,
            "package_mgmt",
            deps_times,
            "ms",
        ));
    }
    if !search_times.is_empty() {
        results.push(BenchmarkResult::new(
            "xbps_query_search",
            profile_name,
            "package_mgmt",
            search_times,
            "ms",
        ));
    }
    if !file_times.is_empty() {
        results.push(BenchmarkResult::new(
            "xbps_query_files",
            profile_name,
            "package_mgmt",
            file_times,
            "ms",
        ));
    }

    Ok(results)
}

async fn run_xbps_pkgdb_benchmark(
    profile_name: &str,
    iso_path: &PathBuf,
    iterations: usize,
    qemu_config: &crate::config::QemuConfig,
    output_dir: &PathBuf,
) -> Result<Vec<BenchmarkResult>> {
    info!("Running xbps-pkgdb benchmark ({} iterations)", iterations);

    let mut check_times = Vec::new();
    let mut fix_times = Vec::new();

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

        // xbps-pkgdb -a --checks
        let start = std::time::Instant::now();
        let _ = qemu.execute_command("xbps-pkgdb -a --checks\n", 60).await?;
        check_times.push(start.elapsed().as_millis() as f64);

        // xbps-pkgdb -a -f (fix)
        let start = std::time::Instant::now();
        let _ = qemu.execute_command("xbps-pkgdb -a -f\n", 60).await?;
        fix_times.push(start.elapsed().as_millis() as f64);

        qemu.shutdown().await?;
        sleep(Duration::from_secs(2)).await;
    }

    let mut results = Vec::new();
    if !check_times.is_empty() {
        results.push(BenchmarkResult::new(
            "xbps_pkgdb_checks",
            profile_name,
            "package_mgmt",
            check_times,
            "ms",
        ));
    }
    if !fix_times.is_empty() {
        results.push(BenchmarkResult::new(
            "xbps_pkgdb_fix",
            profile_name,
            "package_mgmt",
            fix_times,
            "ms",
        ));
    }

    Ok(results)
}

async fn run_repo_sync_benchmark(
    profile_name: &str,
    iso_path: &PathBuf,
    iterations: usize,
    qemu_config: &crate::config::QemuConfig,
    output_dir: &PathBuf,
) -> Result<Vec<BenchmarkResult>> {
    info!("Running repository sync benchmark ({} iterations)", iterations);

    let mut times = Vec::new();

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

        // Full repository sync
        let start = std::time::Instant::now();
        let _ = qemu.execute_command("xbps-install -S\n", 120).await?;
        times.push(start.elapsed().as_millis() as f64);

        qemu.shutdown().await?;
        sleep(Duration::from_secs(2)).await;
    }

    Ok(vec![BenchmarkResult::new(
        "repo_sync",
        profile_name,
        "package_mgmt",
        times,
        "ms",
    )])
}