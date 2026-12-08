//! Cgroups v2 management for rustos-runc
//! Unified hierarchy, controller delegation, resource limits

use cgroups::v2::{Controller, FreezerController, MemoryController, CpuController, PidsController, IoController};
use cgroups::hierarchy::{Cgroup, CgroupBuilder};
use nix::unistd::Pid;
use std::path::{Path, PathBuf};
use thiserror::Error;
use tracing::{debug, info, warn};
use rustos_runc_spec::validation::validate_resources;
use oci_spec::runtime::{LinuxResources, LinuxMemory, LinuxCpu, LinuxPids, LinuxBlockIo, LinuxHugepageLimit, LinuxRdma};

#[derive(Debug, Error)]
pub enum CgroupError {
    #[error("Failed to create cgroup: {0}")]
    CreateFailed(String),
    
    #[error("Failed to configure controller: {controller}: {source}")]
    ConfigureFailed { controller: String, source: String },
    
    #[error("Failed to add process to cgroup: {0}")]
    AddProcessFailed(String),
    
    #[error("Cgroup not found: {0}")]
    NotFound(String),
    
    #[error("Controller not available: {0}")]
    ControllerUnavailable(String),
    
    #[error("Invalid resource limit: {0}")]
    InvalidLimit(String),
    
    #[error("Permission denied: {0}")]
    PermissionDenied(String),
    
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, CgroupError>;

/// Cgroup manager for container resource control
pub struct CgroupManager {
    cgroup: Cgroup,
    path: PathBuf,
    controllers: Vec<ControllerType>,
    rootless: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControllerType {
    Memory,
    Cpu,
    Pids,
    Io,
    Rdma,
    Hugetlb,
    Misc,
    Freezer,
}

impl CgroupManager {
    /// Create a new cgroup for a container
    pub fn new(
        container_id: &str,
        parent: Option<&str>,
        rootless: bool,
    ) -> Result<Self> {
        let parent_path = parent.map(PathBuf::from)
            .unwrap_or_else(|| Self::default_cgroup_path(rootless));
        
        let cgroup_path = parent_path.join(container_id);
        
        debug!("Creating cgroup at: {}", cgroup_path.display());
        
        // Build cgroup with required controllers
        let mut builder = CgroupBuilder::new(container_id)
            .path(&parent_path);
        
        // Enable controllers based on availability
        let available = Self::available_controllers(rootless)?;
        for ctrl in &available {
            builder = builder.controller(*ctrl);
        }
        
        let cgroup = builder.build()
            .map_err(|e| CgroupError::CreateFailed(e.to_string()))?;
        
        let manager = Self {
            cgroup,
            path: cgroup_path,
            controllers: available,
            rootless,
        };
        
        info!("Created cgroup: {} with controllers: {:?}", container_id, available);
        Ok(manager)
    }
    
    /// Get default cgroup path based on rootless mode
    fn default_cgroup_path(rootless: bool) -> PathBuf {
        if rootless {
            // Rootless: use user cgroup hierarchy
            let uid = nix::unistd::getuid().as_raw();
            PathBuf::from(format!("/sys/fs/cgroup/user.slice/user-{}.slice", uid))
        } else {
            // Root: use system slice
            PathBuf::from("/sys/fs/cgroup")
        }
    }
    
    /// Check which controllers are available
    fn available_controllers(rootless: bool) -> Result<Vec<ControllerType>> {
        let mut controllers = Vec::new();
        
        // Read available controllers from cgroup.controllers
        let controllers_file = if rootless {
            // In rootless, check user delegate
            "/sys/fs/cgroup/user.slice/user-1000.slice/cgroup.controllers"
        } else {
            "/sys/fs/cgroup/cgroup.controllers"
        };
        
        let content = std::fs::read_to_string(controllers_file)
            .unwrap_or_default();
        
        let available: Vec<&str> = content.split_whitespace().collect();
        
        // Map to our controller types
        let controller_map = [
            ("memory", ControllerType::Memory),
            ("cpu", ControllerType::Cpu),
            ("pids", ControllerType::Pids),
            ("io", ControllerType::Io),
            ("rdma", ControllerType::Rdma),
            ("hugetlb", ControllerType::Hugetlb),
            ("misc", ControllerType::Misc),
        ];
        
        for (name, ctrl_type) in controller_map {
            if available.contains(&name) {
                controllers.push(ctrl_type);
            }
        }
        
        // Freezer is always available in v2
        controllers.push(ControllerType::Freezer);
        
        Ok(controllers)
    }
    
