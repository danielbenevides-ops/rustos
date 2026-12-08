//! Linux namespace management for rustos-runc
//! Supports: user, pid, net, mnt, uts, ipc, cgroup, time namespaces

use nix::sched::{CloneFlags, unshare, setns};
use nix::unistd::{getpid, Pid, Uid, Gid};
use nix::fcntl::{open, OFlag};
use nix::sys::stat::Mode;
use std::os::unix::io::{AsRawFd, FromRawFd, IntoRawFd};
use std::fs::File;
use std::path::{Path, PathBuf};
use thiserror::Error;
use bitflags::bitflags;
use tracing::{debug, info, warn};
use rustos_runc_spec::validation::validate_namespaces;
use oci_spec::runtime::{LinuxNamespace, LinuxNamespaceType};

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct NamespaceFlags: u32 {
        const USER = CloneFlags::CLONE_NEWUSER.bits();
        const PID = CloneFlags::CLONE_NEWPID.bits();
        const NET = CloneFlags::CLONE_NEWNET.bits();
        const MNT = CloneFlags::CLONE_NEWNS.bits();
        const UTS = CloneFlags::CLONE_NEWUTS.bits();
        const IPC = CloneFlags::CLONE_NEWIPC.bits();
        const CGROUP = CloneFlags::CLONE_NEWCGROUP.bits();
        const TIME = CloneFlags::CLONE_NEWTIME.bits();
    }
}

impl From<LinuxNamespaceType> for NamespaceFlags {
    fn from(ns_type: LinuxNamespaceType) -> Self {
        match ns_type {
            LinuxNamespaceType::User => NamespaceFlags::USER,
            LinuxNamespaceType::Pid => NamespaceFlags::PID,
            LinuxNamespaceType::Network => NamespaceFlags::NET,
            LinuxNamespaceType::Mount => NamespaceFlags::MNT,
            LinuxNamespaceType::Uts => NamespaceFlags::UTS,
            LinuxNamespaceType::Ipc => NamespaceFlags::IPC,
            LinuxNamespaceType::Cgroup => NamespaceFlags::CGROUP,
            LinuxNamespaceType::Time => NamespaceFlags::TIME,
            LinuxNamespaceType::CgroupV2 => NamespaceFlags::CGROUP,
            _ => NamespaceFlags::empty(),
        }
    }
}

#[derive(Debug, Error)]
pub enum NamespaceError {
    #[error("Failed to create namespace {ns_type:?}: {source}")]
    CreateFailed { ns_type: LinuxNamespaceType, source: nix::Error },
    
    #[error("Failed to join namespace {path}: {source}")]
    JoinFailed { path: PathBuf, source: nix::Error },
    
    #[error("Invalid namespace path: {0}")]
    InvalidPath(String),
    
    #[error("Namespace not supported: {0:?}")]
    NotSupported(LinuxNamespaceType),
    
    #[error("Permission denied: {0}")]
    PermissionDenied(String),
    
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, NamespaceError>;

/// Namespace handle for managing namespace lifecycle
#[derive(Debug)]
pub struct NamespaceHandle {
    ns_type: LinuxNamespaceType,
    fd: File,
    path: PathBuf,
    is_owner: bool,
}

impl NamespaceHandle {
    pub fn ns_type(&self) -> LinuxNamespaceType {
        self.ns_type
    }
    
    pub fn path(&self) -> &Path {
        &self.path
    }
    
    pub fn fd(&self) -> &File {
        &self.fd
    }
    
    pub fn into_file(self) -> File {
        self.fd
    }
}

impl Drop for NamespaceHandle {
    fn drop(&mut self) {
        if self.is_owner {
            debug!("Closing namespace handle for {:?}", self.ns_type);
        }
    }
}

/// Namespace manager for creating and joining namespaces
pub struct NamespaceManager {
    created: Vec<NamespaceHandle>,
    joined: Vec<NamespaceHandle>,
    rootless: bool,
}

impl NamespaceManager {
    pub fn new(rootless: bool) -> Self {
        Self {
            created: Vec::new(),
            joined: Vec::new(),
            rootless,
        }
    }
    
