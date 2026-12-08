use anyhow::Result;
use plotters::prelude::*;
use std::collections::HashMap;
use std::path::PathBuf;
use tracing::info;

use crate::stats::{BenchmarkResult, BenchmarkSuite};

pub fn generate_markdown_report(suite: &BenchmarkSuite, output_dir: &PathBuf) -> Result<PathBuf> {
    let report_path = output_dir.join("benchmark_report.md");
    let mut md = String::new();

    md.push_str(&format!("# RUSTOS Performance Benchmark Report\n\n"));
    md.push_str(&format!("**Generated:** {}\n", chrono::Utc::now().format("%Y-%m-%d %H:%M:%S UTC")));
    md.push_str(&format!("**Total Benchmarks:** {}\n", suite.summary.total_benchmarks));
    md.push_str(&format!("**Total Iterations:** {}\n", suite.summary.total_iterations));
    md.push_str(&format!("**Profiles Tested:** {}\n", suite.summary.profiles_tested.join(", ")));
    md.push_str(&format!("**Categories Tested:** {}\n\n", suite.summary.categories_tested.join(", ")));

    // Summary table
    md.push_str("## Summary\n\n");
    md.push_str("| Benchmark | Profile | Category | Mean | Median | Min | Max | StdDev | Unit |\n");
    md.push_str("|-----------|---------|----------|------|--------|-----|-----|--------|------|\n");

    for result in &suite.results {
        md.push_str(&format!(
            "| {} | {} | {} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {} |\n",
            result.name,
            result.profile,
            result.category,
            result.mean,
            result.median,
            result.min,
            result.max,
            result.std_dev,
            result.unit
        ));
    }

    md.push_str("\n");

    // Detailed results by category
    for category in &suite.summary.categories_tested {
        md.push_str(&format!("## {} Results\n\n", category.to_uppercase()));
        
        let cat_results = suite.get_results_by_category(category);
        if cat_results.is_empty() {
            md.push_str("*No results for this category*\n\n");
            continue;
        }

        for profile in &suite.summary.profiles_tested {
            let profile_results: Vec<_> = cat_results.iter().filter(|r| r.profile == profile.as_str()).collect();
            if profile_results.is_empty() {
                continue;
            }

            md.push_str(&format!("### Profile: {}\n\n", profile));
            md.push_str("| Benchmark | Iterations | Mean | Median | Min | Max | StdDev | Unit |\n");
            md.push_str("|-----------|------------|------|--------|-----|-----|--------|------|\n");

            for result in profile_results {
                md.push_str(&format!(
                    "| {} | {} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {} |\n",
                    result.name,
                    result.iterations,
                    result.mean,
                    result.median,
                    result.min,
                    result.max,
                    result.std_dev,
                    result.unit
                ));
            }
            md.push_str("\n");
        }
    }

    // Analysis and recommendations
    md.push_str("## Analysis\n\n");
    md.push_str(generate_analysis(suite).as_str());

    std::fs::write(&report_path, md)?;
    info!("Markdown report written to {}", report_path.display());

    Ok(report_path)
}

