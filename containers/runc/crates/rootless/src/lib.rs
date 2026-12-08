//! Rootless container support for rustos-runc
//! User namespaces, subuid/subgid mapping, rootless networking

use nix::unistd::{getuid, getgid, Uid, Gid, User, Group};
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;
use tracing::{debug, info, warn};

#[derive(Debug, Error)]
pub enum RootlessError {
    #[error("User namespace not supported: {0}")]
    UserNsUnsupported(String),
    
    #[error("Subuid/subgid not configured for user: {0}")]
    SubIdNotConfigured(String),
    
    #[error("Insufficient subuid/subgid range: need {need}, have {have}")]
    InsufficientRange { need: u32, have: u32 },
    
    #[error("Failed to write uid/gid map: {0}")]
    MapWriteFailed(String),
    
    #[error("Network setup failed: {0}")]
    NetworkSetupFailed(String),
    
    #[error("Permission denied: {0}")]
    PermissionDenied(String),
    
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, RootlessError>;

/// Rootless configuration
#[derive(Debug, Clone)]
pub struct RootlessConfig {
    pub user_ns: bool,
    pub network_ns: bool,
    pub cgroup_ns: bool,
    pub port_range: Option<(u16, u16)>,
    pub subnet: Option<String>,
}

impl Default for RootlessConfig {
    fn default() -> Self {
        Self {
            user_ns: true,
            network_ns: true,
            cgroup_ns: true,
            port_range: Some((1024, 65535)),
            subnet: Some("10.0.0.0/24".to_string()),
        }
    }
}

/// Check if running rootless
pub fn is_rootless() -> bool {
    getuid().is_root()
}

/// Check if user namespaces are enabled
pub fn user_ns_enabled() -> bool {
    Path::new("/proc/sys/kernel/unprivileged_userns_clone").exists()
        && fs::read_to_string("/proc/sys/kernel/unprivileged_userns_clone")
            .map(|s| s.trim() == "1")
            .unwrap_or(false)
}

/// Get subuid range for current user
pub fn get_subuid_range(user: &str) -> Result<(u32, u32)> {
    let content = fs::read_to_string("/etc/subuid")
        .map_err(|_| RootlessError::SubIdNotConfigured("Cannot read /etc/subuid".to_string()))?;
    
    for line in content.lines() {
        let parts: Vec<&str> = line.split(':').collect();
        if parts.len() == 3 && parts[0] == user {
            let start: u32 = parts[1].parse()
                .map_err(|_| RootlessError::SubIdNotConfigured("Invalid subuid start".to_string()))?;
            let count: u32 = parts[2].parse()
                .map_err(|_| RootlessError::SubIdNotConfigured("Invalid subuid count".to_string()))?;
            return Ok((start, count));
        }
    }
    
    Err(RootlessError::SubIdNotConfigured(format!("No subuid entry for user: {}", user)))
}

/// Get subgid range for current user
pub fn get_subgid_range(user: &str) -> Result<(u32, u32)> {
    let content = fs::read_to_string("/etc/subgid")
        .map_err(|_| RootlessError::SubIdNotConfigured("Cannot read /etc/subgid".to_string()))?;
    
    for line in content.lines() {
        let parts: Vec<&str> = line.split(':').collect();
        if parts.len() == 3 && parts[0] == user {
            let start: u32 = parts[1].parse()
                .map_err(|_| RootlessError::SubIdNotConfigured("Invalid subgid start".to_string()))?;
            let count: u32 = parts[2].parse()
                .map_err(|_| RootlessError::SubIdNotConfigured("Invalid subgid count".to_string()))?;
            return Ok((start, count));
        }
    }
    
    Err(RootlessError::SubIdNotConfigured(format!("No subgid entry for user: {}", user)))
}

/// Configure uid/gid maps for rootless container
pub fn configure_uid_gid_maps() -> Result<()> {
    let user = get_current_user()?;
    let (uid_start, uid_count) = get_subuid_range(&user)?;
    let (gid_start, gid_count) = get_subgid_range(&user)?;
    
    // Need at least 65536 IDs for proper container isolation
    if uid_count < 65536 {
        warn!("subuid range {} may be too small (recommended: >= 65536)", uid_count);
    }
    if gid_count < 65536 {
        warn!("subgid range {} may be too small (recommended: >= 65536)", gid_count);
    }
    
    let pid = nix::unistd::getpid().as_raw();
    
    // Write uid_map: 0 -> uid_start (1), 1 -> uid_start+1 (uid_count-1)
    let uid_map = format!("0 {} 1\n1 {} {}\n", uid_start, uid_start + 1, uid_count - 1);
    let uid_map_path = format!("/proc/{}/uid_map", pid);
    fs::write(&uid_map_path, uid_map)
        .map_err(|e| RootlessError::MapWriteFailed(format!("uid_map: {}", e)))?;
    
    // Write gid_map similarly
    let gid_map = format!("0 {} 1\n1 {} {}\n", gid_start, gid_start + 1, gid_count - 1);
    let gid_map_path = format!("/proc/{}/gid_map", pid);
    fs::write(&gid_map_path, gid_map)
        .map_err(|e| RootlessError::MapWriteFailed(format!("gid_map: {}", e)))?;
    
    // Disable setgroups
    let setgroups_path = format!("/proc/{}/setgroups", pid);
    fs::write(&setgroups_path, "deny")
        .map_err(|e| RootlessError::MapWriteFailed(format!("setgroups: {}", e)))?;
    
    info!("Configured uid/gid maps for user {}", user);
    Ok(())
}

fn get_current_user() -> Result<String> {
    let uid = getuid();
    User::from_uid(uid)
        .map_err(|e| RootlessError::PermissionDenied(format!("Cannot get user: {}", e)))?
        .map(|u| u.name)
        .ok_or_else(|| RootlessError::PermissionDenied("Unknown user".to_string()))
}

/// Rootless network setup using slirp4netns or pasta
pub mod network {
    use super::*;
    use std::process::Command;
    
