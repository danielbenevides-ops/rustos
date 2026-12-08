//! Metrics collector implementation

use crate::{MetricsCollector, CollectorConfig, CollectedMetrics, ProcessMetrics, CgroupMetrics, SystemMetrics, DiskUsage, NetworkMetrics};
use std::path::Path;
use anyhow::Result;
use tracing::debug;

impl MetricsCollector {
    pub fn new(config: CollectorConfig) -> Self {
        Self {
            config,
            cgroup_manager: None,
        }
    }

    pub fn with_cgroup_manager(mut self, mgr: std::sync::Arc<crate::CgroupManager>) -> Self {
        self.cgroup_manager = Some(mgr);
        self
    }

    pub async fn collect(&self) -> Result<CollectedMetrics> {
        let mut metrics = CollectedMetrics::default();
        
        if self.config.process_metrics {
            metrics.process = self.collect_process_metrics().await?;
        }
        
        if self.config.cgroup_metrics {
            metrics.cgroup = self.collect_cgroup_metrics().await?;
        }
        
        if self.config.system_metrics {
            metrics.system = self.collect_system_metrics().await?;
        }
        
        Ok(metrics)
    }

    async fn collect_process_metrics(&self) -> Result<ProcessMetrics> {
        // Read from /proc
        Ok(ProcessMetrics::default())
    }

    async fn collect_cgroup_metrics(&self) -> Result<CgroupMetrics> {
        Ok(CgroupMetrics::default())
    }

    async fn collect_system_metrics(&self) -> Result<SystemMetrics> {
        let mut metrics = SystemMetrics::default();
        
        // CPU
        if let Ok(content) = std::fs::read_to_string("/proc/stat") {
            if let Some(line) = content.lines().next() {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 8 {
                    let user: u64 = parts[1].parse().unwrap_or(0);
                    let nice: u64 = parts[2].parse().unwrap_or(0);
                    let system: u64 = parts[3].parse().unwrap_or(0);
                    let idle: u64 = parts[4].parse().unwrap_or(0);
                    let total = user + nice + system + idle;
                    if total > 0 {
                        metrics.cpu_percent = ((total - idle) as f64 / total as f64) * 100.0;
                    }
                }
            }
        }
        
        // Memory
        if let Ok(content) = std::fs::read_to_string("/proc/meminfo") {
            let mut mem_total = 0;
            let mut mem_available = 0;
            for line in content.lines() {
                if line.starts_with("MemTotal:") {
                    mem_total = line.split_whitespace().nth(1).unwrap_or("0").parse().unwrap_or(0) * 1024;
                } else if line.starts_with("MemAvailable:") {
                    mem_available = line.split_whitespace().nth(1).unwrap_or("0").parse().unwrap_or(0) * 1024;
                }
            }
            metrics.memory_total = mem_total;
            metrics.memory_used = mem_total.saturating_sub(mem_available);
        }
        
        // Disk
        if let Ok(output) = tokio::process::Command::new("df")
            .args(["-B1", "--output=source,target,size,used,avail"])
            .output()
            .await 
        {
            let output_str = String::from_utf8_lossy(&output.stdout);
            for line in output_str.lines().skip(1) {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 5 {
                    metrics.disk_usage.push(DiskUsage {
                        device: parts[0].to_string(),
                        mountpoint: parts[1].to_string(),
                        total: parts[2].parse().unwrap_or(0),
                        used: parts[3].parse().unwrap_or(0),
                        free: parts[4].parse().unwrap_or(0),
                    });
                }
            }
        }
        
        // Network
        if let Ok(content) = std::fs::read_to_string("/proc/net/dev") {
            for line in content.lines().skip(2) {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 17 {
                    let rx: u64 = parts[1].parse().unwrap_or(0);
                    let tx: u64 = parts[9].parse().unwrap_or(0);
                    metrics.network.rx_bytes += rx;
                    metrics.network.tx_bytes += tx;
                }
            }
        }
        
        Ok(metrics)
    }
}