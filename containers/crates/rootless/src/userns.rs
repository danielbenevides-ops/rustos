//! User Namespace Management for Rootless Containers

use std::path::PathBuf;
use anyhow::{Result, Context};
use tracing::{info, warn, debug};
use nix::unistd::{Uid, Gid};

/// User namespace configuration
#[derive(Debug, Clone)]
pub struct UserNamespaceConfig {
    pub enabled: bool,
    pub uid_map: Vec<UidMapEntry>,
    pub gid_map: Vec<GidMapEntry>,
    pub max_user_namespaces: u32,
}

#[derive(Debug, Clone)]
pub struct UidMapEntry {
    pub container_id: u32,
    pub host_id: u32,
    pub size: u32,
}

#[derive(Debug, Clone)]
pub struct GidMapEntry {
    pub container_id: u32,
    pub host_id: u32,
    pub size: u32,
}

/// User namespace manager
pub struct UserNamespaceManager {
    config: UserNamespaceConfig,
}

impl UserNamespaceManager {
    pub fn new(config: &UserNamespaceConfig) -> Result<Self> {
        Ok(Self {
            config: config.clone(),
        })
    }

    /// Setup user namespace mappings
    pub fn setup(&self) -> Result<()> {
        info!("Setting up user namespaces");

        // Check kernel support
        self.check_kernel_support()?;

        // Setup subuid/subgid
        self.setup_subuid_subgid()?;

        // Write namespace mappings
        self.write_mappings()?;

        info!("User namespaces configured");
        Ok(())
    }

    fn check_kernel_support(&self) -> Result<()> {
        // Check max_user_namespaces
        let max_ns_path = PathBuf::from("/proc/sys/user/max_user_namespaces");
        if max_ns_path.exists() {
            let content = std::fs::read_to_string(&max_ns_path)?;
            let max_ns: u32 = content.trim().parse()?;
            if max_ns == 0 {
                warn!("User namespaces disabled in kernel (max_user_namespaces = 0)");
            } else {
                debug!("Kernel supports {} user namespaces", max_ns);
            }
        }

        // Check unprivileged_userns_clone
        let userns_path = PathBuf::from("/proc/sys/kernel/unprivileged_userns_clone");
        if userns_path.exists() {
            let content = std::fs::read_to_string(&userns_path)?;
            if content.trim() == "0" {
                warn!("Unprivileged user namespace clone disabled");
            }
        }

        Ok(())
    }

    fn setup_subuid_subgid(&self) -> Result<()> {
        let current_uid = Uid::current().as_raw();
        let current_gid = Gid::current().as_raw();

        // Check /etc/subuid
        self.ensure_subuid_entry(current_uid)?;
        
        // Check /etc/subgid
        self.ensure_subgid_entry(current_gid)?;

        Ok(())
    }

    fn ensure_subuid_entry(&self, uid: u32) -> Result<()> {
        let subuid_path = PathBuf::from("/etc/subuid");
        let entry = format!("{}:100000:65536\n", uid);

        if !subuid_path.exists() {
            std::fs::write(&subuid_path, &entry)
                .context("Failed to create /etc/subuid")?;
            info!("Created /etc/subuid with entry for UID {}", uid);
            return Ok(());
        }

        let content = std::fs::read_to_string(&subuid_path)?;
        if !content.lines().any(|line| line.starts_with(&format!("{}:", uid))) {
            std::fs::write(&subuid_path, format!("{}{}", content, entry))
                .context("Failed to append to /etc/subuid")?;
            info!("Added subuid entry for UID {}", uid);
        }

        Ok(())
    }

    fn ensure_subgid_entry(&self, gid: u32) -> Result<()> {
        let subgid_path = PathBuf::from("/etc/subgid");
        let entry = format!("{}:100000:65536\n", gid);

        if !subgid_path.exists() {
            std::fs::write(&subgid_path, &entry)
                .context("Failed to create /etc/subgid")?;
            info!("Created /etc/subgid with entry for GID {}", gid);
            return Ok(());
        }

        let content = std::fs::read_to_string(&subgid_path)?;
        if !content.lines().any(|line| line.starts_with(&format!("{}:", gid))) {
            std::fs::write(&subgid_path, format!("{}{}", content, entry))
                .context("Failed to append to /etc/subgid")?;
            info!("Added subgid entry for GID {}", gid);
        }

        Ok(())
    }

    fn write_mappings(&self) -> Result<()> {
        // Write UID map
        if !self.config.uid_map.is_empty() {
            self.write_uid_map()?;
        }

        // Write GID map
        if !self.config.gid_map.is_empty() {
            self.write_gid_map()?;
        }

        Ok(())
    }

    fn write_uid_map(&self) -> Result<()> {
        let map_path = PathBuf::from("/proc/self/uid_map");
        let mut content = String::new();
        
        for entry in &self.config.uid_map {
            content.push_str(&format!("{} {} {}\n", 
                entry.container_id, entry.host_id, entry.size));
        }

        std::fs::write(&map_path, content)
            .context("Failed to write uid_map")?;
        
        debug!("Wrote UID map: {}", content);
        Ok(())
    }

    fn write_gid_map(&self) -> Result<()> {
        let map_path = PathBuf::from("/proc/self/gid_map");
        let mut content = String::new();
        
        for entry in &self.config.gid_map {
            content.push_str(&format!("{} {} {}\n", 
                entry.container_id, entry.host_id, entry.size));
        }

        std::fs::write(&map_path, content)
            .context("Failed to write gid_map")?;
        
        debug!("Wrote GID map: {}", content);
        Ok(())
    }

    /// Create a new user namespace for a container
    pub fn create_container_namespace(
        &self,
        container_uid: u32,
        container_gid: u32,
    ) -> Result<()> {
        // This would typically be called via unshare(CLONE_NEWUSER)
        // The actual unshare is done by the container runtime
        info!("Container user namespace requested: uid={}, gid={}", container_uid, container_gid);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_user_namespace_config() {
        let config = UserNamespaceConfig {
            enabled: true,
            uid_map: vec![
                UidMapEntry { container_id: 0, host_id: 1000, size: 1 },
                UidMapEntry { container_id: 1, host_id: 100000, size: 65536 },
            ],
            gid_map: vec![
                GidMapEntry { container_id: 0, host_id: 1000, size: 1 },
                GidMapEntry { container_id: 1, host_id: 100000, size: 65536 },
            ],
            max_user_namespaces: 10000,
        };

        assert!(config.enabled);
        assert_eq!(config.uid_map.len(), 2);
    }
}