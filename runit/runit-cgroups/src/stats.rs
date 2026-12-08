//! Cgroup statistics collection

use std::path::PathBuf;
use std::time::Duration;
use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};
use runit_core::{Error, Result};
use tracing::{debug, warn};

/// Cgroup statistics
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CgroupStats {
    /// Service name
    pub service: String,
    /// Timestamp
    pub timestamp: DateTime<Utc>,
    /// CPU statistics
    pub cpu: Option<CpuStats>,
    /// Memory statistics
    pub memory: Option<MemoryStats>,
    /// I/O statistics
    pub io: Option<IoStats>,
    /// PID statistics
    pub pids: Option<PidStats>,
}

/// CPU statistics
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CpuStats {
    /// Total CPU time used (microseconds)
    pub usage_usec: u64,
    /// User CPU time (microseconds)
    pub user_usec: u64,
    /// System CPU time (microseconds)
    pub system_usec: u64,
    /// Number of periods
    pub periods: u64,
    /// Number of throttled periods
    pub throttled_periods: u64,
    /// Throttled time (microseconds)
    pub throttled_usec: u64,
    /// CPU usage percentage
    pub usage_percent: f64,
    /// Number of CPUs
    pub nr_cpus: u32,
}

/// Memory statistics
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryStats {
    /// Current memory usage (bytes)
    pub current: u64,
    /// Memory limit (bytes)
    pub limit: u64,
    /// Peak memory usage (bytes)
    pub peak: u64,
    /// Memory usage percentage
    pub usage_percent: f64,
    /// Cache memory (bytes)
    pub cache: u64,
    /// RSS (bytes)
    pub rss: u64,
    /// Swap usage (bytes)
    pub swap: u64,
    /// Swap limit (bytes)
    pub swap_limit: u64,
    /// Page faults
    pub pgfault: u64,
    /// Major page faults
    pub pgmajfault: u64,
    /// OOM kills
    pub oom_kills: u64,
}

/// I/O statistics
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IoStats {
    /// Read bytes
    pub read_bytes: u64,
    /// Write bytes
    pub write_bytes: u64,
    /// Read operations
    pub read_ops: u64,
    /// Write operations
    pub write_ops: u64,
    /// Per-device stats
    pub devices: std::collections::HashMap<String, DeviceIoStats>,
}

/// Per-device I/O statistics
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceIoStats {
    /// Device major:minor
    pub device: String,
    /// Read bytes
    pub read_bytes: u64,
    /// Write bytes
    pub write_bytes: u64,
    /// Read operations
    pub read_ops: u64,
    /// Write operations
    pub write_ops: u64,
    /// Read latency (microseconds)
    pub read_latency_usec: u64,
    /// Write latency (microseconds)
    pub write_latency_usec: u64,
}

/// PID statistics
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PidStats {
    /// Current number of processes
    pub current: u64,
    /// Maximum allowed processes
    pub limit: u64,
    /// Peak processes
    pub peak: u64,
}

/// Cgroup stats collector
pub struct StatsCollector {
    cgroup_root: PathBuf,
    prefix: String,
}

impl StatsCollector {
    /// Create a new stats collector
    pub fn new(cgroup_root: PathBuf, prefix: String) -> Self {
        Self {
            cgroup_root,
            prefix,
        }
    }

    /// Collect stats for a service
    pub fn collect(&self, service: &str) -> Result<CgroupStats> {
        let path = self.cgroup_root.join(&self.prefix).join(service);
        
        let cpu = self.collect_cpu(&path).ok();
        let memory = self.collect_memory(&path).ok();
        let io = self.collect_io(&path).ok();
        let pids = self.collect_pids(&path).ok();

        Ok(CgroupStats {
            service: service.to_string(),
            timestamp: Utc::now(),
            cpu,
            memory,
            io,
            pids,
        })
    }

    /// Collect CPU stats
    fn collect_cpu(&self, path: &PathBuf) -> Result<CpuStats> {
        let stat_path = path.join("cpu.stat");
        let content = std::fs::read_to_string(&stat_path)
            .map_err(|e| Error::Cgroups(format!("Failed to read cpu.stat: {}", e)))?;

        let mut usage_usec = 0u64;
        let mut user_usec = 0u64;
        let mut system_usec = 0u64;
        let mut periods = 0u64;
        let mut throttled_periods = 0u64;
        let mut throttled_usec = 0u64;

        for line in content.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2 {
                let value = parts[1].parse().unwrap_or(0);
                match parts[0] {
                    "usage_usec" => usage_usec = value,
                    "user_usec" => user_usec = value,
                    "system_usec" => system_usec = value,
                    "nr_periods" => periods = value,
                    "nr_throttled" => throttled_periods = value,
                    "throttled_usec" => throttled_usec = value,
                    _ => {}
                }
            }
        }

