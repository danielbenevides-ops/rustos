use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

use crate::stats::BenchmarkSuite;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoidBaseline {
    pub profile: String,
    pub benchmarks: HashMap<String, VoidBenchmark>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoidBenchmark {
    pub name: String,
    pub mean: f64,
    pub median: f64,
    pub std_dev: f64,
    pub unit: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegressionReport {
    pub timestamp: String,
    pub profile: String,
    pub regressions: Vec<Regression>,
    pub improvements: Vec<Improvement>,
    pub within_tolerance: Vec<BenchmarkComparison>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Regression {
    pub benchmark: String,
    pub current_mean: f64,
    pub baseline_mean: f64,
    pub change_percent: f64,
    pub severity: RegressionSeverity,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Improvement {
    pub benchmark: String,
    pub current_mean: f64,
    pub baseline_mean: f64,
    pub improvement_percent: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BenchmarkComparison {
    pub benchmark: String,
    pub current_mean: f64,
    pub baseline_mean: f64,
    pub change_percent: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RegressionSeverity {
    Critical,  // > 50% regression
    Major,     // > 20% regression
    Minor,     // > 10% regression
    Tolerable, // <= 10% regression
}

impl RegressionSeverity {
    pub fn from_change(change_percent: f64) -> Self {
        if change_percent > 50.0 {
            Self::Critical
        } else if change_percent > 20.0 {
            Self::Major
        } else if change_percent > 10.0 {
            Self::Minor
        } else {
            Self::Tolerable
        }
    }
}

pub struct RegressionDetector {
    pub baselines: HashMap<String, VoidBaseline>,
    pub tolerance_percent: f64,
}

impl RegressionDetector {
    pub fn new(tolerance_percent: f64) -> Self {
        Self {
            baselines: HashMap::new(),
            tolerance_percent,
        }
    }

    pub fn load_baselines(&mut self, path: &PathBuf) -> Result<()> {
        if path.exists() {
            let content = std::fs::read_to_string(path)?;
            let baselines: HashMap<String, VoidBaseline> = serde_json::from_str(&content)?;
            self.baselines = baselines;
        }
        Ok(())
    }

    pub fn save_baselines(&self, path: &PathBuf) -> Result<()> {
        let json = serde_json::to_string_pretty(&self.baselines)?;
        std::fs::write(path, json)?;
        Ok(())
    }

    pub fn set_baseline(&mut self, profile: &str, results: &BenchmarkSuite) {
        let mut benchmarks = HashMap::new();
        for r in &results.results {
            if r.profile == profile {
                benchmarks.insert(r.name.clone(), VoidBenchmark {
                    name: r.name.clone(),
                    mean: r.mean,
                    median: r.median,
                    std_dev: r.std_dev,
                    unit: r.unit.clone(),
                });
            }
        }
        self.baselines.insert(profile.to_string(), VoidBaseline {
            profile: profile.to_string(),
            benchmarks,
        });
    }

    pub fn detect_regressions(&self, suite: &BenchmarkSuite) -> Vec<RegressionReport> {
        let mut reports = Vec::new();

        for profile in &suite.summary.profiles_tested {
            let profile_results = suite.get_results_by_profile(profile);
            let baseline = self.baselines.get(profile);

            if let Some(baseline) = baseline {
                let mut regressions = Vec::new();
                let mut improvements = Vec::new();
                let mut within_tolerance = Vec::new();

                for result in profile_results {
                    if let Some(baseline_bench) = baseline.benchmarks.get(&result.name) {
                        let change = ((result.mean - baseline_bench.mean) / baseline_bench.mean) * 100.0;
                        let abs_change = change.abs();

                        let comparison = BenchmarkComparison {
                            benchmark: result.name.clone(),
                            current_mean: result.mean,
                            baseline_mean: baseline_bench.mean,
                            change_percent: change,
                        };

                        if change > self.tolerance_percent {
                            // Regression (higher is worse for time-based metrics)
                            let severity = RegressionSeverity::from_change(abs_change);
                            regressions.push(Regression {
                                benchmark: result.name.clone(),
                                current_mean: result.mean,
                                baseline_mean: baseline_bench.mean,
                                change_percent: change,
                                severity,
                            });
                        } else if change < -self.tolerance_percent {
                            // Improvement
                            improvements.push(Improvement {
                                benchmark: result.name.clone(),
                                current_mean: result.mean,
                                baseline_mean: baseline_bench.mean,
                                improvement_percent: -change,
                            });
                        } else {
                            within_tolerance.push(comparison);
                        }
                    }
                }

                reports.push(RegressionReport {
                    timestamp: chrono::Utc::now().to_rfc3339(),
                    profile: profile.clone(),
                    regressions,
                    improvements,
                    within_tolerance,
                });
            }
        }

        reports
    }

    pub fn print_report(&self, report: &RegressionReport) {
        println!("\n=== Regression Report: {} ===", report.profile);
        println!("Timestamp: {}", report.timestamp);

        if !report.regressions.is_empty() {
            println!("\n⚠️  REGRESSIONS DETECTED:");
            for r in &report.regressions {
                println!("  {}: {:.2}% change (current: {:.2}, baseline: {:.2}) - {:?}",
                    r.benchmark, r.change_percent, r.current_mean, r.baseline_mean, r.severity);
            }
        }

        if !report.improvements.is_empty() {
            println!("\n✅ IMPROVEMENTS:");
            for i in &report.improvements {
                println!("  {}: {:.2}% faster (current: {:.2}, baseline: {:.2})",
                    i.benchmark, i.improvement_percent, i.current_mean, i.baseline_mean);
            }
        }

        if !report.within_tolerance.is_empty() {
            println!("\n✓ Within tolerance ({:.1}%):", self.tolerance_percent);
            for w in &report.within_tolerance {
                println!("  {}: {:.2}% change", w.benchmark, w.change_percent);
            }
        }
    }
}

pub fn generate_void_baselines() -> HashMap<String, VoidBaseline> {
    // Approximate Void Linux baselines from published data
    // These should be updated with actual measurements
    let mut baselines = HashMap::new();

    // test-minimal baseline
    let mut test_minimal = HashMap::new();
    test_minimal.insert("boot_total".to_string(), VoidBenchmark {
        name: "boot_total".to_string(),
        mean: 8000.0,
        median: 7800.0,
        std_dev: 500.0,
        unit: "ms".to_string(),
    });
    test_minimal.insert("xbps_install_cold_cache".to_string(), VoidBenchmark {
        name: "xbps_install_cold_cache".to_string(),
        mean: 45000.0,
        median: 44000.0,
        std_dev: 3000.0,
        unit: "ms".to_string(),
    });
    test_minimal.insert("xbps_install_warm_cache".to_string(), VoidBenchmark {
        name: "xbps_install_warm_cache".to_string(),
        mean: 15000.0,
        median: 14000.0,
        std_dev: 2000.0,
        unit: "ms".to_string(),
    });
    test_minimal.insert("memory_base".to_string(), VoidBenchmark {
        name: "memory_base".to_string(),
        mean: 120.0,
        median: 118.0,
        std_dev: 10.0,
        unit: "MB".to_string(),
    });
    test_minimal.insert("disk_iso_size".to_string(), VoidBenchmark {
        name: "disk_iso_size".to_string(),
        mean: 350.0,
        median: 350.0,
        std_dev: 5.0,
        unit: "MB".to_string(),
    });
    baselines.insert("test-minimal".to_string(), VoidBaseline {
        profile: "test-minimal".to_string(),
        benchmarks: test_minimal,
    });

    // base baseline
    let mut base = HashMap::new();
    base.insert("boot_total".to_string(), VoidBenchmark {
        name: "boot_total".to_string(),
        mean: 15000.0,
        median: 14500.0,
        std_dev: 1000.0,
        unit: "ms".to_string(),
    });
    base.insert("xbps_install_cold_cache".to_string(), VoidBenchmark {
        name: "xbps_install_cold_cache".to_string(),
        mean: 60000.0,
        median: 58000.0,
        std_dev: 5000.0,
        unit: "ms".to_string(),
    });
    base.insert("xbps_install_warm_cache".to_string(), VoidBenchmark {
        name: "xbps_install_warm_cache".to_string(),
        mean: 20000.0,
        median: 19000.0,
        std_dev: 3000.0,
        unit: "ms".to_string(),
    });
    base.insert("memory_base".to_string(), VoidBenchmark {
        name: "memory_base".to_string(),
        mean: 200.0,
        median: 195.0,
        std_dev: 15.0,
        unit: "MB".to_string(),
    });
    base.insert("disk_iso_size".to_string(), VoidBenchmark {
        name: "disk_iso_size".to_string(),
        mean: 650.0,
        median: 650.0,
        std_dev: 10.0,
        unit: "MB".to_string(),
    });
    baselines.insert("base".to_string(), VoidBaseline {
        profile: "base".to_string(),
        benchmarks: base,
    });

    // desktop baseline
    let mut desktop = HashMap::new();
    desktop.insert("boot_total".to_string(), VoidBenchmark {
        name: "boot_total".to_string(),
        mean: 35000.0,
        median: 34000.0,
        std_dev: 2000.0,
        unit: "ms".to_string(),
    });
    desktop.insert("xbps_install_cold_cache".to_string(), VoidBenchmark {
        name: "xbps_install_cold_cache".to_string(),
        mean: 120000.0,
        median: 115000.0,
        std_dev: 10000.0,
        unit: "ms".to_string(),
    });
    desktop.insert("xbps_install_warm_cache".to_string(), VoidBenchmark {
        name: "xbps_install_warm_cache".to_string(),
        mean: 40000.0,
        median: 38000.0,
        std_dev: 5000.0,
        unit: "ms".to_string(),
    });
    desktop.insert("memory_base".to_string(), VoidBenchmark {
        name: "memory_base".to_string(),
        mean: 400.0,
        median: 390.0,
        std_dev: 30.0,
        unit: "MB".to_string(),
    });
    desktop.insert("memory_desktop".to_string(), VoidBenchmark {
        name: "memory_desktop".to_string(),
        mean: 1200.0,
        median: 1180.0,
        std_dev: 80.0,
        unit: "MB".to_string(),
    });
    desktop.insert("disk_iso_size".to_string(), VoidBenchmark {
        name: "disk_iso_size".to_string(),
        mean: 1800.0,
        median: 1800.0,
        std_dev: 20.0,
        unit: "MB".to_string(),
    });
    baselines.insert("desktop".to_string(), VoidBaseline {
        profile: "desktop".to_string(),
        benchmarks: desktop,
    });

    // dev baseline (new profile)
    let mut dev = HashMap::new();
    dev.insert("boot_total".to_string(), VoidBenchmark {
        name: "boot_total".to_string(),
        mean: 18000.0,
        median: 17500.0,
        std_dev: 1200.0,
        unit: "ms".to_string(),
    });
    dev.insert("xbps_install_cold_cache".to_string(), VoidBenchmark {
        name: "xbps_install_cold_cache".to_string(),
        mean: 180000.0,
        median: 175000.0,
        std_dev: 15000.0,
        unit: "ms".to_string(),
    });
    dev.insert("xbps_install_warm_cache".to_string(), VoidBenchmark {
        name: "xbps_install_warm_cache".to_string(),
        mean: 60000.0,
        median: 58000.0,
        std_dev: 8000.0,
        unit: "ms".to_string(),
    });
    dev.insert("memory_base".to_string(), VoidBenchmark {
        name: "memory_base".to_string(),
        mean: 350.0,
        median: 340.0,
        std_dev: 25.0,
        unit: "MB".to_string(),
    });
    dev.insert("cpu_build_time".to_string(), VoidBenchmark {
        name: "cpu_build_time".to_string(),
        mean: 45000.0,
        median: 43000.0,
        std_dev: 5000.0,
        unit: "ms".to_string(),
    });
    dev.insert("cpu_compression_ratio".to_string(), VoidBenchmark {
        name: "cpu_compression_ratio".to_string(),
        mean: 3.2,
        median: 3.2,
        std_dev: 0.2,
        unit: "ratio".to_string(),
    });
    baselines.insert("dev".to_string(), VoidBaseline {
        profile: "dev".to_string(),
        benchmarks: dev,
    });

    baselines
}