    /// Network backend for rootless
    #[derive(Debug, Clone, Copy)]
    pub enum NetworkBackend {
        Slirp4netns,
        Pasta,
        Vpnkit,
    }
    
    /// Setup rootless network namespace
    pub fn setup_network(
        backend: NetworkBackend,
        config: &RootlessConfig,
    ) -> Result<NetworkInfo> {
        match backend {
            NetworkBackend::Slirp4netns => setup_slirp4netns(config),
            NetworkBackend::Pasta => setup_pasta(config),
            NetworkBackend::Vpnkit => setup_vpnkit(config),
        }
    }
    
    fn setup_slirp4netns(config: &RootlessConfig) -> Result<NetworkInfo> {
        // Check if slirp4netns is available
        if !command_exists("slirp4netns") {
            return Err(RootlessError::NetworkSetupFailed(
                "slirp4netns not found in PATH".to_string()
            ));
        }
        
        let port_range = config.port_range.unwrap_or((1024, 65535));
        let subnet = config.subnet.as_deref().unwrap_or("10.0.0.0/24");
        
        // slirp4netns --cidr 10.0.0.0/24 --port-handler=slirp4netns <pid> tap0
        let pid = nix::unistd::getpid().as_raw();
        let output = Command::new("slirp4netns")
            .args([
                "--cidr", subnet,
                "--port-handler", "slirp4netns",
                &pid.to_string(),
                "tap0",
            ])
            .spawn()
            .map_err(|e| RootlessError::NetworkSetupFailed(format!("Failed to spawn slirp4netns: {}", e)))?;
        
        Ok(NetworkInfo {
            backend: NetworkBackend::Slirp4netns,
            pid: Some(output.id()),
            interface: "tap0".to_string(),
            subnet: subnet.to_string(),
            port_range,
        })
    }
    
    fn setup_pasta(config: &RootlessConfig) -> Result<NetworkInfo> {
        if !command_exists("pasta") {
            return Err(RootlessError::NetworkSetupFailed(
                "pasta not found in PATH".to_string()
            ));
        }
        
        let pid = nix::unistd::getpid().as_raw();
        let output = Command::new("pasta")
            .args(["-t", "none", "-u", "none", &pid.to_string()])
            .spawn()
            .map_err(|e| RootlessError::NetworkSetupFailed(format!("Failed to spawn pasta: {}", e)))?;
        
        Ok(NetworkInfo {
            backend: NetworkBackend::Pasta,
            pid: Some(output.id()),
            interface: "pasta".to_string(),
            subnet: config.subnet.clone().unwrap_or_default(),
            port_range: config.port_range.unwrap_or((1024, 65535)),
        })
    }
    
    fn setup_vpnkit(config: &RootlessConfig) -> Result<NetworkInfo> {
        Err(RootlessError::NetworkSetupFailed("VPNKit not yet implemented".to_string()))
    }
    
    fn command_exists(cmd: &str) -> bool {
        Command::new("which").arg(cmd).output().map(|o| o.status.success()).unwrap_or(false)
    }
    
    #[derive(Debug, Clone)]
    pub struct NetworkInfo {
        pub backend: NetworkBackend,
        pub pid: Option<u32>,
        pub interface: String,
        pub subnet: String,
        pub port_range: (u16, u16),
    }
}

/// Rootless port forwarding
pub mod port_forward {
    use super::*;
    use std::net::{TcpListener, UdpSocket};
    use std::os::unix::io::AsRawFd;
    
    /// Forward a port from host to container (rootless)
    pub fn forward_tcp(
        host_port: u16,
        container_ip: &str,
        container_port: u16,
    ) -> Result<PortForward> {
        // In rootless, we can't bind to privileged ports (< 1024)
        if host_port < 1024 {
            return Err(RootlessError::PermissionDenied(
                format!("Cannot bind to privileged port {} in rootless mode", host_port)
            ));
        }
        
        let listener = TcpListener::bind(("0.0.0.0", host_port))
            .map_err(|e| RootlessError::NetworkSetupFailed(format!("Failed to bind port {}: {}", host_port, e)))?;
        
        Ok(PortForward {
            host_port,
            container_ip: container_ip.to_string(),
            container_port,
            listener,
        })
    }
    
    pub struct PortForward {
        pub host_port: u16,
        pub container_ip: String,
        pub container_port: u16,
        listener: TcpListener,
    }
    
    impl PortForward {
        pub fn local_addr(&self) -> std::io::Result<std::net::SocketAddr> {
            self.listener.local_addr()
        }
    }
}

/// Rootless storage (overlayfs in user namespace)
pub mod storage {
    use super::*;
    use std::path::PathBuf;
    
    /// Get rootless storage directory
    pub fn storage_dir() -> PathBuf {
        dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("/tmp"))
            .join("rustos-runc")
            .join("storage")
    }
    
    /// Get rootless graph root
    pub fn graph_root() -> PathBuf {
        storage_dir().join("overlay")
    }
    
    /// Get rootless run root
    pub fn run_root() -> PathBuf {
        dirs::runtime_dir()
            .unwrap_or_else(|| PathBuf::from("/tmp"))
            .join("rustos-runc")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_rootless_config_default() {
        let config = RootlessConfig::default();
        assert!(config.user_ns);
        assert!(config.network_ns);
        assert_eq!(config.port_range, Some((1024, 65535)));
    }
    
    #[test]
    fn test_is_rootless() {
        // Just test it doesn't panic
        let _ = is_rootless();
    }
}