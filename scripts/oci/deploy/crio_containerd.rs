#!/usr/bin/env rust
//! CRI-O and containerd Integration
//! Configuration generators and runtime integration for Kubernetes CRI

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use serde::{Deserialize, Serialize};
use anyhow::{Result, Context};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrioConfig {
    pub storage: CrioStorage,
    pub runtime: CrioRuntime,
    pub network: CrioNetwork,
    pub registry: CrioRegistry,
    pub metrics: CrioMetrics,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrioStorage {
    pub driver: String,
    pub graph_root: String,
    pub run_root: String,
    pub options: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrioRuntime {
    pub default_runtime: String,
    pub runtimes: HashMap<String, CrioRuntimeConfig>,
    pub conmon: String,
    pub conmon_cgroup: String,
    pub cgroup_manager: String,
    pub hooks_dir: Vec<String>,
    pub default_capabilities: Vec<String>,
    pub default_sysctls: Vec<String>,
    pub default_ulimits: Vec<String>,
    pub pids_limit: u64,
    pub log_level: String,
    pub log_size_max: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrioRuntimeConfig {
    pub runtime_path: String,
    pub runtime_type: String,
    pub runtime_root: String,
    pub allowed_annotations: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrioNetwork {
    pub plugin_dirs: Vec<String>,
    pub config_dir: String,
    pub cni_default_network: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrioRegistry {
    pub configs: HashMap<String, CrioRegistryConfig>,
    pub mirrors: HashMap<String, Vec<CrioMirror>>,
    pub insecure_registries: Vec<String>,
    pub blocked_registries: Vec<String>,
    pub allowed_registries: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrioRegistryConfig {
    pub auth: Option<CrioAuth>,
    pub tls_verify: bool,
    pub credentials: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrioAuth {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrioMirror {
    pub location: String,
    pub insecure: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrioMetrics {
    pub enable: bool,
    pub port: u16,
    pub path: String,
}

impl Default for CrioConfig {
    fn default() -> Self {
        let mut runtimes = HashMap::new();
        runtimes.insert("runc".to_string(), CrioRuntimeConfig {
            runtime_path: "/usr/bin/runc".to_string(),
            runtime_type: "oci".to_string(),
            runtime_root: "/run/runc".to_string(),
            allowed_annotations: vec!["io.kubernetes.cri-o.*".to_string()],
        });
        runtimes.insert("crun".to_string(), CrioRuntimeConfig {
            runtime_path: "/usr/bin/crun".to_string(),
            runtime_type: "oci".to_string(),
            runtime_root: "/run/crun".to_string(),
            allowed_annotations: vec!["io.kubernetes.cri-o.*".to_string()],
        });
        runtimes.insert("kata".to_string(), CrioRuntimeConfig {
            runtime_path: "/usr/bin/kata-runtime".to_string(),
            runtime_type: "vm".to_string(),
            runtime_root: "/run/kata".to_string(),
            allowed_annotations: vec!["io.kubernetes.cri-o.*".to_string(), "io.katacontainers.*".to_string()],
        });

        let mut mirrors = HashMap::new();
        mirrors.insert("docker.io".to_string(), vec![
            CrioMirror { location: "registry-1.docker.io".to_string(), insecure: false },
            CrioMirror { location: "docker.io".to_string(), insecure: false },
        ]);
        mirrors.insert("ghcr.io".to_string(), vec![
            CrioMirror { location: "ghcr.io".to_string(), insecure: false },
        ]);

        Self {
            storage: CrioStorage {
                driver: "overlay".to_string(),
                graph_root: "/var/lib/containers/storage".to_string(),
                run_root: "/run/containers/storage".to_string(),
                options: vec!["overlay.mount_program=/usr/bin/fuse-overlayfs".to_string()],
            },
            runtime: CrioRuntime {
                default_runtime: "runc".to_string(),
                runtimes,
                conmon: "/usr/bin/conmon".to_string(),
                conmon_cgroup: "pod".to_string(),
                cgroup_manager: "cgroupfs".to_string(),
                hooks_dir: vec!["/usr/share/containers/oci/hooks.d".to_string()],
                default_capabilities: vec![
                    "CHOWN".to_string(), "DAC_OVERRIDE".to_string(), "FSETID".to_string(),
                    "FOWNER".to_string(), "SETGID".to_string(), "SETUID".to_string(),
                    "SETPCAP".to_string(), "NET_BIND_SERVICE".to_string(), "KILL".to_string(),
                ],
                default_sysctls: vec![],
                default_ulimits: vec!["nofile=1024:1024".to_string()],
                pids_limit: 1024,
                log_level: "info".to_string(),
                log_size_max: -1,
            },
            network: CrioNetwork {
                plugin_dirs: vec!["/usr/libexec/cni".to_string(), "/opt/cni/bin".to_string()],
                config_dir: "/etc/cni/net.d".to_string(),
                cni_default_network: "cni-default".to_string(),
            },
            registry: CrioRegistry {
                configs: HashMap::new(),
                mirrors,
                insecure_registries: vec![],
                blocked_registries: vec![],
                allowed_registries: vec![],
            },
            metrics: CrioMetrics {
                enable: true,
                port: 9090,
                path: "/metrics".to_string(),
            },
        }
    }
}

impl CrioConfig {
    pub fn to_toml(&self) -> Result<String> {
        Ok(toml::to_string_pretty(self)?)
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let content = self.to_toml()?;
        std::fs::write(path, content)?;
        Ok(())
    }

    pub fn with_registry_auth(mut self, registry: &str, username: &str, password: &str) -> Self {
        self.registry.configs.insert(registry.to_string(), CrioRegistryConfig {
            auth: Some(CrioAuth { username: username.to_string(), password: password.to_string() }),
            tls_verify: true,
            credentials: None,
        });
        self
    }

    pub fn with_insecure_registry(mut self, registry: &str) -> Self {
        self.registry.insecure_registries.push(registry.to_string());
        self
    }

    pub fn with_runtime(mut self, name: &str, path: &str, runtime_type: &str) -> Self {
        self.runtime.runtimes.insert(name.to_string(), CrioRuntimeConfig {
            runtime_path: path.to_string(),
            runtime_type: runtime_type.to_string(),
            runtime_root: format!("/run/{}", name),
            allowed_annotations: vec!["io.kubernetes.cri-o.*".to_string()],
        });
        self
    }

    pub fn with_cgroup_v2(mut self) -> Self {
        self.runtime.cgroup_manager = "systemd".to_string();
        self.runtime.conmon_cgroup = "pod".to_string();
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerdConfig {
    pub version: u32,
    pub root: String,
    pub state: String,
    pub grpc: ContainerdGrpc,
    pub debug: ContainerdDebug,
    pub metrics: ContainerdMetrics,
    pub cgroup: ContainerdCgroup,
    pub plugins: ContainerdPlugins,
    pub proxy_plugins: HashMap<String, ContainerdProxyPlugin>,
    pub timeouts: ContainerdTimeouts,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerdGrpc {
    pub address: String,
    pub uid: u32,
    pub gid: u32,
    pub max_recv_message_size: u32,
    pub max_send_message_size: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerdDebug {
    pub address: String,
    pub uid: u32,
    pub gid: u32,
    pub level: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerdMetrics {
    pub address: String,
    pub grpc_histogram: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerdCgroup {
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerdPlugins {
    pub io_containerd_gc_v1_scheduler: ContainerdGcPlugin,
    pub io_containerd_grpc_v1_cri: ContainerdCriPlugin,
    pub io_containerd_internal_v1_restart: ContainerdRestartPlugin,
    pub io_containerd_internal_v1_opt: ContainerdOptPlugin,
    pub io_containerd_metadata_v1_bolt: ContainerdMetadataPlugin,
    pub io_containerd_monitor_v1_cgroups: ContainerdCgroupsMonitorPlugin,
    pub io_containerd_runtime_v1_linux: ContainerdLinuxRuntimePlugin,
    pub io_containerd_runtime_v2_task: ContainerdTaskPlugin,
    pub io_containerd_service_v1_introspection: ContainerdIntrospectionPlugin,
    pub io_containerd_snapshotter_v1_overlayfs: ContainerdOverlayfsPlugin,
    pub io_containerd_snapshotter_v1_native: ContainerdNativePlugin,
    pub io_containerd_transfer_v1_local: ContainerdLocalTransferPlugin,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerdGcPlugin {
    pub pause_threshold: f64,
    pub deletion_threshold: u32,
    pub mutation_threshold: u32,
    pub schedule: ContainerdGcSchedule,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerdGcSchedule {
    pub duration: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerdCriPlugin {
    pub disable_tcp_service: bool,
    pub stream_server_address: String,
    pub stream_server_port: String,
    pub enable_selinux: bool,
    pub sandbox_image: String,
    pub stats_collect_period: String,
    pub systemd_cgroup: bool,
    pub enable_unprivileged_ports: bool,
    pub enable_unprivileged_icmp: bool,
    pub restrict_oom_score_adj: bool,
    pub max_container_log_line_size: u32,
    pub disable_apparmor: bool,
    pub disable_proc_mount: bool,
    pub tolerations: Vec<String>,
    pub registry: ContainerdRegistryConfig,
    pub container_runtimes: HashMap<String, ContainerdRuntime>,
    pub image_decryption: ContainerdImageDecryption,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerdRegistryConfig {
    pub config_path: String,
    pub mirrors: HashMap<String, Vec<ContainerdMirror>>,
    pub configs: HashMap<String, ContainerdRegistryAuth>,
    pub auths: HashMap<String, ContainerdAuth>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerdMirror {
    pub endpoint: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerdRegistryAuth {
    pub auth: Option<ContainerdAuth>,
    pub tls: ContainerdTlsConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerdAuth {
    pub username: String,
    pub password: String,
    pub auth: String,
    pub identity_token: String,
    pub registry_token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerdTlsConfig {
    pub insecure_skip_verify: bool,
    pub cert_file: String,
    pub key_file: String,
    pub ca_file: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerdRuntime {
    pub runtime_type: String,
    pub runtime_engine: String,
    pub runtime_root: String,
    pub privileged_without_host_devices: bool,
    pub base_runtime_spec: String,
    pub annotations: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerdImageDecryption {
    pub key_model: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerdRestartPlugin {
    pub interval: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerdOptPlugin {
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerdMetadataPlugin {
    pub content_sharing_policy: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerdCgroupsMonitorPlugin {}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerdLinuxRuntimePlugin {
    pub shim: String,
    pub shim_debug: bool,
    pub runtime: String,
    pub runtime_root: String,
    pub no_shim: bool,
    pub runtime_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerdTaskPlugin {
    pub platforms: Vec<String>,
    pub sched_core: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerdIntrospectionPlugin {}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerdOverlayfsPlugin {
    pub root_path: String,
    pub upperdir_label: bool,
    pub mount_options: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerdNativePlugin {
    pub root_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerdLocalTransferPlugin {}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerdProxyPlugin {
    pub type_: String,
    pub address: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerdTimeouts {
    pub io_containerd_timeout_grpc_connect: String,
    pub io_containerd_timeout_grpc_idle: String,
    pub io_containerd_timeout_grpc: String,
}

impl Default for ContainerdConfig {
    fn default() -> Self {
        let mut runtimes = HashMap::new();
        runtimes.insert("runc".to_string(), ContainerdRuntime {
            runtime_type: "io.containerd.runc.v2".to_string(),
            runtime_engine: "".to_string(),
            runtime_root: "".to_string(),
            privileged_without_host_devices: false,
            base_runtime_spec: "".to_string(),
            annotations: vec![],
        });
        runtimes.insert("io.containerd.runc.v2".to_string(), ContainerdRuntime {
            runtime_type: "io.containerd.runc.v2".to_string(),
            runtime_engine: "".to_string(),
            runtime_root: "".to_string(),
            privileged_without_host_devices: false,
            base_runtime_spec: "".to_string(),
            annotations: vec![],
        });

        Self {
            version: 2,
            root: "/var/lib/containerd".to_string(),
            state: "/run/containerd".to_string(),
            grpc: ContainerdGrpc {
                address: "/run/containerd/containerd.sock".to_string(),
                uid: 0,
                gid: 0,
                max_recv_message_size: 16 * 1024 * 1024,
                max_send_message_size: 16 * 1024 * 1024,
            },
            debug: ContainerdDebug {
                address: "/run/containerd/debug.sock".to_string(),
                uid: 0,
                gid: 0,
                level: "info".to_string(),
            },
            metrics: ContainerdMetrics {
                address: "127.0.0.1:9090".to_string(),
                grpc_histogram: true,
            },
            cgroup: ContainerdCgroup {
                path: "".to_string(),
            },
            plugins: ContainerdPlugins {
                io_containerd_gc_v1_scheduler: ContainerdGcPlugin {
                    pause_threshold: 0.02,
                    deletion_threshold: 0,
                    mutation_threshold: 100,
                    schedule: ContainerdGcSchedule { duration: "1m".to_string() },
                },
                io_containerd_grpc_v1_cri: ContainerdCriPlugin {
                    disable_tcp_service: true,
                    stream_server_address: "127.0.0.1".to_string(),
                    stream_server_port: "0".to_string(),
                    enable_selinux: false,
                    sandbox_image: "registry.k8s.io/pause:3.9".to_string(),
                    stats_collect_period: "10s".to_string(),
                    systemd_cgroup: true,
                    enable_unprivileged_ports: false,
                    enable_unprivileged_icmp: false,
                    restrict_oom_score_adj: true,
                    max_container_log_line_size: 16384,
                    disable_apparmor: false,
                    disable_proc_mount: false,
                    tolerations: vec![],
                    registry: ContainerdRegistryConfig {
                        config_path: "/etc/containerd/certs.d".to_string(),
                        mirrors: HashMap::new(),
                        configs: HashMap::new(),
                        auths: HashMap::new(),
                    },
                    container_runtimes: runtimes,
                    image_decryption: ContainerdImageDecryption {
                        key_model: "node".to_string(),
                    },
                },
                io_containerd_internal_v1_restart: ContainerdRestartPlugin {
                    interval: "10s".to_string(),
                },
                io_containerd_internal_v1_opt: ContainerdOptPlugin {
                    path: "/opt/containerd".to_string(),
                },
                io_containerd_metadata_v1_bolt: ContainerdMetadataPlugin {
                    content_sharing_policy: "shared".to_string(),
                },
                io_containerd_monitor_v1_cgroups: ContainerdCgroupsMonitorPlugin {},
                io_containerd_runtime_v1_linux: ContainerdLinuxRuntimePlugin {
                    shim: "containerd-shim-runc-v2".to_string(),
                    shim_debug: false,
                    runtime: "runc".to_string(),
                    runtime_root: "".to_string(),
                    no_shim: false,
                    runtime_type: "io.containerd.runc.v2".to_string(),
                },
                io_containerd_runtime_v2_task: ContainerdTaskPlugin {
                    platforms: vec!["linux/amd64".to_string(), "linux/arm64".to_string()],
                    sched_core: false,
                },
                io_containerd_service_v1_introspection: ContainerdIntrospectionPlugin {},
                io_containerd_snapshotter_v1_overlayfs: ContainerdOverlayfsPlugin {
                    root_path: "/var/lib/containerd/io.containerd.snapshotter.v1.overlayfs".to_string(),
                    upperdir_label: true,
                    mount_options: vec!["nodev".to_string()],
                },
                io_containerd_snapshotter_v1_native: ContainerdNativePlugin {
                    root_path: "/var/lib/containerd/io.containerd.snapshotter.v1.native".to_string(),
                },
                io_containerd_transfer_v1_local: ContainerdLocalTransferPlugin {},
            },
            proxy_plugins: HashMap::new(),
            timeouts: ContainerdTimeouts {
                io_containerd_timeout_grpc_connect: "10s".to_string(),
                io_containerd_timeout_grpc_idle: "30s".to_string(),
                io_containerd_timeout_grpc: "60s".to_string(),
            },
        }
    }
}

impl ContainerdConfig {
    pub fn to_toml(&self) -> Result<String> {
        Ok(toml::to_string_pretty(self)?)
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let content = self.to_toml()?;
        std::fs::write(path, content)?;
        Ok(())
    }

    pub fn with_systemd_cgroup(mut self) -> Self {
        self.plugins.io_containerd_grpc_v1_cri.systemd_cgroup = true;
        self
    }

    pub fn with_sandbox_image(mut self, image: &str) -> Self {
        self.plugins.io_containerd_grpc_v1_cri.sandbox_image = image.to_string();
        self
    }

    pub fn with_registry_mirror(mut self, registry: &str, endpoints: Vec<String>) -> Self {
        self.plugins.io_containerd_grpc_v1_cri.registry.mirrors.insert(
            registry.to_string(),
            endpoints.into_iter().map(|e| ContainerdMirror { endpoint: vec![e] }).collect()
        );
        self
    }

    pub fn with_runtime(mut self, name: &str, runtime_type: &str) -> Self {
        self.plugins.io_containerd_grpc_v1_cri.container_runtimes.insert(name.to_string(), ContainerdRuntime {
            runtime_type: runtime_type.to_string(),
            runtime_engine: "".to_string(),
            runtime_root: "".to_string(),
            privileged_without_host_devices: false,
            base_runtime_spec: "".to_string(),
            annotations: vec![],
        });
        self
    }

    pub fn with_insecure_registry(mut self, registry: &str) -> Self {
        self.plugins.io_containerd_grpc_v1_cri.registry.configs.insert(registry.to_string(), ContainerdRegistryAuth {
            auth: None,
            tls: ContainerdTlsConfig {
                insecure_skip_verify: true,
                cert_file: "".to_string(),
                key_file: "".to_string(),
                ca_file: "".to_string(),
            },
        });
        self
    }
}

pub struct CriIntegration {
    config_dir: PathBuf,
}

impl CriIntegration {
    pub fn new(config_dir: PathBuf) -> Self {
        Self { config_dir }
    }

    pub fn generate_crio_config(&self, config: CrioConfig) -> Result<()> {
        let path = self.config_dir.join("crio.conf");
        config.save(&path)?;
        Ok(())
    }

    pub fn generate_containerd_config(&self, config: ContainerdConfig) -> Result<()> {
        let path = self.config_dir.join("config.toml");
        config.save(&path)?;
        Ok(())
    }

    pub fn generate_containerd_registry_config(&self, registry: &str, auth: Option<(&str, &str)>, tls_verify: bool) -> Result<()> {
        let certs_dir = self.config_dir.join("certs.d").join(registry);
        std::fs::create_dir_all(&certs_dir)?;

        let mut config = String::new();
        config.push_str(&format!("[host.\"https://{}\"]\n", registry));
        config.push_str(&format!("  capabilities = [\"pull\", \"resolve\"]\n"));
        config.push_str(&format!("  skip_verify = {}\n", !tls_verify));
        
        if let Some((user, pass)) = auth {
            let auth_str = base64::encode(format!("{}:{}", user, pass));
            config.push_str(&format!("  auth = \"{}\"\n", auth_str));
        }

        std::fs::write(certs_dir.join("hosts.toml"), config)?;
        Ok(())
    }

    pub fn create_crio_systemd_unit(&self) -> Result<String> {
        Ok(r#"[Unit]
Description=CRI-O Container Runtime
Documentation=https://github.com/cri-o/cri-o
After=network.target

[Service]
Type=notify
ExecStart=/usr/bin/crio
ExecReload=/bin/kill -HUP $MAINPID
TimeoutSec=0
Restart=on-failure
RestartSec=10
LimitNOFILE=1048576
LimitNPROC=infinity
LimitCORE=infinity
TasksMax=infinity
Delegate=yes
KillMode=process

[Install]
WantedBy=multi-user.target
"#.to_string())
    }

    pub fn create_containerd_systemd_unit(&self) -> Result<String> {
        Ok(r#"[Unit]
Description=containerd container runtime
Documentation=https://containerd.io
After=network.target dbus.service

[Service]
ExecStartPre=-/sbin/modprobe overlay
ExecStart=/usr/bin/containerd
Type=notify
Delegate=yes
KillMode=process
Restart=always
RestartSec=5
LimitNPROC=infinity
LimitCORE=infinity
LimitNOFILE=1048576
TasksMax=infinity
OOMScoreAdjust=-999

[Install]
WantedBy=multi-user.target
"#.to_string())
    }

    pub fn validate_crio_config(&self) -> Result<ValidationResult> {
        let path = self.config_dir.join("crio.conf");
        let mut cmd = Command::new("crio");
        cmd.args(["--config", path.to_str().unwrap(), "--validate"]);
        let output = cmd.output()?;
        
        Ok(ValidationResult {
            valid: output.status.success(),
            errors: if !output.status.success() {
                vec![String::from_utf8_lossy(&output.stderr).to_string()]
            } else {
                vec![]
            },
            warnings: vec![],
        })
    }

    pub fn validate_containerd_config(&self) -> Result<ValidationResult> {
        let path = self.config_dir.join("config.toml");
        let mut cmd = Command::new("containerd");
        cmd.args(["--config", path.to_str().unwrap(), "validate"]);
        let output = cmd.output()?;
        
        Ok(ValidationResult {
            valid: output.status.success(),
            errors: if !output.status.success() {
                vec![String::from_utf8_lossy(&output.stderr).to_string()]
            } else {
                vec![]
            },
            warnings: vec![],
        })
    }

    pub fn generate_kubernetes_cri_socket(&self, runtime: &str) -> String {
        match runtime {
            "crio" => "/var/run/crio/crio.sock".to_string(),
            "containerd" => "/run/containerd/containerd.sock".to_string(),
            _ => "/var/run/cri.sock".to_string(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ValidationResult {
    pub valid: bool,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

pub fn create_kubernetes_kubelet_config(cri_socket: &str) -> String {
    format!(r#"apiVersion: kubelet.config.k8s.io/v1beta1
kind: KubeletConfiguration
containerRuntimeEndpoint: "unix://{}"
cgroupDriver: systemd
runtimeRequestTimeout: "10m"
hairpinMode: promiscuous-bridge
serializeImagePulls: false
featureGates:
  RotateKubeletServerCertificate: true
  RuntimeClass: true
"#, cri_socket)
}

pub fn create_runtime_class(name: &str, handler: &str) -> String {
    format!(r#"apiVersion: node.k8s.io/v1
kind: RuntimeClass
metadata:
  name: {}
handler: {}
scheduling:
  nodeSelector:
    kubernetes.io/arch: amd64
  tolerations:
  - effect: NoSchedule
    key: node.kubernetes.io/runtime-class
    operator: Exists
"#, name, handler)
}

pub fn create_crio_runtime_class() -> String {
    create_runtime_class("runc", "runc")
}

pub fn create_kata_runtime_class() -> String {
    create_runtime_class("kata", "kata")
}

pub fn create_gvisor_runtime_class() -> String {
    create_runtime_class("gvisor", "runsc")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_crio_config_default() {
        let config = CrioConfig::default();
        assert_eq!(config.runtime.default_runtime, "runc");
        assert!(config.runtime.runtimes.contains_key("runc"));
    }

    #[test]
    fn test_containerd_config_default() {
        let config = ContainerdConfig::default();
        assert_eq!(config.version, 2);
        assert!(config.plugins.io_containerd_grpc_v1_cri.systemd_cgroup);
    }

    #[test]
    fn test_crio_with_registry_auth() {
        let config = CrioConfig::default().with_registry_auth("ghcr.io", "user", "pass");
        assert!(config.registry.configs.contains_key("ghcr.io"));
    }
}