    /// Create namespaces based on OCI spec
    pub fn create_namespaces(&mut self, namespaces: &[LinuxNamespace]) -> Result<()> {
        // Validate namespaces first
        validate_namespaces(namespaces).map_err(|e| NamespaceError::InvalidPath(e.to_string()))?;
        
        // Sort by dependency order: user first, then others
        let mut sorted = namespaces.to_vec();
        sorted.sort_by_key(|ns| match ns.typ() {
            LinuxNamespaceType::User => 0,
            LinuxNamespaceType::Pid => 1,
            LinuxNamespaceType::Cgroup | LinuxNamespaceType::CgroupV2 => 2,
            _ => 3,
        });
        
        for ns in sorted {
            self.create_namespace(ns)?;
        }
        
        Ok(())
    }
    
    /// Create a single namespace
    pub fn create_namespace(&mut self, ns: &LinuxNamespace) -> Result<()> {
        let ns_type = ns.typ();
        
        if ns.path().is_some() {
            // Join existing namespace
            self.join_namespace(ns)
        } else {
            // Create new namespace
            self.unshare_namespace(ns_type)
        }
    }
    
    /// Create new namespace via unshare
    fn unshare_namespace(&mut self, ns_type: LinuxNamespaceType) -> Result<()> {
        let flags: CloneFlags = NamespaceFlags::from(ns_type).into();
        
        debug!("Creating namespace: {:?}", ns_type);
        
        // Special handling for user namespace in rootless mode
        if ns_type == LinuxNamespaceType::User && self.rootless {
            self.setup_rootless_user_namespace()?;
        }
        
        unshare(flags).map_err(|e| NamespaceError::CreateFailed {
            ns_type,
            source: e,
        })?;
        
        // For user namespace, we need to set up uid/gid maps after unshare
        if ns_type == LinuxNamespaceType::User && self.rootless {
            self.configure_user_namespace_mapping()?;
        }
        
        // Get the namespace file descriptor for later reference
        let ns_path = format!("/proc/{}/ns/{}", getpid(), ns_type.to_string().to_lowercase());
        let fd = open(&ns_path, OFlag::O_RDONLY, Mode::empty())
            .map_err(|e| NamespaceError::CreateFailed { ns_type, source: e })?;
        
        let handle = NamespaceHandle {
            ns_type,
            fd,
            path: PathBuf::from(ns_path),
            is_owner: true,
        };
        
        self.created.push(handle);
        info!("Created namespace: {:?}", ns_type);
        
        Ok(())
    }
    
    /// Join existing namespace
    fn join_namespace(&mut self, ns: &LinuxNamespace) -> Result<()> {
        let path = ns.path().ok_or_else(|| NamespaceError::InvalidPath("No path provided".to_string()))?;
        let ns_type = ns.typ();
        
        debug!("Joining namespace: {:?} at {}", ns_type, path.display());
        
        let fd = open(path, OFlag::O_RDONLY, Mode::empty())
            .map_err(|e| NamespaceError::JoinFailed { path: path.to_path_buf(), source: e })?;
        
        let pid = Pid::from_raw(getpid().as_raw());
        setns(fd, CloneFlags::empty())
            .map_err(|e| NamespaceError::JoinFailed { path: path.to_path_buf(), source: e })?;
        
        let handle = NamespaceHandle {
            ns_type,
            fd,
            path: path.to_path_buf(),
            is_owner: false,
        };
        
        self.joined.push(handle);
        info!("Joined namespace: {:?}", ns_type);
        
        Ok(())
    }
    
    /// Set up user namespace for rootless operation
    fn setup_rootless_user_namespace(&self) -> Result<()> {
        use nix::unistd::{write, getuid, getgid};
        
        // Write uid_map: map current user to root inside namespace
        let uid = getuid();
        let gid = getgid();
        
        let uid_map = format!("0 {} 1\n", uid.as_raw());
        let gid_map = format!("0 {} 1\n", gid.as_raw());
        
        let pid = getpid();
        let uid_map_path = format!("/proc/{}/uid_map", pid);
        let gid_map_path = format!("/proc/{}/gid_map", pid);
        let setgroups_path = format!("/proc/{}/setgroups", pid);
        
        // Disable setgroups first (required for unprivileged user namespace)
        write(setgroups_path.as_bytes(), "deny".as_bytes())
            .map_err(|e| NamespaceError::PermissionDenied(format!("Failed to disable setgroups: {}", e)))?;
        
        // Write mappings
        write(uid_map_path.as_bytes(), uid_map.as_bytes())
            .map_err(|e| NamespaceError::PermissionDenied(format!("Failed to write uid_map: {}", e)))?;
        
        write(gid_map_path.as_bytes(), gid_map.as_bytes())
            .map_err(|e| NamespaceError::PermissionDenied(format!("Failed to write gid_map: {}", e)))?;
        
        Ok(())
    }
    