        // Get CPU max for calculating percentage
        let max_path = path.join("cpu.max");
        let mut quota = 100_000u64;
        let mut period = 100_000u64;
        if let Ok(content) = std::fs::read_to_string(&max_path) {
            let parts: Vec<&str> = content.trim().split_whitespace().collect();
            if parts.len() >= 2 {
                if parts[0] != "max" {
                    quota = parts[0].parse().unwrap_or(100_000);
                }
                period = parts[1].parse().unwrap_or(100_000);
            }
        }

        let usage_percent = if period > 0 {
            (usage_usec as f64 / period as f64) * 100.0
        } else {
            0.0
        };

        // Get number of CPUs
        let nr_cpus = std::fs::read_to_string("/sys/fs/cgroup/cpu.max")
            .ok()
            .and_then(|c| c.trim().split_whitespace().nth(1))
            .and_then(|p| p.parse().ok())
            .unwrap_or(1);

        Ok(CpuStats {
            usage_usec,
            user_usec,
            system_usec,
            periods,
            throttled_periods,
            throttled_usec,
            usage_percent,
            nr_cpus,
        })
    }

    /// Collect memory stats
    fn collect_memory(&self, path: &PathBuf) -> Result<MemoryStats> {
        let current_path = path.join("memory.current");
        let current = std::fs::read_to_string(&current_path)
            .map_err(|e| Error::Cgroups(format!("Failed to read memory.current: {}", e)))?
            .trim()
            .parse()
            .unwrap_or(0);

        let max_path = path.join("memory.max");
        let limit = std::fs::read_to_string(&max_path)
            .ok()
            .and_then(|c| c.trim().parse().ok())
            .unwrap_or(u64::MAX);

        let peak_path = path.join("memory.peak");
        let peak = std::fs::read_to_string(&peak_path)
            .ok()
            .and_then(|c| c.trim().parse().ok())
            .unwrap_or(current);

        let stat_path = path.join("memory.stat");
        let mut cache = 0u64;
        let mut rss = 0u64;
        let mut swap = 0u64;
        let mut pgfault = 0u64;
        let mut pgmajfault = 0u64;

        if let Ok(content) = std::fs::read_to_string(&stat_path) {
            for line in content.lines() {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 2 {
                    let value = parts[1].parse().unwrap_or(0);
                    match parts[0] {
                        "cache" => cache = value,
                        "rss" => rss = value,
                        "swap" => swap = value,
                        "pgfault" => pgfault = value,
                        "pgmajfault" => pgmajfault = value,
                        _ => {}
                    }
                }
            }
        }

        let swap_max_path = path.join("memory.swap.max");
        let swap_limit = std::fs::read_to_string(&swap_max_path)
            .ok()
            .and_then(|c| c.trim().parse().ok())
            .unwrap_or(u64::MAX);

        // Read OOM kills from events
        let events_path = path.join("memory.events");
        let mut oom_kills = 0u64;
        if let Ok(content) = std::fs::read_to_string(&events_path) {
            for line in content.lines() {
                if line.starts_with("oom_kill ") {
                    oom_kills = line.split_whitespace().nth(1).unwrap_or("0").parse().unwrap_or(0);
                }
            }
        }

        let usage_percent = if limit > 0 && limit != u64::MAX {
            (current as f64 / limit as f64) * 100.0
        } else {
            0.0
        };

        Ok(MemoryStats {
            current,
            limit,
            peak,
            usage_percent,
            cache,
            rss,
            swap,
            swap_limit,
            pgfault,
            pgmajfault,
            oom_kills,
        })
    }

    /// Collect I/O stats
    fn collect_io(&self, path: &PathBuf) -> Result<IoStats> {
        let stat_path = path.join("io.stat");
        let mut read_bytes = 0u64;
        let mut write_bytes = 0u64;
        let mut read_ops = 0u64;
        let mut write_ops = 0u64;
        let mut devices = std::collections::HashMap::new();

        if let Ok(content) = std::fs::read_to_string(&stat_path) {
            for line in content.lines() {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 3 {
                    let device = parts[0].to_string();
                    let key = parts[1];
                    let value = parts[2].parse().unwrap_or(0);

                    match key {
                        "rbytes" => {
                            read_bytes += value;
                            devices.entry(device.clone()).or_insert(DeviceIoStats {
                                device: device.clone(),
                                read_bytes: 0,
                                write_bytes: 0,
                                read_ops: 0,
                                write_ops: 0,
                                read_latency_usec: 0,
                                write_latency_usec: 0,
                            }).read_bytes += value;
                        }
                        "wbytes" => {
                            write_bytes += value;
                            devices.entry(device.clone()).or_insert(DeviceIoStats {
                                device: device.clone(),
                                read_bytes: 0,
                                write_bytes: 0,
                                read_ops: 0,
                                write_ops: 0,
                                read_latency_usec: 0,
                                write_latency_usec: 0,
                            }).write_bytes += value;
                        }
                        "rios" => {
                            read_ops += value;
                            devices.entry(device.clone()).or_insert(DeviceIoStats {
                                device: device.clone(),
                                read_bytes: 0,
                                write_bytes: 0,
                                read_ops: 0,
                                write_ops: 0,
                                read_latency_usec: 0,
                                write_latency_usec: 0,
                            }).read_ops += value;
                        }
                        "wios" => {
                            write_ops += value;
                            devices.entry(device.clone()).or_insert(DeviceIoStats {
                                device: device.clone(),
                                read_bytes: 0,
                                write_bytes: 0,
                                read_ops: 0,
                                write_ops: 0,
                                read_latency_usec: 0,
                                write_latency_usec: 0,
                            }).write_ops += value;
                        }
                        "dbytes" | "dios" => {
                            // Discard stats - ignore
                        }
                        _ => {}
                    }
                }
            }
        }

        Ok(IoStats {
            read_bytes,
            write_bytes,
            read_ops,
            write_ops,
            devices,
        })
    }

    /// Collect PID stats
    fn collect_pids(&self, path: &PathBuf) -> Result<PidStats> {
        let current_path = path.join("pids.current");
        let current = std::fs::read_to_string(&current_path)
            .map_err(|e| Error::Cgroups(format!("Failed to read pids.current: {}", e)))?
            .trim()
            .parse()
            .unwrap_or(0);

        let max_path = path.join("pids.max");
        let limit = std::fs::read_to_string(&max_path)
            .ok()
            .and_then(|c| c.trim().parse().ok())
            .unwrap_or(u64::MAX);

        let peak_path = path.join("pids.peak");
        let peak = std::fs::read_to_string(&peak_path)
            .ok()
            .and_then(|c| c.trim().parse().ok())
            .unwrap_or(current);

        Ok(PidStats {
            current,
            limit,
            peak,
        })
    }

    /// Collect stats for all services
    pub fn collect_all(&self) -> Result<Vec<CgroupStats>> {
        let runit_path = self.cgroup_root.join(&self.prefix);
        let mut stats = Vec::new();

        if runit_path.exists() {
            for entry in std::fs::read_dir(&runit_path)? {
                let entry = entry?;
                if entry.file_type()?.is_dir() {
                    if let Some(name) = entry.file_name().to_str() {
                        if let Ok(stat) = self.collect(name) {
                            stats.push(stat);
                        }
                    }
                }
            }
        }

        Ok(stats)
    }
}

