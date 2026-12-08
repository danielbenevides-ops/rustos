//! Pod management for rustos-podman
//! Kubernetes-style pods with shared namespaces, infra container

pub mod infra;
mod state;

use rustos_runc_runtime::{Runtime, Container};
use rustos_runc_spec::{RustOSContainerSpec, load_spec};
use rustos_runc_namespace::NamespaceManager;
use rustos_runc_cgroup::CgroupManager;
use rustos_containerd_cni::CniService;
use rustos_containerd_images::ImageService;
use oci_spec::runtime::{Spec, LinuxNamespace, LinuxNamespaceType};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use anyhow::Result;
use tracing::{info, debug, error};
use uuid::Uuid;

/// Pod manager
pub struct PodManager {
    runtime: Arc<Runtime>,
    cni: Arc<CniService>,
    image_service: Arc<ImageService>,
    pods: Arc<RwLock<HashMap<String, Pod>>>,
    infra_image: String,
}

impl PodManager {
    pub fn new(
        runtime: Arc<Runtime>,
        cni: Arc<CniService>,
        image_service: Arc<ImageService>,
        infra_image: String,
    ) -> Self {
        Self {
            runtime,
            cni,
            image_service,
            pods: Arc::new(RwLock::new(HashMap::new())),
            infra_image,
        }
    }
    
    /// Create a new pod
    pub async fn create_pod(&self, spec: &PodSpec) -> Result<Pod> {
        let pod_id = spec.name.clone().unwrap_or_else(|| Uuid::new_v4().to_string());
        
        info!("Creating pod: {}", pod_id);
        
        // Create infra container spec
        let infra_spec = self.create_infra_spec(&pod_id, spec)?;
        
        // Create infra container
        let infra_container = self.runtime.create(&format!("{}-infra", pod_id), &infra_spec).await?;
        
        // Setup pod namespaces (shared with infra)
        let namespace_manager = NamespaceManager::new(spec.rootless);
        if let Some(linux) = infra_spec.linux() {
            if let Some(namespaces) = linux.namespaces() {
                namespace_manager.create_namespaces(namespaces)?;
            }
        }
        
        // Setup CNI network for pod
        let network_result = if let Some(network) = &spec.network {
            self.cni.setup_network(&pod_id, &infra_container.namespace_path(), network, &[]).await?
        } else {
            Default::default()
        };
        
        // Create pod
        let pod = Pod {
            id: pod_id.clone(),
            name: spec.name.clone(),
            infra_container_id: infra_container.id().to_string(),
            namespace_manager: Arc::new(std::sync::Mutex::new(namespace_manager)),
            network: network_result,
            containers: Arc::new(RwLock::new(HashMap::new())),
            spec: spec.clone(),
            created_at: chrono::Utc::now(),
            state: PodState::Created,
        };
        
        self.pods.write().await.insert(pod_id.clone(), pod.clone());
        
        // Start infra container
        self.runtime.start(&infra_container.id().to_string()).await?;
        
        Ok(pod)
    }
    
    /// Add container to pod
    pub async fn add_container(&self, pod_id: &str, spec: &ContainerSpec) -> Result<Container> {
        let pods = self.pods.read().await;
        let pod = pods.get(pod_id)
            .ok_or_else(|| anyhow::anyhow!("Pod not found: {}", pod_id))?;
        
        // Create container with pod's namespaces
        let container_spec = self.create_container_spec(pod, spec)?;
        
        let container = self.runtime.create(&spec.name.clone().unwrap_or_else(|| Uuid::new_v4().to_string()), &container_spec).await?;
        
        // Add to pod
        pod.containers.write().await.insert(container.id().to_string(), container.clone());
        
        // Start container
        self.runtime.start(&container.id().to_string()).await?;
        
        Ok(container)
    }
    