    /// Apply OCI resource limits to cgroup
    pub fn apply_resources(&self, resources: &LinuxResources) -> Result<()> {
        validate_resources(resources).map_err(|e| CgroupError::InvalidLimit(e.to_string()))?;
        
        // Memory controller
        if self.controllers.contains(&ControllerType::Memory) {
            if let Some(memory) = resources.memory() {
                self.configure_memory(memory)?;
            }
        }
        
        // CPU controller
        if self.controllers.contains(&ControllerType::Cpu) {
            if let Some(cpu) = resources.cpu() {
                self.configure_cpu(cpu)?;
            }
        }
        
        // PIDs controller
        if self.controllers.contains(&ControllerType::Pids) {
            if let Some(pids) = resources.pids() {
                self.configure_pids(pids)?;
            }
        }
        
        // IO controller
        if self.controllers.contains(&ControllerType::Io) {
            if let Some(block_io) = resources.block_io() {
                self.configure_io(block_io)?;
            }
        }
        
        // Hugepages
        if self.controllers.contains(&ControllerType::Hugetlb) {
            if let Some(hugepages) = resources.hugepage_limits() {
                self.configure_hugepages(hugepages)?;
            }
        }
        
        // RDMA
        if self.controllers.contains(&ControllerType::Rdma) {
            if let Some(rdma) = resources.rdma() {
                self.configure_rdma(rdma)?;
            }
        }
        
        Ok(())
    }
    
    fn configure_memory(&self, memory: &LinuxMemory) -> Result<()> {
        let mem_ctrl = MemoryController::new(&self.cgroup);
        
        if let Some(limit) = memory.limit() {
            mem_ctrl.set_max(Some(limit as u64))
                .map_err(|e| CgroupError::ConfigureFailed {
                    controller: "memory".to_string(),
                    source: e.to_string(),
                })?;
        }
        
        if let Some(reservation) = memory.reservation() {
            mem_ctrl.set_low(Some(reservation as u64))
                .map_err(|e| CgroupError::ConfigureFailed {
                    controller: "memory".to_string(),
                    source: e.to_string(),
                })?;
        }
        
        if let Some(swap) = memory.swap() {
            mem_ctrl.set_swap_max(Some(swap as u64))
                .map_err(|e| CgroupError::ConfigureFailed {
                    controller: "memory".to_string(),
                    source: e.to_string(),
                })?;
        }
        
        if let Some(kernel) = memory.kernel() {
            mem_ctrl.set_kernel_max(Some(kernel as u64))
                .map_err(|e| CgroupError::ConfigureFailed {
                    controller: "memory".to_string(),
                    source: e.to_string(),
                })?;
        }
        
        Ok(())
    }
    
    fn configure_cpu(&self, cpu: &LinuxCpu) -> Result<()> {
        let cpu_ctrl = CpuController::new(&self.cgroup);
        
        // CPU shares (weight)
        if let Some(shares) = cpu.shares() {
            cpu_ctrl.set_weight(Some(shares as u16))
                .map_err(|e| CgroupError::ConfigureFailed {
                    controller: "cpu".to_string(),
                    source: e.to_string(),
                })?;
        }
        
        // CPU quota/period (cgroups v2 cpu.max)
        if let (Some(quota), Some(period)) = (cpu.quota(), cpu.period()) {
            if quota > 0 && period > 0 {
                cpu_ctrl.set_max(Some(quota as u64), Some(period as u64))
                    .map_err(|e| CgroupError::ConfigureFailed {
                        controller: "cpu".to_string(),
                        source: e.to_string(),
                    })?;
            }
        }
        
        // CPU affinity (cpuset.cpus)
        if let Some(cpus) = cpu.cpus() {
            cpu_ctrl.set_cpus(Some(cpus))
                .map_err(|e| CgroupError::ConfigureFailed {
                    controller: "cpu".to_string(),
                    source: e.to_string(),
                })?;
        }
        
        // Memory nodes (cpuset.mems)
        if let Some(mems) = cpu.mems() {
            cpu_ctrl.set_mems(Some(mems))
                .map_err(|e| CgroupError::ConfigureFailed {
                    controller: "cpu".to_string(),
                    source: e.to_string(),
                })?;
        }
        
        Ok(())
    }
    
