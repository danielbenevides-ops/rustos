//! CRI-O Integration for Kubernetes
//! Implements the Kubernetes Container Runtime Interface (CRI)

pub mod config;
pub mod runtime;
pub mod image;
pub mod sandbox;
pub mod container;
pub mod network;
pub mod metrics;
pub mod runit_integration;

use std::path::PathBuf;
use anyhow::Result;
use tracing::info;

/// CRI-O configuration
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct CrioConfig {
    pub runtime: RuntimeConfig,
    pub image: ImageConfig,
    pub network: NetworkConfig,
    pub storage: StorageConfig,
    pub metrics: MetricsConfig,
    pub runit: RunitConfig,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct RuntimeConfig {
    pub default_runtime: String,
    pub runtimes: std::collections::HashMap<String, Runtime>,
    pub conmon: String,
    pub cgroup_manager: String,
    pub selinux: bool,
    pub seccomp_profile: String,
    pub default_capabilities: Vec<String>,
    pub default_env: Vec<String>,
    pub log_level: String,
    pub max_log_size: String,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct Runtime {
    pub runtime_path: String,
    pub runtime_type: String,
    pub runtime_root: String,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct ImageConfig {
    pub default_transport: String,
    pub pause_image: String,
    pub signature_policy: String,
    pub registries: Vec<String>,
    pub insecure_registries: Vec<String>,
    pub blocked_registries: Vec<String>,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct NetworkConfig {
    pub plugin_dirs: Vec<String>,
    pub config_dir: String,
    pub default_network: String,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct StorageConfig {
    pub driver: String,
    pub graph_root: String,
    pub run_root: String,
    pub options: std::collections::HashMap<String, String>,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct MetricsConfig {
    pub enabled: bool,
    pub port: u16,
    pub path: String,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct RunitConfig {
    pub sv_dir: String,
    pub service_dir: String,
}

impl Default for CrioConfig {
    fn default() -> Self {
        let mut runtimes = std::collections::HashMap::new();
        runtimes.insert("crun".to_string(), Runtime {
            runtime_path: "/usr/bin/crun".to_string(),
            runtime_type: "oci".to_string(),
            runtime_root: "/run/user/1000/crun".to_string(),
        });
        runtimes.insert("youki".to_string(), Runtime {
            runtime_path: "/usr/bin/youki".to_string(),
            runtime_type: "oci".to_string(),
            runtime_root: "/run/user/1000/youki".to_string(),
        });
        runtimes.insert("wasmtime".to_string(), Runtime {
            runtime_path: "/usr/bin/wasmtime".to_string(),
            runtime_type: "oci".to_string(),
            runtime_root: "/run/user/1000/wasmtime".to_string(),
        });

        let mut options = std::collections::HashMap::new();
        options.insert("mount_program".to_string(), "/usr/bin/fuse-overlayfs".to_string());
        options.insert("mountopt".to_string(), "nodev,metacopy=on".to_string());

        Self {
            runtime: RuntimeConfig {
                default_runtime: "crun".to_string(),
                runtimes,
                conmon: "/usr/bin/conmon".to_string(),
                cgroup_manager: "cgroupfs".to_string(),
                selinux: false,
                seccomp_profile: "/etc/containers/seccomp.json".to_string(),
                default_capabilities: vec![
                    "CHOWN".to_string(), "DAC_OVERRIDE".to_string(), "FSETID".to_string(),
                    "FOWNER".to_string(), "MKNOD".to_string(), "NET_RAW".to_string(),
                    "SETGID".to_string(), "SETUID".to_string(), "SETCAP".to_string(),
                    "SETFCAP".to_string(), "SETPCAP".to_string(), "NET_BIND_SERVICE".to_string(),
                    "SYS_CHROOT".to_string(), "KILL".to_string(), "AUDIT_WRITE".to_string(),
                ],
                default_env: vec![
                    "PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin".to_string(),
                ],
                log_level: "info".to_string(),
                max_log_size: "10m".to_string(),
            },
            image: ImageConfig {
                default_transport: "docker://".to_string(),
                pause_image: "registry.k8s.io/pause:3.9".to_string(),
                signature_policy: "/etc/containers/policy.json".to_string(),
                registries: vec![
                    "docker.io".to_string(),
                    "ghcr.io".to_string(),
                    "quay.io".to_string(),
                    "registry.rustos.local".to_string(),
                ],
                insecure_registries: vec!["registry.rustos.local".to_string()],
                blocked_registries: vec![],
            },
            network: NetworkConfig {
                plugin_dirs: vec!["/opt/cni/bin".to_string(), "/usr/libexec/cni".to_string()],
                config_dir: "/etc/cni/net.d".to_string(),
                default_network: "podman".to_string(),
            },
            storage: StorageConfig {
                driver: "overlay".to_string(),
                graph_root: "/home/user/.local/share/containers/storage".to_string(),
                run_root: "/run/user/1000/containers/storage".to_string(),
                options,
            },
            metrics: MetricsConfig {
                enabled: true,
                port: 9090,
                path: "/metrics".to_string(),
            },
            runit: RunitConfig {
                sv_dir: "/etc/runit/sv".to_string(),
                service_dir: "/run/runit/service".to_string(),
            },
        }
    }
}

/// CRI-O server
pub struct CrioServer {
    config: CrioConfig,
    runtime_manager: runtime::RuntimeManager,
    image_manager: image::ImageManager,
    sandbox_manager: sandbox::SandboxManager,
    container_manager: container::ContainerManager,
    network_manager: network::NetworkManager,
}

impl CrioServer {
    pub fn new(config: CrioConfig) -> Result<Self> {
        let runtime_manager = runtime::RuntimeManager::new(&config.runtime)?;
        let image_manager = image::ImageManager::new(&config.image)?;
        let sandbox_manager = sandbox::SandboxManager::new(&config.network)?;
        let container_manager = container::ContainerManager::new()?;
        let network_manager = network::NetworkManager::new(&config.network)?;

        Ok(Self {
            config,
            runtime_manager,
            image_manager,
            sandbox_manager,
            container_manager,
            network_manager,
        })
    }

    /// Start the CRI-O server
    pub async fn start(&self) -> Result<()> {
        info!("Starting CRI-O server");

        // Setup runtimes
        self.runtime_manager.setup().await?;

        // Setup network
        self.network_manager.setup().await?;

        // Start gRPC server
        self.start_grpc_server().await?;

        // Start metrics server
        if self.config.metrics.enabled {
            self.start_metrics_server().await?;
        }

        info!("CRI-O server started");
        Ok(())
    }

    async fn start_grpc_server(&self) -> Result<()> {
        // This would start the actual CRI gRPC server
        // For now, just log
        info!("CRI gRPC server would start on unix:///run/crio/crio.sock");
        Ok(())
    }

    async fn start_metrics_server(&self) -> Result<()> {
        info!("Metrics server would start on :{}", self.config.metrics.port);
        Ok(())
    }

    /// Generate runit service
    pub fn generate_runit_service(&self) -> runit_integration::RunitService {
        runit_integration::create_crio_service(&self.config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = CrioConfig::default();
        assert_eq!(config.runtime.default_runtime, "crun");
        assert!(config.runtime.runtimes.contains_key("crun"));
        assert!(config.runtime.runtimes.contains_key("youki"));
        assert!(config.runtime.runtimes.contains_key("wasmtime"));
    }
}