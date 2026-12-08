//! cgroups v2 resource limits for runit services

pub mod manager;
pub mod controller;
pub mod limits;

pub use manager::{CgroupManager, CgroupConfig};
pub use controller::{CgroupController, CgroupScope};
pub use limits::{ResourceLimits, CgroupLimits};

use runit_core::{Error, Result, Service};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;
use cgroups::v2::Manager as CgroupsManager;
use tracing::{debug, info, warn};

/// Main cgroups manager for runit
pub struct CgroupManager {
    /// Root cgroup path
    root: PathBuf,
    /// Cgroups v2 manager
    manager: Arc<CgroupsManager>,
    /// Service cgroup paths
    service_cgroups: Arc<RwLock<std::collections::HashMap<String, PathBuf>>>,
    /// Configuration
    config: CgroupConfig,
}

/// Configuration for cgroups
#[derive(Debug, Clone)]
pub struct CgroupConfig {
    /// Root cgroup directory
    pub root_path: PathBuf,
    /// Default memory limit
    pub default_memory_limit: Option<u64>,
    /// Default CPU quota
    pub default_cpu_quota: Option<u64>,
    /// Default CPU period
    pub default_cpu_period: Option<u64>,
    /// Enable cgroups for all services
    pub enabled: bool,
}

impl Default for CgroupConfig {
    fn default() -> Self {
        Self {
            root_path: PathBuf::from("/sys/fs/cgroup"),
            default_memory_limit: None,
            default_cpu_quota: None,
            default_cpu_period: Some(100_000), // 100ms default period
            enabled: true,
        }
    }
}

impl CgroupManager {
    /// Create a new cgroups manager
    pub fn new(config: CgroupConfig) -> Result<Self> {
        let manager = CgroupsManager::new(std::fs::File::open(&config.root_path)?)?;
        
        Ok(Self {
            root: config.root_path.clone(),
            manager: Arc::new(manager),
            service_cgroups: Arc::new(RwLock::new(std::collections::HashMap::new())),
            config,
        })
    }

    /// Create cgroup for a service
    pub async fn create_service_cgroup(&self, service: &Service) -> Result<PathBuf> {
        if !self.config.enabled {
            return Err(Error::Other("Cgroups disabled".to_string()));
        }

        let service_name = &service.name;
        let cgroup_path = self.root.join("runit").join(service_name);
        
        // Create the cgroup
        let cgroup = self.manager.create_cgroup(service_name)?;
        
        // Apply resource limits from service config
        self.apply_limits(&cgroup, &service.run.limits).await?;
        
        // Store path
        self.service_cgroups.write().await.insert(service_name.clone(), cgroup_path.clone());
        
        info!("Created cgroup for service: {} at {:?}", service_name, cgroup_path);
        Ok(cgroup_path)
    }

    /// Apply resource limits to a cgroup
    async fn apply_limits(&self, cgroup: &cgroups::v2::Cgroup, limits: &runit_core::ResourceLimits) -> Result<()> {
        // Memory limit
        if let Some(mem_limit) = limits.memory_limit {
            cgroup.set_memory_max(mem_limit)?;
            debug!("Set memory limit to {} bytes", mem_limit);
        }

        // Memory swap limit
        if let Some(swap_limit) = limits.memory_swap_limit {
            cgroup.set_memory_swap_max(swap_limit)?;
        }

        // CPU quota/period
        if let Some(quota) = limits.cpu_quota {
            if let Some(period) = limits.cpu_period {
                cgroup.set_cpu_max(quota, period)?;
            } else if let Some(period) = self.config.default_cpu_period {
                cgroup.set_cpu_max(quota, period)?;
            }
            debug!("Set CPU quota to {} with period {}", quota, limits.cpu_period.unwrap_or(100_000));
        } else if let Some(period) = limits.cpu_period {
            if let Some(quota) = self.config.default_cpu_quota {
                cgroup.set_cpu_max(quota, period)?;
            }
        }

        // Process limit
        if let Some(max_proc) = limits.max_processes {
            cgroup.set_pids_max(max_proc)?;
        }

        // I/O limits
        if let Some(weight) = limits.io_weight {
            cgroup.set_io_weight(weight)?;
        }

        if let Some(read_bps) = limits.io_read_bps {
            cgroup.set_io_read_bps(read_bps)?;
        }

        if let Some(write_bps) = limits.io_write_bps {
            cgroup.set_io_write_bps(write_bps)?;
        }

        Ok(())
    }

    /// Add a process to a service's cgroup
    pub async fn add_process(&self, service: &str, pid: u32) -> Result<()> {
        let cgroups = self.service_cgroups.read().await;
        if let Some(path) = cgroups.get(service) {
            let cgroup = self.manager.load_cgroup(path)?;
            cgroup.add_task(pid)?;
            debug!("Added PID {} to cgroup for service {}", pid, service);
        }
        Ok(())
    }

    /// Remove a service's cgroup
    pub async fn remove_service_cgroup(&self, service: &str) -> Result<()> {
        let mut cgroups = self.service_cgroups.write().await;
        if let Some(path) = cgroups.remove(service) {
            if let Ok(cgroup) = self.manager.load_cgroup(&path) {
                cgroup.delete()?;
                info!("Removed cgroup for service: {}", service);
            }
        }
        Ok(())
    }

    /// Get resource usage for a service
    pub async fn get_resource_usage(&self, service: &str) -> Result<runit_core::ResourceUsage> {
        let cgroups = self.service_cgroups.read().await;
        if let Some(path) = cgroups.get(service) {
            let cgroup = self.manager.load_cgroup(path)?;
            
            let mut usage = runit_core::ResourceUsage::default();
            
            // Memory usage
            if let Ok(stat) = cgroup.memory_stat() {
                usage.memory_bytes = stat.current;
                if let Some(limit) = stat.max {
                    usage.memory_limit = Some(limit);
                }
            }

            // CPU usage
            if let Ok(stat) = cgroup.cpu_stat() {
                usage.cpu_percent = (stat.usage_usec as f64 / 1_000_000.0) * 100.0;
            }

            // Process count
            if let Ok(count) = cgroup.pids_current() {
                usage.num_threads = count as u32;
            }

            Ok(usage)
        } else {
            Ok(runit_core::ResourceUsage::default())
        }
    }

    /// List all service cgroups
    pub async fn list_service_cgroups(&self) -> Vec<String> {
        self.service_cgroups.read().await.keys().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cgroup_config_default() {
        let config = CgroupConfig::default();
        assert_eq!(config.root_path, PathBuf::from("/sys/fs/cgroup"));
        assert!(config.enabled);
    }
}