    fn configure_pids(&self, pids: &LinuxPids) -> Result<()> {
        let pids_ctrl = PidsController::new(&self.cgroup);
        
        if let Some(limit) = pids.limit() {
            if limit > 0 {
                pids_ctrl.set_max(Some(limit as u64))
                    .map_err(|e| CgroupError::ConfigureFailed {
                        controller: "pids".to_string(),
                        source: e.to_string(),
                    })?;
            } else {
                // limit == 0 means unlimited
                pids_ctrl.set_max(None)
                    .map_err(|e| CgroupError::ConfigureFailed {
                        controller: "pids".to_string(),
                        source: e.to_string(),
                    })?;
            }
        }
        
        Ok(())
    }
    
    fn configure_io(&self, block_io: &[LinuxBlockIo]) -> Result<()> {
        let io_ctrl = IoController::new(&self.cgroup);
        
        for io in block_io {
            if let (Some(major), Some(minor)) = (io.major(), io.minor()) {
                let device = format!("{}:{}", major, minor);
                
                if let Some(rbps) = io.read_bps() {
                    io_ctrl.set_rbps_max(&device, Some(rbps as u64))
                        .map_err(|e| CgroupError::ConfigureFailed {
                            controller: "io".to_string(),
                            source: e.to_string(),
                        })?;
                }
                
                if let Some(wbps) = io.write_bps() {
                    io_ctrl.set_wbps_max(&device, Some(wbps as u64))
                        .map_err(|e| CgroupError::ConfigureFailed {
                            controller: "io".to_string(),
                            source: e.to_string(),
                        })?;
                }
                
                if let Some(riops) = io.read_iops() {
                    io_ctrl.set_riops_max(&device, Some(riops as u64))
                        .map_err(|e| CgroupError::ConfigureFailed {
                            controller: "io".to_string(),
                            source: e.to_string(),
                        })?;
                }
                
                if let Some(wiops) = io.write_iops() {
                    io_ctrl.set_wiops_max(&device, Some(wiops as u64))
                        .map_err(|e| CgroupError::ConfigureFailed {
                            controller: "io".to_string(),
                            source: e.to_string(),
                        })?;
                }
            }
        }
        
        Ok(())
    }
    
    fn configure_hugepages(&self, hugepages: &[LinuxHugepageLimit]) -> Result<()> {
        // Hugetlb controller configuration
        for hp in hugepages {
            if let (Some(pagesize), Some(limit)) = (hp.page_size(), hp.limit()) {
                // Write to hugetlb.<pagesize>.max
                let file = self.path.join(format!("hugetlb.{}.max", pagesize));
                std::fs::write(file, limit.to_string())
                    .map_err(|e| CgroupError::ConfigureFailed {
                        controller: "hugetlb".to_string(),
                        source: e.to_string(),
                    })?;
            }
        }
        Ok(())
    }
    
    fn configure_rdma(&self, rdma: &[LinuxRdma]) -> Result<()> {
        // RDMA controller configuration
        for r in rdma {
            if let Some(hca) = r.hca_object() {
                let file = self.path.join("rdma.max");
                let content = format!("{} {}", hca, r.max().unwrap_or(0));
                std::fs::write(file, content)
                    .map_err(|e| CgroupError::ConfigureFailed {
                        controller: "rdma".to_string(),
                        source: e.to_string(),
                    })?;
            }
        }
        Ok(())
    }
    
    /// Add a process to the cgroup
    pub fn add_process(&self, pid: Pid) -> Result<()> {
        self.cgroup.add_task(pid.as_raw() as u64)
            .map_err(|e| CgroupError::AddProcessFailed(e.to_string()))?;
        
        debug!("Added PID {} to cgroup {}", pid, self.path.display());
        Ok(())
    }
    
    /// Freeze the cgroup (pause all processes)
    pub fn freeze(&self) -> Result<()> {
        if self.controllers.contains(&ControllerType::Freezer) {
            let freezer = FreezerController::new(&self.cgroup);
            freezer.freeze()
                .map_err(|e| CgroupError::ConfigureFailed {
                    controller: "freezer".to_string(),
                    source: e.to_string(),
                })?;
        }
        Ok(())
    }
    
