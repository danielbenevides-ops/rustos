//! Cgroup controller for service resource management

use cgroups::v2::Cgroup;
use runit_core::{Error, Result, ResourceLimits};
use std::path::PathBuf;
use tracing::{debug, warn};

/// Cgroup controller for a service
pub struct CgroupController {
    service_name: String,
    cgroup: Cgroup,
}

impl CgroupController {
    pub fn new(service_name: String, cgroup: Cgroup) -> Self {
        Self { service_name, cgroup }
    }

    /// Set memory limit
    pub fn set_memory_limit(&self, limit: u64) -> Result<()> {
        self.cgroup.set_memory_max(limit)?;
        debug!("Set memory limit for {} to {}", self.service_name, limit);
        Ok(())
    }

    /// Set CPU quota
    pub fn set_cpu_quota(&self, quota: u64, period: u64) -> Result<()> {
        self.cgroup.set_cpu_max(quota, period)?;
        debug!("Set CPU quota for {} to {}/{}", self.service_name, quota, period);
        Ok(())
    }

    /// Set process limit
    pub fn set_pids_limit(&self, limit: u64) -> Result<()> {
        self.cgroup.set_pids_max(limit)?;
        debug!("Set pids limit for {} to {}", self.service_name, limit);
        Ok(())
    }

    /// Add a process to the cgroup
    pub fn add_process(&self, pid: u32) -> Result<()> {
        self.cgroup.add_task(pid)?;
        debug!("Added PID {} to cgroup for {}", pid, self.service_name);
        Ok(())
    }

    /// Remove the cgroup
    pub fn delete(&self) -> Result<()> {
        self.cgroup.delete()?;
        info!("Deleted cgroup for {}", self.service_name);
        Ok(())
    }

    /// Get memory usage
    pub fn memory_usage(&self) -> Result<u64> {
        let stat = self.cgroup.memory_stat()?;
        Ok(stat.current)
    }

    /// Get CPU usage
    pub fn cpu_usage(&self) -> Result<u64> {
        let stat = self.cgroup.cpu_stat()?;
        Ok(stat.usage_usec)
    }

    /// Get process count
    pub fn pids_current(&self) -> Result<u64> {
        self.cgroup.pids_current()
    }
}

/// Cgroup scope for a service
pub struct CgroupScope {
    service_name: String,
    path: PathBuf,
}

impl CgroupScope {
    pub fn new(service_name: String, path: PathBuf) -> Self {
        Self { service_name, path }
    }

    pub fn path(&self) -> &PathBuf {
        &self.path
    }

    pub fn service_name(&self) -> &str {
        &self.service_name
    }
}