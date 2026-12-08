//! CRI-O Sandbox Manager (Pod Sandbox)

use std::path::PathBuf;
use std::collections::HashMap;
use anyhow::{Result, Context};
use tracing::{info, warn, debug};
use oci_spec::runtime::{Spec, Linux, LinuxNamespace, LinuxNamespaceType};

/// Sandbox manager for CRI-O (manages pod sandboxes)
pub struct SandboxManager {
    config: crate::config::NetworkConfig,
    sandboxes: HashMap<String, Sandbox>,
    network_manager: crate::network::NetworkManager,
}

#[derive(Debug, Clone)]
pub struct Sandbox {
    pub id: String,
    pub name: String,
    pub namespace: String,
    pub network_ns: String,
    pub pid_ns: String,
    pub ipc_ns: String,
    pub uts_ns: String,
    pub cgroup_parent: String,
    pub labels: HashMap<String, String>,
    pub annotations: HashMap<String, String>,
    pub created_at: u64,
    pub state: SandboxState,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SandboxState {
    Ready,
    NotReady,
}

impl SandboxManager {
    pub fn new(config: &crate::config::NetworkConfig) -> Result<Self> {
        let network_manager = crate::network::NetworkManager::new(config)?;

        Ok(Self {
            config: config.clone(),
            sandboxes: HashMap::new(),
            network_manager,
        })
    }

    /// Create a new pod sandbox
    pub async fn create_sandbox(
        &mut self,
        id: String,
        name: String,
        namespace: String,
        cgroup_parent: String,
        labels: HashMap<String, String>,
        annotations: HashMap<String, String>,
    ) -> Result<Sandbox> {
        info!("Creating sandbox: {} ({})", name, id);

        // Create network namespace
        let netns = self.network_manager.create_network_namespace(&id)?;

        // Create sandbox spec
        let sandbox = Sandbox {
            id: id.clone(),
            name,
            namespace,
            network_ns: netns.clone(),
            pid_ns: format!("/proc/{}/ns/pid", std::process::id()),
            ipc_ns: format!("/proc/{}/ns/ipc", std::process::id()),
            uts_ns: format!("/proc/{}/ns/uts", std::process::id()),
            cgroup_parent,
            labels,
            annotations,
            created_at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
            state: SandboxState::Ready,
        };

        self.sandboxes.insert(id.clone(), sandbox.clone());

        info!("Sandbox created: {}", id);
        Ok(sandbox)
    }

    /// Get sandbox by ID
    pub fn get_sandbox(&self, id: &str) -> Option<&Sandbox> {
        self.sandboxes.get(id)
    }

    /// Get sandbox mutably
    pub fn get_sandbox_mut(&mut self, id: &str) -> Option<&mut Sandbox> {
        self.sandboxes.get_mut(id)
    }

    /// List all sandboxes
    pub fn list_sandboxes(&self) -> Vec<&Sandbox> {
        self.sandboxes.values().collect()
    }

    /// Remove a sandbox
    pub async fn remove_sandbox(&mut self, id: &str) -> Result<()> {
        info!("Removing sandbox: {}", id);

        if let Some(sandbox) = self.sandboxes.remove(id) {
            // Teardown network
            self.network_manager.remove_network_namespace(&sandbox.id)?;
            info!("Sandbox removed: {}", id);
        } else {
            return Err(anyhow::anyhow!("Sandbox not found: {}", id));
        }

        Ok(())
    }

    /// Get sandbox status
    pub fn get_sandbox_status(&self, id: &str) -> Option<SandboxState> {
        self.sandboxes.get(id).map(|s| s.state.clone())
    }

    /// Generate OCI spec for sandbox container (pause container)
    pub fn generate_pause_spec(&self, sandbox: &Sandbox, pause_image: &str) -> Result<Spec> {
        let mut spec = Spec::default();

        // Process - pause command
        spec.process = Some(oci_spec::runtime::Process {
            args: Some(vec!["/pause".to_string()]),
            env: Some(vec![
                "PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin".to_string(),
            ]),
            cwd: Some("/".to_string()),
            ..Default::default()
        });

        // Root
        spec.root = Some(oci_spec::runtime::Root {
            path: format!("/var/lib/containers/storage/overlay/{}/rootfs", sandbox.id),
            readonly: Some(false),
        });

        // Hostname
        spec.hostname = Some(sandbox.name.clone());

        // Linux namespaces
        let mut linux = Linux::default();
        linux.namespaces = Some(vec![
            LinuxNamespace {
                typ: LinuxNamespaceType::Network,
                path: Some(sandbox.network_ns.clone()),
            },
            LinuxNamespace {
                typ: LinuxNamespaceType::Pid,
                path: Some(sandbox.pid_ns.clone()),
            },
            LinuxNamespace {
                typ: LinuxNamespaceType::Ipc,
                path: Some(sandbox.ipc_ns.clone()),
            },
            LinuxNamespace {
                typ: LinuxNamespaceType::Uts,
                path: Some(sandbox.uts_ns.clone()),
            },
        ]);

        // Cgroups
        linux.cgroups_path = Some(format!("/kubepods.slice/{}", sandbox.cgroup_parent));
        
        spec.linux = Some(linux);

        // Mounts
        spec.mounts = Some(vec![
            oci_spec::runtime::Mount {
                destination: "/etc/resolv.conf".to_string(),
                typ: "bind".to_string(),
                source: Some("/etc/resolv.conf".to_string()),
                options: Some(vec!["rbind".to_string(), "ro".to_string()]),
            },
            oci_spec::runtime::Mount {
                destination: "/etc/hosts".to_string(),
                typ: "bind".to_string(),
                source: Some("/etc/hosts".to_string()),
                options: Some(vec!["rbind".to_string(), "ro".to_string()]),
            },
            oci_spec::runtime::Mount {
                destination: "/etc/hostname".to_string(),
                typ: "bind".to_string(),
                source: Some("/etc/hostname".to_string()),
                options: Some(vec!["rbind".to_string(), "ro".to_string()]),
            },
        ]);

        // Annotations
        let mut annotations = sandbox.annotations.clone();
        annotations.insert("io.kubernetes.cri-o.sandbox-id".to_string(), sandbox.id.clone());
        annotations.insert("io.kubernetes.cri-o.sandbox-name".to_string(), sandbox.name.clone());
        spec.annotations = Some(annotations);

        Ok(spec)
    }

    /// Setup sandbox network
    pub fn setup_sandbox_network(&self, sandbox: &Sandbox) -> Result<crate::network::NetworkInfo> {
        self.network_manager.setup_container_network(&sandbox.id, &sandbox.network_ns)
    }

    /// Teardown sandbox network
    pub fn teardown_sandbox_network(&self, sandbox: &Sandbox) -> Result<()> {
        self.network_manager.teardown_container_network(&sandbox.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sandbox_manager() {
        let config = crate::config::NetworkConfig::default();
        let manager = SandboxManager::new(&config).unwrap();
        
        assert!(manager.sandboxes.is_empty());
    }
}