fn generate_analysis(suite: &BenchmarkSuite) -> String {
    let mut analysis = String::new();

    // Boot time analysis
    let boot_results: Vec<_> = suite.results.iter().filter(|r| r.category == "boot_time").collect();
    if !boot_results.is_empty() {
        analysis.push_str("### Boot Time Analysis\n\n");
        
        for profile in &suite.summary.profiles_tested {
            let profile_boots: Vec<_> = boot_results.iter().filter(|r| r.profile == profile.as_str()).collect();
            if profile_boots.is_empty() { continue; }
            
            let total_boot = profile_boots.iter().find(|r| r.name == "boot_total");
            if let Some(t) = total_boot {
                analysis.push_str(&format!("- **{}**: Total boot time: {:.2} ms (mean), {:.2} ms (median)\n", profile, t.mean, t.median));
            }
        }
        analysis.push_str("\n");
    }

    // Package management analysis
    let pkg_results: Vec<_> = suite.results.iter().filter(|r| r.category == "package_mgmt").collect();
    if !pkg_results.is_empty() {
        analysis.push_str("### Package Management Analysis\n\n");
        
        for profile in &suite.summary.profiles_tested {
            let cold = pkg_results.iter().find(|r| r.profile == profile.as_str() && r.name == "xbps_install_cold_cache");
            let warm = pkg_results.iter().find(|r| r.profile == profile.as_str() && r.name == "xbps_install_warm_cache");
            
            if let (Some(c), Some(w)) = (cold, warm) {
                let speedup = if w.mean > 0.0 { c.mean / w.mean } else { 0.0 };
                analysis.push_str(&format!("- **{}**: Cold cache: {:.2} ms, Warm cache: {:.2} ms (speedup: {:.2}x)\n", profile, c.mean, w.mean, speedup));
            }
        }
        analysis.push_str("\n");
    }

    // Memory analysis
    let mem_results: Vec<_> = suite.results.iter().filter(|r| r.category == "memory_usage").collect();
    if !mem_results.is_empty() {
        analysis.push_str("### Memory Usage Analysis\n\n");
        
        for profile in &suite.summary.profiles_tested {
            let base = mem_results.iter().find(|r| r.profile == profile.as_str() && r.name == "memory_base");
            let desktop = mem_results.iter().find(|r| r.profile == profile.as_str() && r.name == "memory_desktop");
            
            if let Some(b) = base {
                analysis.push_str(&format!("- **{}**: Base system memory: {:.2} MB\n", profile, b.mean));
            }
            if let Some(d) = desktop {
                analysis.push_str(&format!("- **{}**: Desktop memory: {:.2} MB\n", profile, d.mean));
            }
        }
        analysis.push_str("\n");
    }

    // Disk I/O analysis
    let disk_results: Vec<_> = suite.results.iter().filter(|r| r.category == "disk_io").collect();
    if !disk_results.is_empty() {
        analysis.push_str("### Disk I/O Analysis\n\n");
        
        for profile in &suite.summary.profiles_tested {
            let iso = disk_results.iter().find(|r| r.profile == profile.as_str() && r.name == "disk_iso_size");
            let install = disk_results.iter().find(|r| r.profile == profile.as_str() && r.name == "disk_install_rate");
            let write = disk_results.iter().find(|r| r.profile == profile.as_str() && r.name == "disk_seq_write");
            let read = disk_results.iter().find(|r| r.profile == profile.as_str() && r.name == "disk_seq_read");
            
            if let Some(i) = iso {
                analysis.push_str(&format!("- **{}**: ISO size: {:.2} MB\n", profile, i.mean));
            }
            if let Some(i) = install {
                analysis.push_str(&format!("- **{}**: Install rate: {:.2} pkgs/sec\n", profile, i.mean));
            }
            if let Some(w) = write {
                let mbps = 500.0 / (w.mean / 1000.0); // 500 MB written
                analysis.push_str(&format!("- **{}**: Sequential write: {:.2} MB/s\n", profile, mbps));
            }
            if let Some(r) = read {
                let mbps = 500.0 / (r.mean / 1000.0); // 500 MB read
                analysis.push_str(&format!("- **{}**: Sequential read: {:.2} MB/s\n", profile, mbps));
            }
        }
        analysis.push_str("\n");
    }

    analysis.push_str("## Recommendations\n\n");
    analysis.push_str("1. **Boot Time**: Consider parallelizing service startup in runit\n");
    analysis.push_str("2. **Package Management**: Enable xbps repository caching for faster installs\n");
    analysis.push_str("3. **Memory**: Review service memory footprint; consider disabling unused services\n");
    analysis.push_str("4. **Disk I/O**: Use faster storage for package cache; consider zstd compression for squashfs\n\n");

    analysis
}

pub fn generate_charts(suite: &BenchmarkSuite, output_dir: &PathBuf) -> Result<()> {
    let charts_dir = output_dir.join("charts");
    std::fs::create_dir_all(&charts_dir)?;

    // Generate comparison chart across profiles for each benchmark
    for category in &suite.summary.categories_tested {
        let cat_results: Vec<_> = suite.results.iter().filter(|r| r.category == *category).collect();
        
        // Group by benchmark name
        let mut by_name: HashMap<String, Vec<&BenchmarkResult>> = HashMap::new();
        for r in cat_results {
            by_name.entry(r.name.clone()).or_default().push(r);
        }

        for (name, results) in by_name {
            if results.len() < 2 { continue; } // Need at least 2 profiles to compare
            
            let chart_path = charts_dir.join(format!("{}_{}.svg", category, name.replace('/', "_")));
            generate_comparison_chart(&name, &results, &chart_path)?;
        }
    }

    // Generate per-profile detailed charts
    for profile in &suite.summary.profiles_tested {
        let profile_results = suite.get_results_by_profile(profile);
        if profile_results.is_empty() { continue; }

        let chart_path = charts_dir.join(format!("profile_{}.svg", profile));
        generate_profile_chart(profile, &profile_results, &chart_path)?;
    }

    Ok(())
}

