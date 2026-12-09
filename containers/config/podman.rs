//! Podman Configuration

use std::path::PathBuf;
use anyhow::Result;
use serde::{Deserialize, Serialize};

/// Podman configuration
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Config {
    pub engine: EngineConfig,
    pub containers: ContainersConfig,
    pub network: NetworkConfig,
    pub storage: StorageConfig,
    pub crio: CrioConfig,
    pub registries: RegistriesConfig,
    pub engine_service_destinations: std::collections::HashMap<String, String>,
    pub farm: FarmConfig,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct EngineConfig {
    pub cgroup_manager: String,
    pub events_logger: String,
    pub runtime: String,
    pub runtime_supports_json: bool,
    pub default_capabilities: Vec<String>,
    pub volume_plugins: std::collections::HashMap<String, VolumePluginConfig>,
    pub image_defaults: ImageDefaultsConfig,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct VolumePluginConfig {
    pub options: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ImageDefaultsConfig {
    pub read_only: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ContainersConfig {
    pub default_ipcns: String,
    pub default_netns: String,
    pub default_utsns: String,
    pub default_pidns: String,
    pub default_cgroupns: String,
    pub default_userns: String,
    pub env: Vec<String>,
    pub mounts: Vec<String>,
    pub dns: Vec<String>,
    pub dns_opt: Vec<String>,
    pub dns_search: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct NetworkConfig {
    pub network_backend: String,
    pub default_network: String,
    pub networks: std::collections::HashMap<String, NetworkDefinition>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct NetworkDefinition {
    pub driver: String,
    pub subnet: String,
    pub gateway: String,
    pub ipv6: bool,
    pub dns_enabled: bool,
    pub internal: bool,
    pub enable_ipv6: bool,
    pub options: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct StorageConfig {
    pub driver: String,
    pub graphroot: String,
    pub runroot: String,
    pub options: StorageOptions,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct StorageOptions {
    pub overlay: OverlayOptions,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct OverlayOptions {
    pub mount_program: String,
    pub mountopt: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CrioConfig {
    pub runtime: String,
    pub conmon: String,
    pub cni_config_dir: String,
    pub cni_plugin_dir: String,
    pub default_capabilities: Vec<String>,
    pub default_env: Vec<String>,
    pub log_level: String,
    pub log_tags: String,
    pub max_log_size: String,
    pub max_concurrent_downloads: u32,
    pub max_concurrent_uploads: u32,
    pub runtime_runtimes: std::collections::HashMap<String, RuntimeConfig>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RuntimeConfig {
    pub runtime_path: String,
    pub runtime_type: String,
    pub runtime_root: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RegistriesConfig {
    pub search: SearchConfig,
    pub insecure: InsecureConfig,
    pub block: BlockConfig,
    pub auth: std::collections::HashMap<String, AuthConfig>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SearchConfig {
    pub registries: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct InsecureConfig {
    pub registries: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct BlockConfig {
    pub registries: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AuthConfig {
    pub auth_file: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct FarmConfig {
    pub enabled: bool,
}

impl Default for Config {
    fn default() -> Self {
        let mut volume_plugins = std::collections::HashMap::new();
        volume_plugins.insert("local".to_string(), VolumePluginConfig {
            options: vec!["bind".to_string(), "rw".to_string(), "nodev".to_string(), "noexec".to_string(), "nosuid".to_string()],
        });

        let mut networks = std::collections::HashMap::new();
        networks.insert("podman".to_string(), NetworkDefinition {
            driver: "bridge".to_string(),
            subnet: "10.88.0.0/16".to_string(),
            gateway: "10.88.0.1".to_string(),
            ipv6: false,
            dns_enabled: true,
            internal: false,
            enable_ipv6: false,
            options: vec!["enable_icc=true".to_string()],
        });

        let mut runtime_runtimes = std::collections::HashMap::new();
        runtime_runtimes.insert("crun".to_string(), RuntimeConfig {
            runtime_path: "/usr/bin/crun".to_string(),
            runtime_type: "oci".to_string(),
            runtime_root: "/run/user/1000/crun".to_string(),
        });
        runtime_runtimes.insert("youki".to_string(), RuntimeConfig {
            runtime_path: "/usr/bin/youki".to_string(),
            runtime_type: "oci".to_string(),
            runtime_root: "/run/user/1000/youki".to_string(),
        });
        runtime_runtimes.insert("wasmtime".to_string(), RuntimeConfig {
            runtime_path: "/usr/bin/wasmtime".to_string(),
            runtime_type: "oci".to_string(),
            runtime_root: "/run/user/1000/wasmtime".to_string(),
        });

        let mut auth = std::collections::HashMap::new();
        auth.insert("registry.rustos.local".to_string(), AuthConfig {
            auth_file: "/home/user/.config/containers/auth.json".to_string(),
        });

        Self {
            engine: EngineConfig {
                cgroup_manager: "cgroupfs".to_string(),
                events_logger: "file".to_string(),
                runtime: "crun".to_string(),
                runtime_supports_json: true,
                default_capabilities: vec![
                    "CHOWN".to_string(), "DAC_OVERRIDE".to_string(), "FSETID".to_string(),
                    "FOWNER".to_string(), "MKNOD".to_string(), "NET_RAW".to_string(),
                    "SETGID".to_string(), "SETUID".to_string(), "SETCAP".to_string(),
                    "SETFCAP".to_string(), "SETPCAP".to_string(), "NET_BIND_SERVICE".to_string(),
                    "SYS_CHROOT".to_string(), "KILL".to_string(), "AUDIT_WRITE".to_string(),
                ],
                volume_plugins,
                image_defaults: ImageDefaultsConfig {
                    read_only: false,
                },
            },
            containers: ContainersConfig {
                default_ipcns: "private".to_string(),
                default_netns: "bridge".to_string(),
                default_utsns: "private".to_string(),
                default_pidns: "private".to_string(),
                default_cgroupns: "private".to_string(),
                default_userns: "auto".to_string(),
                env: vec![
                    "PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin".to_string(),
                    "TERM=xterm".to_string(),
                ],
                mounts: vec![
                    "type=bind,source=/etc/resolv.conf,destination=/etc/resolv.conf,ro=true".to_string(),
                    "type=bind,source=/etc/hosts,destination=/etc/hosts,ro=true".to_string(),
                ],
                dns: vec!["1.1.1.1".to_string(), "8.8.8.8".to_string()],
                dns_opt: vec!["ndots:2".to_string()],
                dns_search: vec!["local".to_string()],
            },
            network: NetworkConfig {
                network_backend: "netavark".to_string(),
                default_network: "podman".to_string(),
                networks,
            },
            storage: StorageConfig {
                driver: "overlay".to_string(),
                graphroot: "/home/user/.local/share/containers/storage".to_string(),
                runroot: "/run/user/1000/containers".to_string(),
                options: StorageOptions {
                    overlay: OverlayOptions {
                        mount_program: "/usr/bin/fuse-overlayfs".to_string(),
                        mountopt: "nodev,metacopy=on".to_string(),
                    },
                },
            },
            crio: CrioConfig {
                runtime: "crun".to_string(),
                conmon: "/usr/bin/conmon".to_string(),
                cni_config_dir: "/etc/cni/net.d".to_string(),
                cni_plugin_dir: "/usr/libexec/cni".to_string(),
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
                log_tags: "regex:.*".to_string(),
                max_log_size: "10m".to_string(),
                max_concurrent_downloads: 3,
                max_concurrent_uploads: 3,
                runtime_runtimes,
            },
            registries: RegistriesConfig {
                search: SearchConfig {
                    registries: vec![
                        "docker.io".to_string(),
                        "ghcr.io".to_string(),
                        "quay.io".to_string(),
                        "registry.rustos.local".to_string(),
                    ],
                },
                insecure: InsecureConfig {
                    registries: vec!["registry.rustos.local".to_string()],
                },
                block: BlockConfig {
                    registries: vec![],
                },
                auth,
            },
            engine_service_destinations: {
                let mut m = std::collections::HashMap::new();
                m.insert("podman.sock".to_string(), "/run/user/1000/podman/podman.sock".to_string());
                m.insert("docker.sock".to_string(), "/run/user/1000/podman/docker.sock".to_string());
                m
            },
            farm: FarmConfig {
                enabled: false,
            },
        }
    }
}

/// Load Podman configuration from file
pub fn load_config(path: &PathBuf) -> Result<Config> {
    let content = std::fs::read_to_string(path)?;
    let config: Config = toml::from_str(&content)?;
    Ok(config)
}

/// Save Podman configuration to file
pub fn save_config(config: &Config, path: &PathBuf) -> Result<()> {
    let content = toml::to_string_pretty(config)?;
    std::fs::write(path, content)?;
    Ok(())
}

/// Generate default Podman configuration
pub fn generate_default_config() -> String {
    let config = Config::default();
    toml::to_string_pretty(&config).unwrap()
}