    /// Thaw the cgroup (resume all processes)
    pub fn thaw(&self) -> Result<()> {
        if self.controllers.contains(&ControllerType::Freezer) {
            let freezer = FreezerController::new(&self.cgroup);
            freezer.thaw()
                .map_err(|e| CgroupError::ConfigureFailed {
                    controller: "freezer".to_string(),
                    source: e.to_string(),
                })?;
        }
        Ok(())
    }
    
    /// Get cgroup path
    pub fn path(&self) -> &Path {
        &self.path
    }
    
    /// Get cgroup stats
    pub fn stats(&self) -> Result<CgroupStats> {
        let mut stats = CgroupStats::default();
        
        // Memory stats
        if self.controllers.contains(&ControllerType::Memory) {
            let mem_ctrl = MemoryController::new(&self.cgroup);
            if let Ok(current) = mem_ctrl.current() {
                stats.memory_current = current;
            }
            if let Ok(max) = mem_ctrl.max() {
                stats.memory_max = max.unwrap_or(0);
            }
        }
        
        // CPU stats
        if self.controllers.contains(&ControllerType::Cpu) {
            let cpu_ctrl = CpuController::new(&self.cgroup);
            if let Ok(usage) = cpu_ctrl.usage() {
                stats.cpu_usage_ns = usage;
            }
        }
        
        // PIDs stats
        if self.controllers.contains(&ControllerType::Pids) {
            let pids_ctrl = PidsController::new(&self.cgroup);
            if let Ok(current) = pids_ctrl.current() {
                stats.pids_current = current;
            }
            if let Ok(max) = pids_ctrl.max() {
                stats.pids_max = max.unwrap_or(0);
            }
        }
        
        Ok(stats)
    }
    
    /// Remove the cgroup
    pub fn remove(self) -> Result<()> {
        self.cgroup.delete()
            .map_err(|e| CgroupError::CreateFailed(e.to_string()))?;
        info!("Removed cgroup: {}", self.path.display());
        Ok(())
    }
}

#[derive(Debug, Default, Clone)]
pub struct CgroupStats {
    pub memory_current: u64,
    pub memory_max: u64,
    pub cpu_usage_ns: u64,
    pub pids_current: u64,
    pub pids_max: u64,
}

/// Cgroup v2 delegation for rootless containers
pub mod delegation {
    use super::*;
    use std::fs;
    
    /// Enable cgroup delegation for a user
    pub fn enable_delegation(user: &str) -> Result<()> {
        // This requires systemd or manual cgroup setup
        // For systemd: loginctl enable-linger <user>
        // For manual: create user slice with delegate=yes
        
        let user_slice = format!("/etc/systemd/system/user@{}.service.d/delegate.conf", user);
        let content = r#"[Service]
Delegate=yes
"#;
        
        fs::create_dir_all(std::path::Path::new(&user_slice).parent().unwrap())
            .map_err(|e| CgroupError::IoError(e))?;
        
        fs::write(user_slice, content)
            .map_err(|e| CgroupError::IoError(e))?;
        
        Ok(())
    }
    
    /// Check if cgroup v2 is available and unified
    pub fn is_unified_hierarchy() -> bool {
        Path::new("/sys/fs/cgroup/cgroup.controllers").exists()
    }
    
    /// Get cgroup v2 mount point
    pub fn mount_point() -> Option<PathBuf> {
        if is_unified_hierarchy() {
            Some(PathBuf::from("/sys/fs/cgroup"))
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oci_spec::runtime::{LinuxResourcesBuilder, LinuxMemoryBuilder, LinuxCpuBuilder, LinuxPidsBuilder};
    
    #[test]
    fn test_controller_type_mapping() {
        assert_eq!(ControllerType::Memory as u8, 0);
        assert_eq!(ControllerType::Cpu as u8, 1);
    }
    
    #[test]
    fn test_cgroup_stats_default() {
        let stats = CgroupStats::default();
        assert_eq!(stats.memory_current, 0);
        assert_eq!(stats.cpu_usage_ns, 0);
    }
}