    /// Configure user namespace mapping using subuid/subgid
    fn configure_user_namespace_mapping(&self) -> Result<()> {
        use crate::rootless::configure_uid_gid_maps;
        configure_uid_gid_maps().map_err(|e| NamespaceError::PermissionDenied(e.to_string()))
    }
    
    /// Enter all created namespaces (for child processes)
    pub fn enter_namespaces(&self) -> Result<()> {
        for handle in &self.created {
            let pid = Pid::from_raw(getpid().as_raw());
            setns(handle.fd.as_raw_fd(), CloneFlags::empty())
                .map_err(|e| NamespaceError::JoinFailed { 
                    path: handle.path.clone(), 
                    source: e 
                })?;
        }
        Ok(())
    }
    
    /// Get namespace paths for container state
    pub fn namespace_paths(&self) -> Vec<(LinuxNamespaceType, PathBuf)> {
        self.created.iter()
            .map(|h| (h.ns_type, h.path.clone()))
            .chain(self.joined.iter().map(|h| (h.ns_type, h.path.clone())))
            .collect()
    }
    
    /// Check if a namespace type was created
    pub fn has_namespace(&self, ns_type: LinuxNamespaceType) -> bool {
        self.created.iter().any(|h| h.ns_type == ns_type) ||
        self.joined.iter().any(|h| h.ns_type == ns_type)
    }
}

impl Drop for NamespaceManager {
    fn drop(&mut self) {
        // Namespaces are automatically cleaned up when the last process exits
        debug!("NamespaceManager dropped, {} namespaces created", self.created.len());
    }
}

/// Setup mount namespace with proper propagation
pub fn setup_mount_namespace(private: bool) -> Result<()> {
    use nix::mount::{mount, MsFlags};
    
    if private {
        // Make all mounts private to avoid propagating to host
        mount(
            Some("none"),
            "/",
            None,
            MsFlags::MS_REC | MsFlags::MS_PRIVATE,
            None::<&str>,
        ).map_err(|e| NamespaceError::CreateFailed { 
            ns_type: LinuxNamespaceType::Mount, 
            source: e 
        })?;
    }
    
    Ok(())
}

/// Setup network namespace with veth pair
pub fn setup_network_namespace(
    container_veth: &str,
    host_veth: &str,
    container_ip: &str,
    gateway_ip: &str,
) -> Result<()> {
    use nix::sys::socket::{socket, AddressFamily, SockType, SockFlag};
    use nix::sys::socket::ioctl::siocgifflags;
    use nix::net::if_::InterfaceFlags;
    use std::os::unix::io::AsRawFd;
    
    // This is a simplified version - real implementation would use netlink
    debug!("Setting up network namespace: {} <-> {}", container_veth, host_veth);
    
    // Create veth pair would require netlink or iproute2
    // For now, we document the expected setup
    Ok(())
}

/// Utility to get namespace type string
impl std::fmt::Display for LinuxNamespaceType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oci_spec::runtime::{LinuxNamespaceBuilder, LinuxNamespaceType};
    
    #[test]
    fn test_namespace_flags_from_type() {
        assert_eq!(NamespaceFlags::from(LinuxNamespaceType::User), NamespaceFlags::USER);
        assert_eq!(NamespaceFlags::from(LinuxNamespaceType::Pid), NamespaceFlags::PID);
        assert_eq!(NamespaceFlags::from(LinuxNamespaceType::Network), NamespaceFlags::NET);
        assert_eq!(NamespaceFlags::from(LinuxNamespaceType::Mount), NamespaceFlags::MNT);
    }
    
    #[test]
    fn test_namespace_manager_creation() {
        let mgr = NamespaceManager::new(false);
        assert!(!mgr.has_namespace(LinuxNamespaceType::User));
        assert!(!mgr.has_namespace(LinuxNamespaceType::Pid));
    }
}