    /// Remove pod
    pub async fn remove_pod(&self, pod_id: &str, force: bool) -> Result<()> {
        let mut pods = self.pods.write().await;
        let pod = pods.remove(pod_id)
            .ok_or_else(|| anyhow::anyhow!("Pod not found: {}", pod_id))?;
        
        // Stop and remove all containers
        for (_, container) in pod.containers.write().await.drain() {
            if force || !container.is_running() {
                self.runtime.kill(&container.id().to_string(), nix::sys::signal::Signal::SIGKILL).await?;
            }
            self.runtime.delete(&container.id().to_string(), force).await?;
        }
        
        // Remove infra container
        self.runtime.delete(&pod.infra_container_id, force).await?;
        
        // Teardown CNI
        if !pod.network.interface.is_empty() {
            self.cni.teardown_network(&pod_id, &pod.namespace_manager.lock().unwrap().namespace_path(), &pod.spec.network.as_ref().unwrap()).await?;
        }
        
        info!("Removed pod: {}", pod_id);
        Ok(())
    }
    
    /// List pods
    pub async fn list_pods(&self) -> Vec<Pod> {
        self.pods.read().await.values().cloned().collect()
    }
    
    /// Get pod
    pub async fn get_pod(&self, pod_id: &str) -> Option<Pod> {
        self.pods.read().await.get(pod_id).cloned()
    }
    
    fn create_infra_spec(&self, pod_id: &str, spec: &PodSpec) -> Result<Spec> {
        let mut spec_builder = infra::create_infra_spec(pod_id, spec)?;
        
        // Configure shared namespaces
        if let Some(linux) = spec_builder.linux_mut() {
            let mut namespaces = vec![
                LinuxNamespaceBuilder::default().typ(LinuxNamespaceType::Pid).build()?,
                LinuxNamespaceBuilder::default().typ(LinuxNamespaceType::Network).build()?,
                LinuxNamespaceBuilder::default().typ(LinuxNamespaceType::Ipc).build()?,
                LinuxNamespaceBuilder::default().typ(LinuxNamespaceType::Uts).build()?,
            ];
            
            if spec.share_cgroup {
                namespaces.push(LinuxNamespaceBuilder::default().typ(LinuxNamespaceType::Cgroup).build()?);
            }
            
            linux.namespaces = Some(namespaces);
        }
        
        Ok(spec_builder)
    }
    
    fn create_container_spec(&self, pod: &Pod, spec: &ContainerSpec) -> Result<Spec> {
        // Create container spec that joins pod's namespaces
        let mut container_spec = load_spec(&spec.bundle.join("config.json"))?;
        
        // Join pod namespaces
        if let Some(linux) = container_spec.linux_mut() {
            let mut namespaces = vec![
                LinuxNamespaceBuilder::default()
                    .typ(LinuxNamespaceType::Pid)
                    .path(format!("/proc/{}/ns/pid", pod.infra_container_pid()))
                    .build()?,
                LinuxNamespaceBuilder::default()
                    .typ(LinuxNamespaceType::Network)
                    .path(format!("/proc/{}/ns/net", pod.infra_container_pid()))
                    .build()?,
                LinuxNamespaceBuilder::default()
                    .typ(LinuxNamespaceType::Ipc)
                    .path(format!("/proc/{}/ns/ipc", pod.infra_container_pid()))
                    .build()?,
                LinuxNamespaceBuilder::default()
                    .typ(LinuxNamespaceType::Uts)
                    .path(format!("/proc/{}/ns/uts", pod.infra_container_pid()))
                    .build()?,
            ];
            
            if pod.spec.share_cgroup {
                namespaces.push(LinuxNamespaceBuilder::default()
                    .typ(LinuxNamespaceType::Cgroup)
                    .path(format!("/proc/{}/ns/cgroup", pod.infra_container_pid()))
                    .build()?);
            }
            
            linux.namespaces = Some(namespaces);
        }
        
        Ok(container_spec)
    }
}

use oci_spec::runtime::{LinuxNamespaceBuilder, SpecBuilder, RootBuilder, ProcessBuilder, MountBuilder, LinuxBuilder, LinuxResourcesBuilder};

