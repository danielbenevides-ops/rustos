//! containerd Configuration

use std::path::PathBuf;
use anyhow::Result;
use serde::{Deserialize, Serialize};

/// containerd configuration
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Config {
    pub version: u32,
    pub root: PathBuf,
    pub state: PathBuf,
    pub grpc: GrpcConfig,
    pub debug: DebugConfig,
    pub metrics: MetricsConfig,
    pub plugins: PluginsConfig,
    pub proxy_plugins: std::collections::HashMap<String, ProxyPluginConfig>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct GrpcConfig {
    pub address: String,
    pub uid: u32,
    pub gid: u32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DebugConfig {
    pub address: String,
    pub level: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MetricsConfig {
    pub address: String,
    pub grpc_histogram: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PluginsConfig {
    pub cri: Option<CriPluginConfig>,
    pub snapshotter: Option<SnapshotterPluginConfig>,
    pub metadata: Option<MetadataPluginConfig>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CriPluginConfig {
    pub disable_tcp_service: bool,
    pub stream_server_address: String,
    pub stream_server_port: String,
    pub enable_selinux: bool,
    pub sandbox_image: String,
    pub stats_collect_period: u32,
    pub containerd: Option<CriContainerdConfig>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CriContainerdConfig {
    pub snapshotter: String,
    pub default_runtime_name: String,
    pub runtimes: std::collections::HashMap<String, RuntimeConfig>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RuntimeConfig {
    pub runtime_type: String,
    pub options: RuntimeOptions,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RuntimeOptions {
    pub systemd_cgroup: bool,
    pub binary_name: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SnapshotterPluginConfig {
    pub root_path: PathBuf,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MetadataPluginConfig {
    pub content_sharing_policy: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ProxyPluginConfig {
    pub r#type: String,
    pub address: String,
}

impl Default for Config {
    fn default() -> Self {
        let mut runtimes = std::collections::HashMap::new();
        runtimes.insert("runc".to_string(), RuntimeConfig {
            runtime_type: "io.containerd.runc.v2".to_string(),
            options: RuntimeOptions {
                systemd_cgroup: false,
                binary_name: "runc".to_string(),
            },
        });
        runtimes.insert("crun".to_string(), RuntimeConfig {
            runtime_type: "io.containerd.runc.v2".to_string(),
            options: RuntimeOptions {
                systemd_cgroup: false,
                binary_name: "crun".to_string(),
            },
        });
        runtimes.insert("youki".to_string(), RuntimeConfig {
            runtime_type: "io.containerd.runc.v2".to_string(),
            options: RuntimeOptions {
                systemd_cgroup: false,
                binary_name: "youki".to_string(),
            },
        });
        runtimes.insert("wasmtime".to_string(), RuntimeConfig {
            runtime_type: "io.containerd.wasmtime.v1".to_string(),
            options: RuntimeOptions {
                systemd_cgroup: false,
                binary_name: "wasmtime".to_string(),
            },
        });

        let mut proxy_plugins = std::collections::HashMap::new();
        proxy_plugins.insert("fuse-overlayfs".to_string(), ProxyPluginConfig {
            r#type: "snapshot".to_string(),
            address: "/run/user/1000/fuse-overlayfs.sock".to_string(),
        });

        Self {
            version: 2,
            root: "/run/user/1000/containerd".into(),
            state: "/run/user/1000/containerd".into(),
            grpc: GrpcConfig {
                address: "/run/user/1000/containerd/containerd.sock".to_string(),
                uid: 1000,
                gid: 1000,
            },
            debug: DebugConfig {
                address: "127.0.0.1:1339".to_string(),
                level: "info".to_string(),
            },
            metrics: MetricsConfig {
                address: "127.0.0.1:1338".to_string(),
                grpc_histogram: false,
            },
            plugins: PluginsConfig {
                cri: Some(CriPluginConfig {
                    disable_tcp_service: true,
                    stream_server_address: "127.0.0.1".to_string(),
                    stream_server_port: "0".to_string(),
                    enable_selinux: false,
                    sandbox_image: "registry.k8s.io/pause:3.9".to_string(),
                    stats_collect_period: 10,
                    containerd: Some(CriContainerdConfig {
                        snapshotter: "overlayfs".to_string(),
                        default_runtime_name: "runc".to_string(),
                        runtimes,
                    }),
                }),
                snapshotter: Some(SnapshotterPluginConfig {
                    root_path: "/run/user/1000/containerd/snapshots".into(),
                }),
                metadata: Some(MetadataPluginConfig {
                    content_sharing_policy: "shared".to_string(),
                }),
            },
            proxy_plugins,
        }
    }
}

/// Load containerd configuration from file
pub fn load_config(path: &PathBuf) -> Result<Config> {
    let content = std::fs::read_to_string(path)?;
    let config: Config = toml::from_str(&content)?;
    Ok(config)
}

/// Save containerd configuration to file
pub fn save_config(config: &Config, path: &PathBuf) -> Result<()> {
    let content = toml::to_string_pretty(config)?;
    std::fs::write(path, content)?;
    Ok(())
}

/// Generate default containerd configuration
pub fn generate_default_config() -> String {
    let config = Config::default();
    toml::to_string_pretty(&config).unwrap()
}