/// Periodic stats collector
pub struct PeriodicCollector {
    collector: StatsCollector,
    interval: Duration,
    running: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl PeriodicCollector {
    /// Create a new periodic collector
    pub fn new(collector: StatsCollector, interval: Duration) -> Self {
        Self {
            collector,
            interval,
            running: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        }
    }

    /// Start collecting
    pub fn start(&self, callback: impl Fn(Vec<CgroupStats>) + Send + 'static) {
        self.running.store(true, std::sync::atomic::Ordering::SeqCst);
        let collector = self.collector.clone();
        let interval = self.interval;
        let running = self.running.clone();

        std::thread::spawn(move || {
            while running.load(std::sync::atomic::Ordering::SeqCst) {
                if let Ok(stats) = collector.collect_all() {
                    callback(stats);
                }
                std::thread::sleep(interval);
            }
        });
    }

    /// Stop collecting
    pub fn stop(&self) {
        self.running.store(false, std::sync::atomic::Ordering::SeqCst);
    }
}

impl Clone for StatsCollector {
    fn clone(&self) -> Self {
        Self {
            cgroup_root: self.cgroup_root.clone(),
            prefix: self.prefix.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_cpu_stats_parsing() {
        let content = "usage_usec 1000000\nuser_usec 500000\nsystem_usec 500000\nnr_periods 10\nnr_throttled 0\nthrottled_usec 0\n";
        // Would need actual cgroup fs to test fully
    }

    #[test]
    fn test_memory_stats_parsing() {
        let content = "cache 1024\nrss 2048\nswap 0\npgfault 100\npgmajfault 10\n";
        // Would need actual cgroup fs to test fully
    }
}