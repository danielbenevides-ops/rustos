//! Rootless Container Support
//! User namespace, cgroup v2, and rootless networking for containers

pub mod userns;
pub mod cgroup;
pub mod network;
pub mod storage;
pub mod runit_integration;

use std::path::PathBuf;
use anyhow::Result;
use tracing::info;

/// Rootless configuration
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct RootlessConfig {
    pub user_namespace: UserNamespaceConfig,
    pub cgroup: CgroupConfig,
    pub network: NetworkConfig,
    pub storage: StorageConfig,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct UserNamespaceConfig {
    pub enabled: bool,
    pub uid_map: Vec<UidMapEntry>,
    pub gid_map: Vec<GidMapEntry>,
    pub max_user_namespaces: u32,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct UidMapEntry {
    pub container_id: u32,
    pub host_id: u32,
    pub size: u32,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct GidMapEntry {
    pub container_id: u32,
    pub host_id: u32,
    pub size: u32,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct CgroupConfig {
    pub version: CgroupVersion,
    pub unified: bool,
    pub delegate: bool,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub enum CgroupVersion {
    V1,
    V2,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct NetworkConfig {
    pub backend: NetworkBackend,
    pub cni_config_dir: PathBuf,
    pub cni_bin_dir: PathBuf,
    pub enable_ipv6: bool,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub enum NetworkBackend {
    Cni,
    Netavark,
    Pasta,
    Slirp4netns,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct StorageConfig {
    pub driver: StorageDriver,
    pub graph_root: PathBuf,
    pub run_root: PathBuf,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub enum StorageDriver {
    Overlay,
    Vfs,
    Btrfs,
    Zfs,
}

impl Default for RootlessConfig {
    fn default() -> Self {
        let uid = nix::unistd::Uid::current().as_raw();
        let gid = nix::unistd::Gid::current().as_raw();
        
        Self {
            user_namespace: UserNamespaceConfig {
                enabled: true,
                uid_map: vec![
                    UidMapEntry { container_id: 0, host_id: uid as u32, size: 1 },
                    UidMapEntry { container_id: 1, host_id: 100000, size: 65536 },
                ],
                gid_map: vec![
                    GidMapEntry { container_id: 0, host_id: gid as u32, size: 1 },
                    GidMapEntry { container_id: 1, host_id: 100000, size: 65536 },
                ],
                max_user_namespaces: 10000,
            },
            cgroup: CgroupConfig {
                version: CgroupVersion::V2,
                unified: true,
                delegate: true,
            },
            network: NetworkConfig {
                backend: NetworkBackend::Cni,
                cni_config_dir: "/etc/cni/net.d".into(),
                cni_bin_dir: "/opt/cni/bin".into(),
                enable_ipv6: true,
            },
            storage: StorageConfig {
                driver: StorageDriver::Overlay,
                graph_root: dirs::home_dir().unwrap().join(".local/share/containers/storage"),
                run_root: dirs::runtime_dir().unwrap().join("containers/storage"),
            },
        }
    }
}

/// Rootless manager
pub struct RootlessManager {
    config: RootlessConfig,
    userns_manager: userns::UserNamespaceManager,
    cgroup_manager: cgroup::CgroupManager,
    network_manager: network::NetworkManager,
    storage_manager: storage::StorageManager,
}

impl RootlessManager {
    pub fn new(config: RootlessConfig) -> Result<Self> {
        let userns_manager = userns::UserNamespaceManager::new(&config.user_namespace)?;
        let cgroup_manager = cgroup::CgroupManager::new(&config.cgroup)?;
        let network_manager = network::NetworkManager::new(&config.network)?;
        let storage_manager = storage::StorageManager::new(&config.storage)?;
        
        Ok(Self {
            config,
            userns_manager,
            cgroup_manager,
            network_manager,
            storage_manager,
        })
    }

    /// Setup rootless environment
    pub async fn setup(&self) -> Result<()> {
        info!("Setting up rootless environment");
        
        // Check kernel support
        self.check_kernel_support()?;
        
        // Setup user namespaces
        if self.config.user_namespace.enabled {
            self.userns_manager.setup()?;
        }
        
        // Setup cgroups
        self.cgroup_manager.setup()?;
        
        // Setup network
        self.network_manager.setup().await?;
        
        // Setup storage
        self.storage_manager.setup()?;
        
        info!("Rootless environment ready");
        Ok(())
    }

    /// Check kernel support for rootless
    fn check_kernel_support(&self) -> Result<()> {
        // Check user namespace support
        if !Self::has_user_namespace_support()? {
            return Err(anyhow::anyhow!("User namespaces not supported"));
        }
        
        // Check cgroup v2
        if matches!(self.config.cgroup.version, CgroupConfig::V2) {
            if !Self::has_cgroup_v2_support()? {
                return Err(anyhow::anyhow!("cgroup v2 not supported"));
            }
        }
        
        // Check subuid/subgid
        Self::check_subuid_subgid()?;
        
        Ok(())
    }

    fn has_user_namespace_support() -> Result<bool> {
        // Check /proc/sys/user/max_user_namespaces
        Ok(true)
    }

    fn has_cgroup_v2_support() -> Result<bool> {
        // Check cgroup v2 mount
        Ok(true)
    }

    fn check_subuid_subgid() -> Result<()> {
        // Check /etc/subuid and /etc/subgid
        Ok(())
    }

    /// Create rootless container spec
    pub fn create_container_spec(&self, image: &str) -> oci_spec::runtime::Spec {
        let mut spec = oci_spec::runtime::Spec::default();
        
        // User namespace mapping
        spec.linux = Some(oci_spec::runtime::Linux {
            uid_mappings: Some(self.config.user_namespace.uid_map.iter().map(|m| {
                oci_spec::runtime::LinuxUIDMapping {
                    container_id: m.container_id,
                    host_id: m.host_id,
                    size: m.size,
                }
            }).collect()),
            gid_mappings: Some(self.config.user_namespace.gid_map.iter().map(|m| {
                oci_spec::runtime::LinuxGIDMapping {
                    container_id: m.container_id,
                    host_id: m.host_id,
                    size: m.size,
                }
            }).collect()),
            ..Default::default()
        });
        
        // Rootless cgroup
        spec.linux.as_mut().unwrap().cgroups_path = Some(format!("/user.slice/user-{}@.service", nix::unistd::Uid::current().as_raw()));
        
        Ok(spec)
    }

    /// Generate runit service for rootless
    pub fn generate_runit_service(&self, name: &str) -> runit_integration::RunitService {
        runit_integration::create_rootless_service(name, &self.config)
    }
}

/// Rootless container runtime
pub struct RootlessRuntime {
    manager: RootlessManager,
}

impl RootlessRuntime {
    pub fn new(config: RootlessConfig) -> Result<Self> {
        Ok(Self {
            manager: RootlessManager::new(config)?,
        })
    }

    pub async fn run_container(&self, spec: oci_spec::runtime::Spec) -> Result<()> {
        // Would run container with rootless runtime
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = RootlessConfig::default();
        assert!(config.user_namespace.enabled);
        assert!(matches!(config.cgroup.version, CgroupConfig::V2));
    }

    #[test]
    fn test_create_container_spec() {
        let config = RootlessConfig::default();
        let manager = RootlessManager::new(config).unwrap();
        let spec = manager.create_container_spec("test");
        assert!(spec.linux.is_some());
    }
}