fn generate_comparison_chart(
    name: &str,
    results: &[&BenchmarkResult],
    output_path: &PathBuf,
) -> Result<()> {
    let root = SVGBackend::new(output_path, (800, 400)).into_drawing_area();
    root.fill(&WHITE)?;

    let profiles: Vec<String> = results.iter().map(|r| r.profile.clone()).collect();
    let means: Vec<f64> = results.iter().map(|r| r.mean).collect();
    let std_devs: Vec<f64> = results.iter().map(|r| r.std_dev).collect();

    let max_val = means.iter().zip(std_devs.iter()).map(|(m, s)| m + s).fold(0.0f64, f64::max);
    let min_val = means.iter().zip(std_devs.iter()).map(|(m, s)| (m - s).max(0.0)).fold(f64::INFINITY, f64::min);

    // Use f64 range for x-axis (0..n as f64)
    let x_range = 0.0..profiles.len() as f64;
    
    let mut chart = ChartBuilder::on(&root)
        .caption(format!("{} - Profile Comparison", name), ("sans-serif", 24))
        .margin(20)
        .x_label_area_size(40)
        .y_label_area_size(60)
        .build_cartesian_2d(
            x_range,
            (min_val * 0.9)..(max_val * 1.1)
        )?;

    chart.configure_mesh()
        .x_labels(profiles.len())
        .x_label_formatter(&|x: &f64| {
            let idx = *x as usize;
            profiles.get(idx).cloned().unwrap_or_default()
        })
        .y_desc(&format!("Time ({})", results[0].unit))
        .draw()?;

    chart.draw_series(
        std::iter::zip(0..profiles.len(), means.iter().zip(std_devs.iter()))
            .map(|(i, (mean, std))| {
                let x = i as f64;
                let y = *mean;
                let err = *std;
                Rectangle::new([(x - 0.3, y - err), (x + 0.3, y + err)], BLUE.mix(0.3))
            })
    )?;

    chart.draw_series(
        std::iter::zip(0..profiles.len(), means.iter())
            .map(|(i, mean)| {
                Circle::new((i as f64, *mean), 5, RED.filled())
            })
    )?;

    root.present()?;
    Ok(())
}

fn generate_profile_chart(
    profile: &str,
    results: &[&BenchmarkResult],
    output_path: &PathBuf,
) -> Result<()> {
    let root = SVGBackend::new(output_path, (1000, 600)).into_drawing_area();
    root.fill(&WHITE)?;

    let names: Vec<String> = results.iter().map(|r| r.name.clone()).collect();
    let means: Vec<f64> = results.iter().map(|r| r.mean).collect();
    let std_devs: Vec<f64> = results.iter().map(|r| r.std_dev).collect();

    let max_val = means.iter().zip(std_devs.iter()).map(|(m, s)| m + s).fold(0.0f64, f64::max);
    let min_val = means.iter().zip(std_devs.iter()).map(|(m, s)| (m - s).max(0.0)).fold(f64::INFINITY, f64::min);

    // Use f64 range for x-axis (0..n as f64)
    let x_range = 0.0..names.len() as f64;
    
    let mut chart = ChartBuilder::on(&root)
        .caption(format!("Profile: {} - All Benchmarks", profile), ("sans-serif", 24))
        .margin(20)
        .x_label_area_size(40)
        .y_label_area_size(80)
        .build_cartesian_2d(
            x_range,
            (min_val * 0.9)..(max_val * 1.1)
        )?;

    chart.configure_mesh()
        .x_labels(names.len())
        .x_label_formatter(&|x: &f64| {
            let idx = *x as usize;
            names.get(idx).map(|s| {
                if s.len() > 20 { format!("{}...", &s[..20]) } else { s.clone() }
            }).unwrap_or_default()
        })
        .y_desc("Time (ms)")
        .draw()?;

    chart.draw_series(
        std::iter::zip(0..names.len(), means.iter().zip(std_devs.iter()))
            .map(|(i, (mean, std))| {
                let x = i as f64;
                let y = *mean;
                let err = *std;
                Rectangle::new([(x - 0.3, y - err), (x + 0.3, y + err)], BLUE.mix(0.3))
            })
    )?;

    chart.draw_series(
        std::iter::zip(0..names.len(), means.iter())
            .map(|(i, mean)| {
                Circle::new((i as f64, *mean), 5, RED.filled())
            })
    )?;

    root.present()?;
    Ok(())
}

pub fn save_json_results(suite: &BenchmarkSuite, output_dir: &PathBuf) -> Result<PathBuf> {
    let json_path = output_dir.join(format!("benchmarks_{}.json", chrono::Utc::now().format("%Y%m%d_%H%M%S")));
    let json = serde_json::to_string_pretty(suite)?;
    std::fs::write(&json_path, json)?;
    info!("JSON results written to {}", json_path.display());
    Ok(json_path)
}

pub fn save_csv_results(suite: &BenchmarkSuite, output_dir: &PathBuf) -> Result<PathBuf> {
    let csv_path = output_dir.join("benchmarks.csv");
    let mut writer = csv::Writer::from_path(&csv_path)?;
    
    for result in &suite.results {
        writer.serialize(result)?;
    }
    
    writer.flush()?;
    info!("CSV results written to {}", csv_path.display());
    Ok(csv_path)
}