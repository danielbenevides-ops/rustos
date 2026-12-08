//! Resource limits for cgroups

use runit_core::ResourceLimits;
use std::time::Duration;

/// Cgroup-specific limits
#[derive(Debug, Clone, Default)]
pub struct CgroupLimits {
    /// Memory limit in bytes
    pub memory_max: Option<u64>,
    /// Memory swap limit in bytes
    pub memory_swap_max: Option<u64>,
    /// CPU quota (microseconds per period)
    pub cpu_max_quota: Option<u64>,
    /// CPU period (microseconds)
    pub cpu_max_period: Option<u64>,
    /// Maximum number of processes
    pub pids_max: Option<u64>,
    /// I/O weight (10-10000)
    pub io_weight: Option<u16>,
    /// I/O read bandwidth (bytes/sec)
    pub io_read_bps: Option<u64>,
    /// I/O write bandwidth (bytes/sec)
    pub io_write_bps: Option<u64>,
    /// I/O read IOPS
    pub io_read_iops: Option<u64>,
    /// I/O write IOPS
    pub io_write_iops: Option<u64>,
}

impl From<ResourceLimits> for CgroupLimits {
    fn from(limits: ResourceLimits) -> Self {
        Self {
            memory_max: limits.memory_limit,
            memory_swap_max: limits.memory_swap_limit,
            cpu_max_quota: limits.cpu_quota,
            cpu_max_period: limits.cpu_period,
            pids_max: limits.max_processes,
            io_weight: limits.io_weight,
            io_read_bps: limits.io_read_bps,
            io_write_bps: limits.io_write_bps,
            io_read_iops: limits.io_read_iops,
            io_write_iops: limits.io_write_iops,
        }
    }
}

impl CgroupLimits {
    /// Check if any limits are set
    pub fn has_limits(&self) -> bool {
        self.memory_max.is_some() ||
        self.memory_swap_max.is_some() ||
        self.cpu_max_quota.is_some() ||
        self.pids_max.is_some() ||
        self.io_weight.is_some() ||
        self.io_read_bps.is_some() ||
        self.io_write_bps.is_some() ||
        self.io_read_iops.is_some() ||
        self.io_write_iops.is_some()
    }

    /// Convert to systemd-style resource control config
    pub fn to_systemd(&self) -> String {
        let mut lines = Vec::new();
        
        if let Some(mem) = self.memory_max {
            lines.push(format!("MemoryMax={}", mem));
        }
        if let Some(swap) = self.memory_swap_max {
            lines.push(format!("MemorySwapMax={}", swap));
        }
        if let Some(quota) = self.cpu_max_quota {
            if let Some(period) = self.cpu_max_period {
                lines.push(format!("CPUQuota={}/{}", quota, period));
            }
        }
        if let Some(pids) = self.pids_max {
            lines.push(format!("TasksMax={}", pids));
        }
        if let Some(weight) = self.io_weight {
            lines.push(format!("IOWeight={}", weight));
        }
        
        lines.join("\n")
    }
}