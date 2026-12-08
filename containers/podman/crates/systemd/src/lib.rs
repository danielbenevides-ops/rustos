//! Systemd integration for rustos-podman
//! Generate systemd units, socket activation, service management

use systemd::journal;
use std::path::PathBuf;
use std::collections::HashMap;
use anyhow::Result;
use tracing::{info, debug};

/// Systemd integration manager
pub struct SystemdManager {
    unit_dir: PathBuf,
    user_mode: bool,
}

impl SystemdManager {
    pub fn new(unit_dir: PathBuf, user_mode: bool) -> Self {
        Self { unit_dir, user_mode }
    }
    
    /// Generate systemd unit file for container
    pub fn generate_container_unit(&self, spec: &ContainerUnitSpec) -> Result<String> {
        let mut unit = String::new();
        
        // [Unit] section
        unit.push_str(&format!("[Unit]\n"));
        unit.push_str(&format!("Description={}\n", spec.description));
        unit.push_str(&format!("After=network-online.target\n"));
        unit.push_str(&format!("Wants=network-online.target\n"));
        
        if let Some(after) = &spec.after {
            unit.push_str(&format!("After={}\n", after.join(" ")));
        }
        
        if let Some(requires) = &spec.requires {
            unit.push_str(&format!("Requires={}\n", requires.join(" ")));
        }
        
        unit.push_str("\n");
        
        // [Service] section
        unit.push_str("[Service]\n");
        unit.push_str("Type=notify\n");
        unit.push_str("NotifyAccess=all\n");
        unit.push_str(&format!("ExecStart=/usr/bin/rustos-podman start {}\n", spec.container_id));
        unit.push_str(&format!("ExecStop=/usr/bin/rustos-podman stop {}\n", spec.container_id));
        unit.push_str(&format!("ExecStopPost=/usr/bin/rustos-podman rm {}\n", spec.container_id));
        unit.push_str("TimeoutStartSec=900\n");
        unit.push_str("TimeoutStopSec=70\n");
        unit.push_str("Restart=on-failure\n");
        unit.push_str("RestartSec=30\n");
        
        // Resource limits
        if let Some(memory) = spec.memory_limit {
            unit.push_str(&format!("MemoryLimit={}\n", memory));
        }
        
        if let Some(cpu_shares) = spec.cpu_shares {
            unit.push_str(&format!("CPUShares={}\n", cpu_shares));
        }
        
        // Security
        if spec.no_new_privileges {
            unit.push_str("NoNewPrivileges=yes\n");
        }
        
        if let Some(cap_add) = &spec.cap_add {
            unit.push_str(&format!("CapabilityBoundingSet={}\n", cap_add.join(" ")));
        }
        
        if let Some(cap_drop) = &spec.cap_drop {
            unit.push_str(&format!("CapabilityDrop={}\n", cap_drop.join(" ")));
        }
        
        // User/group
        if let Some(user) = &spec.user {
            unit.push_str(&format!("User={}\n", user));
        }
        
        if let Some(group) = &spec.group {
            unit.push_str(&format!("Group={}\n", group));
        }
        
        // Working directory
        if let Some(cwd) = &spec.working_dir {
            unit.push_str(&format!("WorkingDirectory={}\n", cwd));
        }
        
        // Environment
        for (key, value) in &spec.environment {
            unit.push_str(&format!("Environment={}={}\n", key, value));
        }
        
        // Mounts
        for mount in &spec.mounts {
            unit.push_str(&format!("BindReadOnlyPaths={}\n", mount.source));
        }
        
        unit.push_str("\n");
        
        // [Install] section
        unit.push_str("[Install]\n");
        unit.push_str("WantedBy=multi-user.target\n");
        
        Ok(unit)
    }
    
    /// Generate systemd unit file for pod
    pub fn generate_pod_unit(&self, spec: &PodUnitSpec) -> Result<String> {
        let mut unit = String::new();
        
        unit.push_str("[Unit]\n");
        unit.push_str(&format!("Description=Pod {}\n", spec.name));
        unit.push_str("After=network-online.target\n");
        unit.push_str("Wants=network-online.target\n");
        unit.push_str("\n");
        
        unit.push_str("[Service]\n");
        unit.push_str("Type=oneshot\n");
        unit.push_str("RemainAfterExit=yes\n");
        unit.push_str(&format!("ExecStart=/usr/bin/rustos-podman pod start {}\n", spec.pod_id));
        unit.push_str(&format!("ExecStop=/usr/bin/rustos-podman pod stop {}\n", spec.pod_id));
        unit.push_str("\n");
        
        unit.push_str("[Install]\n");
        unit.push_str("WantedBy=multi-user.target\n");
        
        Ok(unit)
    }
    
    /// Generate systemd socket unit for socket activation
    pub fn generate_socket_unit(&self, spec: &SocketUnitSpec) -> Result<String> {
        let mut unit = String::new();
        
        unit.push_str("[Unit]\n");
        unit.push_str(&format!("Description={}\n", spec.description));
        unit.push_str("\n");
        
        unit.push_str("[Socket]\n");
        unit.push_str(&format!("ListenStream={}\n", spec.listen));
        unit.push_str(&format!("SocketMode={}\n", spec.mode.unwrap_or(0o660)));
        unit.push_str(&format!("SocketUser={}\n", spec.user.unwrap_or_else(|| "root".to_string())));
        unit.push_str(&format!("SocketGroup={}\n", spec.group.unwrap_or_else(|| "root".to_string())));
        
        if spec.accept {
            unit.push_str("Accept=yes\n");
        }
        
        unit.push_str("\n");
        
        unit.push_str("[Install]\n");
        unit.push_str("WantedBy=sockets.target\n");
        
        Ok(unit)
    }
    