/// Pod specification
#[derive(Debug, Clone, Default)]
pub struct PodSpec {
    pub name: Option<String>,
    pub network: Option<String>,
    pub port_mappings: Vec<PortMapping>,
    pub volumes: Vec<VolumeMount>,
    pub dns: Option<DnsConfig>,
    pub hostname: Option<String>,
    pub rootless: bool,
    pub share_cgroup: bool,
    pub share_pid: bool,
    pub share_ipc: bool,
    pub share_uts: bool,
    pub share_net: bool,
}

/// Container specification for pod
#[derive(Debug, Clone)]
pub struct ContainerSpec {
    pub name: Option<String>,
    pub image: String,
    pub command: Vec<String>,
    pub args: Vec<String>,
    pub env: Vec<String>,
    pub working_dir: Option<String>,
    pub ports: Vec<PortMapping>,
    pub volumes: Vec<VolumeMount>,
    pub bundle: std::path::PathBuf,
}

/// Pod representation
#[derive(Debug, Clone)]
pub struct Pod {
    pub id: String,
    pub name: Option<String>,
    pub infra_container_id: String,
    pub namespace_manager: Arc<std::sync::Mutex<NamespaceManager>>,
    pub network: rustos_containerd_cni::CniResult,
    pub containers: Arc<RwLock<HashMap<String, Container>>>,
    pub spec: PodSpec,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub state: PodState,
}

impl Pod {
    pub fn infra_container_pid(&self) -> u32 {
        // Would get actual PID from runtime
        1
    }
    
    pub fn namespace_path(&self) -> std::path::PathBuf {
        format!("/proc/{}/ns", self.infra_container_pid()).into()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PodState {
    Created,
    Running,
    Stopped,
    Degraded,
}

/// Port mapping
#[derive(Debug, Clone)]
pub struct PortMapping {
    pub container_port: u16,
    pub host_port: Option<u16>,
    pub protocol: String,
    pub host_ip: Option<String>,
    pub range: Option<u16>,
}

/// Volume mount
#[derive(Debug, Clone)]
pub struct VolumeMount {
    pub source: String,
    pub destination: String,
    pub read_only: bool,
    pub propagation: Option<String>,
}

/// DNS config
#[derive(Debug, Clone)]
pub struct DnsConfig {
    pub nameservers: Vec<String>,
    pub search: Vec<String>,
    pub options: Vec<String>,
}

/// Infra container module
mod infra {
    use super::*;
    
    pub fn create_infra_spec(pod_id: &str, spec: &PodSpec) -> Result<Spec> {
        let pause_cmd = vec!["/pause".to_string()];
        
        let spec = SpecBuilder::default()
            .version("1.0.2")
            .root(RootBuilder::default().path("/").readonly(true).build()?)
            .process(ProcessBuilder::default()
                .args(pause_cmd)
                .build()?)
            .hostname(pod_id)
            .mounts(vec![
                MountBuilder::default()
                    .destination("/proc")
                    .typ("proc")
                    .source("proc")
                    .options(vec!["nosuid".to_string(), "noexec".to_string(), "nodev".to_string()])
                    .build()?,
                MountBuilder::default()
                    .destination("/sys")
                    .typ("sysfs")
                    .source("sysfs")
                    .options(vec!["nosuid".to_string(), "noexec".to_string(), "nodev".to_string(), "ro".to_string()])
                    .build()?,
            ])
            .linux(LinuxBuilder::default()
                .resources(LinuxResourcesBuilder::default()
                    .memory(rustos_runc_spec::spec::validation::LinuxMemoryBuilder::default().limit(10 * 1024 * 1024).build()?)
                    .build()?)
                .build()?)
            .build()?;
        
        Ok(spec)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_pod_spec_default() {
        let spec = PodSpec::default();
        assert!(spec.share_net);
        assert!(spec.share_ipc);
        assert!(spec.share_uts);
    }
}