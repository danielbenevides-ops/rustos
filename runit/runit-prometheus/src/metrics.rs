//! Metrics types

use crate::{ServiceMetrics, CgroupMetrics, ProcessMetrics, SystemMetrics, DiskUsage, NetworkMetrics};
use chrono::{DateTime, Utc};
use serde::{Serialize, Deserialize};

impl Default for ServiceMetrics {
    fn default() -> Self {
        Self {
            name: String::new(),
            state: String::new(),
            pid: None,
            uptime: None,
            restart_count: 0,
            cpu_percent: 0.0,
            memory_bytes: 0,
            memory_limit: None,
            health: String::new(),
        }
    }
}

impl Default for CgroupMetrics {
    fn default() -> Self {
        Self {
            memory_usage: 0,
            memory_limit: None,
            cpu_usage: 0,
            cpu_limit: None,
            pids: 0,
            io_read: 0,
            io_write: 0,
        }
    }
}

impl Default for ProcessMetrics {
    fn default() -> Self {
        Self {
            cpu_time: 0,
            memory: 0,
            fds: 0,
            threads: 0,
            start_time: None,
        }
    }
}

impl Default for SystemMetrics {
    fn default() -> Self {
        Self {
            cpu_percent: 0.0,
            memory_used: 0,
            memory_total: 0,
            disk_usage: Vec::new(),
            network: NetworkMetrics::default(),
        }
    }
}

impl Default for NetworkMetrics {
    fn default() -> Self {
        Self {
            rx_bytes: 0,
            tx_bytes: 0,
        }
    }
}