    /// Write unit file to disk
    pub async fn write_unit(&self, name: &str, content: &str) -> Result<PathBuf> {
        let path = self.unit_dir.join(format!("{}.service", name));
        tokio::fs::write(&path, content).await?;
        info!("Wrote systemd unit: {}", path.display());
        Ok(path)
    }
    
    /// Enable and start unit
    pub async fn enable_unit(&self, name: &str) -> Result<()> {
        let mut cmd = tokio::process::Command::new("systemctl");
        if self.user_mode {
            cmd.arg("--user");
        }
        cmd.args(["enable", &format!("{}.service", name)]);
        
        let output = cmd.output().await?;
        if !output.status.success() {
            return Err(anyhow::anyhow!("Failed to enable unit: {}", String::from_utf8_lossy(&output.stderr)));
        }
        
        Ok(())
    }
    
    pub async fn start_unit(&self, name: &str) -> Result<()> {
        let mut cmd = tokio::process::Command::new("systemctl");
        if self.user_mode {
            cmd.arg("--user");
        }
        cmd.args(["start", &format!("{}.service", name)]);
        
        let output = cmd.output().await?;
        if !output.status.success() {
            return Err(anyhow::anyhow!("Failed to start unit: {}", String::from_utf8_lossy(&output.stderr)));
        }
        
        Ok(())
    }
    
    /// Log to journald
    pub fn log(&self, priority: journal::Priority, message: &str) {
        journal::print(priority, message);
    }
}

/// Container unit specification
#[derive(Debug, Clone)]
pub struct ContainerUnitSpec {
    pub container_id: String,
    pub description: String,
    pub after: Option<Vec<String>>,
    pub requires: Option<Vec<String>>,
    pub memory_limit: Option<String>,
    pub cpu_shares: Option<u64>,
    pub no_new_privileges: bool,
    pub cap_add: Option<Vec<String>>,
    pub cap_drop: Option<Vec<String>>,
    pub user: Option<String>,
    pub group: Option<String>,
    pub working_dir: Option<String>,
    pub environment: HashMap<String, String>,
    pub mounts: Vec<MountSpec>,
}

/// Pod unit specification
#[derive(Debug, Clone)]
pub struct PodUnitSpec {
    pub pod_id: String,
    pub name: String,
}

/// Socket unit specification
#[derive(Debug, Clone)]
pub struct SocketUnitSpec {
    pub description: String,
    pub listen: String,
    pub mode: Option<u32>,
    pub user: Option<String>,
    pub group: Option<String>,
    pub accept: bool,
}

/// Mount specification
#[derive(Debug, Clone)]
pub struct MountSpec {
    pub source: String,
    pub destination: String,
    pub read_only: bool,
}

/// Generate quadlet file (systemd unit for podman)
pub fn generate_quadlet(spec: &QuadletSpec) -> Result<String> {
    let mut unit = String::new();
    
    unit.push_str("[Unit]\n");
    unit.push_str(&format!("Description={}\n", spec.description));
    unit.push_str("\n");
    
    unit.push_str("[Container]\n");
    unit.push_str(&format!("Image={}\n", spec.image));
    
    if let Some(command) = &spec.command {
        unit.push_str(&format!("Exec={}\n", command.join(" ")));
    }
    
    if let Some(entrypoint) = &spec.entrypoint {
        unit.push_str(&format!("Entrypoint={}\n", entrypoint.join(" ")));
    }
    
    for (key, value) in &spec.environment {
        unit.push_str(&format!("Environment={}={}\n", key, value));
    }
    
    for port in &spec.ports {
        unit.push_str(&format!("PublishPort={}\n", port));
    }
    
    for volume in &spec.volumes {
        unit.push_str(&format!("Volume={}:{}\n", volume.source, volume.destination));
    }
    
    if let Some(network) = &spec.network {
        unit.push_str(&format!("Network={}\n", network));
    }
    
    if let Some(user) = &spec.user {
        unit.push_str(&format!("User={}\n", user));
    }
    
    unit.push_str("\n");
    
    unit.push_str("[Install]\n");
    unit.push_str("WantedBy=multi-user.target\n");
    
    Ok(unit)
}

/// Quadlet specification
#[derive(Debug, Clone)]
pub struct QuadletSpec {
    pub description: String,
    pub image: String,
    pub command: Option<Vec<String>>,
    pub entrypoint: Option<Vec<String>>,
    pub environment: HashMap<String, String>,
    pub ports: Vec<String>,
    pub volumes: Vec<QuadletVolume>,
    pub network: Option<String>,
    pub user: Option<String>,
}

#[derive(Debug, Clone)]
pub struct QuadletVolume {
    pub source: String,
    pub destination: String,
    pub read_only: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_generate_container_unit() {
        let manager = SystemdManager::new("/tmp".into(), false);
        let spec = ContainerUnitSpec {
            container_id: "test".to_string(),
            description: "Test container".to_string(),
            after: None,
            requires: None,
            memory_limit: Some("512M".to_string()),
            cpu_shares: Some(1024),
            no_new_privileges: true,
            cap_add: None,
            cap_drop: None,
            user: None,
            group: None,
            working_dir: None,
            environment: HashMap::new(),
            mounts: vec![],
        };
        
        let unit = manager.generate_container_unit(&spec).unwrap();
        assert!(unit.contains("Description=Test container"));
        assert!(unit.contains("MemoryLimit=512M"));
    }
}