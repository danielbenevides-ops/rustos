//! Cgroup v2 Management for Rootless Containers

use std::path::PathBuf;
use anyhow::{Result, Context};
use tracing::{info, warn, debug};

/// Cgroup configuration
#[derive(Debug, Clone)]
pub struct CgroupConfig {
    pub version: CgroupVersion,
    pub unified: bool,
    pub delegate: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CgroupVersion {
    V1,
    V2,
}

/// Cgroup manager for rootless containers
pub struct CgroupManager {
    config: CgroupConfig,
    cgroup_root: PathBuf,
    user_slice: String,
}

impl CgroupManager {
    pub fn new(config: &CgroupConfig) -> Result<Self> {
        let uid = nix::unistd::Uid::current().as_raw();
        let cgroup_root = Self::find_cgroup_v2_mount()?;
        let user_slice = format!("user.slice/user-{}@.service", uid);

        Ok(Self {
            config: config.clone(),
            cgroup_root,
            user_slice,
        })
    }

    /// Setup cgroup v2 delegation
    pub fn setup(&self) -> Result<()> {
        info!("Setting up cgroup v2 for rootless containers");

        // Check cgroup v2 support
        if self.config.version == CgroupVersion::V2 {
            self.check_cgroup_v2()?;
            
            if self.config.delegate {
                self.setup_delegation()?;
            }
        }

        info!("Cgroup v2 configured");
        Ok(())
    }

    fn find_cgroup_v2_mount() -> Result<PathBuf> {
        // Check /sys/fs/cgroup
        let cgroup_path = PathBuf::from("/sys/fs/cgroup");
        if cgroup_path.exists() {
            // Check if it's cgroup v2 (unified hierarchy)
            let cgroup_type = std::fs::read_to_string("/sys/fs/cgroup/cgroup.controllers")
                .or_else(|_| std::fs::read_to_string("/sys/fs/cgroup/cgroup.subtree_control"))?;
            
            if !cgroup_type.is_empty() {
                return Ok(cgroup_path);
            }
        }

        // Check /proc/mounts for cgroup2
        let mounts = std::fs::read_to_string("/proc/mounts")?;
        for line in mounts.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 3 && parts[2] == "cgroup2" {
                return Ok(PathBuf::from(parts[1]));
            }
        }

        Err(anyhow::anyhow!("cgroup v2 mount not found"))
    }

    fn check_cgroup_v2(&self) -> Result<()> {
        // Check for cgroup.controllers (v2 indicator)
        let controllers_path = self.cgroup_root.join("cgroup.controllers");
        if !controllers_path.exists() {
            return Err(anyhow::anyhow!("Not a cgroup v2 hierarchy: cgroup.controllers not found"));
        }

        let controllers = std::fs::read_to_string(&controllers_path)?;
        debug!("Available cgroup controllers: {}", controllers.trim());

        // Check for essential controllers
        let required = ["cpuset", "cpu", "io", "memory", "pids"];
        for ctrl in required {
            if !controllers.contains(ctrl) {
                warn!("Cgroup controller '{}' not available", ctrl);
            }
        }

        Ok(())
    }

    fn setup_delegation(&self) -> Result<()> {
        info!("Setting up cgroup delegation");

        // Create user cgroup directory
        let user_cgroup = self.cgroup_root.join(&self.user_slice);
        std::fs::create_dir_all(&user_cgroup)
            .context("Failed to create user cgroup directory")?;

        // Enable controllers for delegation
        let subtree_control = user_cgroup.join("cgroup.subtree_control");
        let controllers = "+cpuset +cpu +io +memory +pids";
        
        std::fs::write(&subtree_control, controllers)
            .context("Failed to write cgroup.subtree_control")?;

        debug!("Enabled controllers for delegation: {}", controllers);

        // Set cgroup.procs to delegate to user
        let procs_path = user_cgroup.join("cgroup.procs");
        let current_pid = std::process::id();
        std::fs::write(&procs_path, current_pid.to_string())
            .context("Failed to write cgroup.procs")?;

        info!("Cgroup delegation configured for {}", self.user_slice);
        Ok(())
    }

    /// Create a container cgroup
    pub fn create_container_cgroup(&self, container_id: &str) -> Result<PathBuf> {
        let container_cgroup = self.cgroup_root
            .join(&self.user_slice)
            .join(format!("container-{}.scope", container_id));

        std::fs::create_dir_all(&container_cgroup)
            .context("Failed to create container cgroup")?;

        // Enable subtree control for container
        let subtree_control = container_cgroup.join("cgroup.subtree_control");
        std::fs::write(&subtree_control, "+cpuset +cpu +io +memory +pids")
            .context("Failed to write container cgroup.subtree_control")?;

        debug!("Created container cgroup: {:?}", container_cgroup);
        Ok(container_cgroup)
    }

    /// Set resource limits on a container cgroup
    pub fn set_limits(
        &self,
        cgroup_path: &PathBuf,
        memory_limit: Option<u64>,
        cpu_limit: Option<u64>,
        pids_limit: Option<u64>,
    ) -> Result<()> {
        if let Some(mem) = memory_limit {
            let memory_max = cgroup_path.join("memory.max");
            std::fs::write(&memory_max, mem.to_string())
                .context("Failed to write memory.max")?;
        }

        if let Some(cpu) = cpu_limit {
            let cpu_max = cgroup_path.join("cpu.max");
            // cpu.max format: "quota period"
            std::fs::write(&cpu_max, format!("{} 100000", cpu))
                .context("Failed to write cpu.max")?;
        }

        if let Some(pids) = pids_limit {
            let pids_max = cgroup_path.join("pids.max");
            std::fs::write(&pids_max, pids.to_string())
                .context("Failed to write pids.max")?;
        }

        debug!("Set resource limits on {:?}", cgroup_path);
        Ok(())
    }

    /// Add a process to a container cgroup
    pub fn add_process(&self, cgroup_path: &PathBuf, pid: u32) -> Result<()> {
        let procs_path = cgroup_path.join("cgroup.procs");
        std::fs::write(&procs_path, pid.to_string())
            .context("Failed to write cgroup.procs")?;
        
        debug!("Added PID {} to cgroup {:?}", pid, cgroup_path);
        Ok(())
    }

    /// Remove a container cgroup
    pub fn remove_container_cgroup(&self, container_id: &str) -> Result<()> {
        let container_cgroup = self.cgroup_root
            .join(&self.user_slice)
            .join(format!("container-{}.scope", container_id));

        if container_cgroup.exists() {
            // Kill all processes in cgroup first
            let procs_path = container_cgroup.join("cgroup.procs");
            if let Ok(procs) = std::fs::read_to_string(&procs_path) {
                for pid_str in procs.lines() {
                    if let Ok(pid) = pid_str.parse::<u32>() {
                        nix::sys::signal::kill(nix::unistd::Pid::from_raw(pid as i32), nix::sys::signal::Signal::SIGKILL).ok();
                    }
                }
            }

            // Remove cgroup
            std::fs::remove_dir_all(&container_cgroup)
                .context("Failed to remove container cgroup")?;
            
            debug!("Removed container cgroup: {:?}", container_cgroup);
        }

        Ok(())
    }

    /// Get the cgroup path for a container
    pub fn get_container_cgroup_path(&self, container_id: &str) -> PathBuf {
        self.cgroup_root
            .join(&self.user_slice)
            .join(format!("container-{}.scope", container_id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cgroup_config() {
        let config = CgroupConfig {
            version: CgroupVersion::V2,
            unified: true,
            delegate: true,
        };

        assert_eq!(config.version, CgroupVersion::V2);
        assert!(config.delegate);
    }
}