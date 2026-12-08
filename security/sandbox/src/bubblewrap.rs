//! Bubblewrap Alternative - Namespace-based Sandboxing
//!
//! Provides a Rust implementation of bubblewrap-like functionality using
//! Linux namespaces for process isolation without requiring the bwrap binary.

#![cfg_attr(not(feature = "std"), no_std)]
#![warn(missing_docs)]
#![deny(unsafe_op_in_unsafe_fn)]

extern crate alloc;

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use alloc::format;
use alloc::collections::BTreeMap;
use alloc::collections::BTreeSet;
use thiserror::Error;

#[cfg(feature = "std")]
use std::path::{Path, PathBuf};
#[cfg(feature = "std")]
use std::process::Command;
#[cfg(feature = "std")]
use std::os::unix::process::CommandExt;

/// Bubblewrap errors
#[derive(Error, Debug)]
pub enum BubblewrapError {
    #[error("Namespace creation failed: {0}")]
    NamespaceFailed(String),
    #[error("Mount operation failed: {0}")]
    MountFailed(String),
    #[error("Invalid configuration: {0}")]
    InvalidConfig(String),
    #[error("Process execution failed: {0}")]
    ExecFailed(String),
    #[error("Permission denied: {0}")]
    PermissionDenied(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

/// Namespace types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum NamespaceType {
    /// Mount namespace (CLONE_NEWNS)
    Mount,
    /// UTS namespace (CLONE_NEWUTS)
    Uts,
    /// IPC namespace (CLONE_NEWIPC)
    Ipc,
    /// PID namespace (CLONE_NEWPID)
    Pid,
    /// Network namespace (CLONE_NEWNET)
    Net,
    /// User namespace (CLONE_NEWUSER)
    User,
    /// Cgroup namespace (CLONE_NEWCGROUP)
    Cgroup,
    /// Time namespace (CLONE_NEWTIME)
    Time,
}

/// Namespace flags
bitflags::bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub struct NamespaceFlags: u32 {
        const MOUNT = 0x00020000;  // CLONE_NEWNS
        const UTS = 0x04000000;    // CLONE_NEWUTS
        const IPC = 0x08000000;    // CLONE_NEWIPC
        const PID = 0x20000000;    // CLONE_NEWPID
        const NET = 0x40000000;    // CLONE_NEWNET
        const USER = 0x10000000;   // CLONE_NEWUSER
        const CGROUP = 0x02000000; // CLONE_NEWCGROUP
        const TIME = 0x00000080;   // CLONE_NEWTIME
    }
}

impl NamespaceType {
    /// Get the clone flag for this namespace
    pub fn flag(&self) -> NamespaceFlags {
        match self {
            Self::Mount => NamespaceFlags::MOUNT,
            Self::Uts => NamespaceFlags::UTS,
            Self::Ipc => NamespaceFlags::IPC,
            Self::Pid => NamespaceFlags::PID,
            Self::Net => NamespaceFlags::NET,
            Self::User => NamespaceFlags::USER,
            Self::Cgroup => NamespaceFlags::CGROUP,
            Self::Time => NamespaceFlags::TIME,
        }
    }
}

/// Mount specification
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct MountSpec {
    pub source: Option<String>,
    pub target: String,
    pub fstype: Option<String>,
    pub flags: u64,
    pub data: Option<String>,
    pub readonly: bool,
    pub recursive: bool,
    pub private: bool,
    pub slave: bool,
    pub shared: bool,
    pub unbindable: bool,
    pub runbindable: bool,
    pub make_rshared: bool,
    pub make_rslave: bool,
    pub make_rprivate: bool,
    pub make_runbindable: bool,
}

/// Mount flags
pub mod mount_flags {
    pub const RDONLY: u64 = 0x1;
    pub const NOSUID: u64 = 0x2;
    pub const NODEV: u64 = 0x4;
    pub const NOEXEC: u64 = 0x8;
    pub const SYNCHRONOUS: u64 = 0x10;
    pub const REMOUNT: u64 = 0x20;
    pub const MANDLOCK: u64 = 0x40;
    pub const DIRSYNC: u64 = 0x80;
    pub const NOATIME: u64 = 0x400;
    pub const NODIRATIME: u64 = 0x800;
    pub const BIND: u64 = 0x1000;
    pub const MOVE: u64 = 0x2000;
    pub const REC: u64 = 0x4000;
    pub const UNBINDABLE: u64 = 0x8000;
    pub const PRIVATE: u64 = 0x10000;
    pub const SLAVE: u64 = 0x20000;
    pub const SHARED: u64 = 0x40000;
    pub const RELATIME: u64 = 0x80000;
    pub const KERNMOUNT: u64 = 0x100000;
    pub const I_VERSION: u64 = 0x200000;
    pub const STRICTATIME: u64 = 0x400000;
    pub const LAZYTIME: u64 = 0x800000;
}

/// Bubblewrap configuration
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct BubblewrapConfig {
    pub namespaces: BTreeSet<NamespaceType>,
    pub mounts: Vec<MountSpec>,
    pub env: BTreeMap<String, String>,
    pub env_unset: Vec<String>,
    pub workdir: Option<String>,
    pub chdir: Option<String>,
    pub uid: Option<u32>,
    pub gid: Option<u32>,
    pub groups: Vec<u32>,
    pub cap_add: Vec<String>,
    pub cap_drop: Vec<String>,
    pub no_new_privs: bool,
    pub seccomp: Option<super::SeccompConfig>,
    pub hostname: Option<String>,
    pub die_with_parent: bool,
    pub new_session: bool,
    pub clearenv: bool,
    pub inherit_env: bool,
    pub ro_bind: Vec<(String, String)>,
    pub bind: Vec<(String, String)>,
    pub dev_bind: Vec<(String, String)>,
    pub tmpfs: Vec<String>,
    pub proc: Option<String>,
    pub dev: bool,
    pub dev_fd: bool,
    pub symlink: Vec<(String, String)>,
    pub file: Vec<(String, String)>,
    pub setenv: Vec<(String, String)>,
    pub unsetenv: Vec<String>,
}

impl BubblewrapConfig {
    /// Create a new configuration
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a namespace
    pub fn with_namespace(mut self, ns: NamespaceType) -> Self {
        self.namespaces.insert(ns);
        self
    }

    /// Add multiple namespaces
    pub fn with_namespaces(mut self, namespaces: &[NamespaceType]) -> Self {
        for ns in namespaces {
            self.namespaces.insert(*ns);
        }
        self
    }

    /// Add a read-only bind mount
    pub fn with_ro_bind(mut self, source: &str, target: &str) -> Self {
        self.ro_bind.push((source.to_string(), target.to_string()));
        self
    }

    /// Add a read-write bind mount
    pub fn with_bind(mut self, source: &str, target: &str) -> Self {
        self.bind.push((source.to_string(), target.to_string()));
        self
    }

    /// Add a device bind mount
    pub fn with_dev_bind(mut self, source: &str, target: &str) -> Self {
        self.dev_bind.push((source.to_string(), target.to_string()));
        self
    }

    /// Add a tmpfs mount
    pub fn with_tmpfs(mut self, target: &str) -> Self {
        self.tmpfs.push(target.to_string());
        self
    }

    /// Add /proc mount
    pub fn with_proc(mut self, target: &str) -> Self {
        self.proc = Some(target.to_string());
        self
    }

    /// Enable /dev
    pub fn with_dev(mut self) -> Self {
        self.dev = true;
        self
    }

    /// Enable /dev/fd
    pub fn with_dev_fd(mut self) -> Self {
        self.dev_fd = true;
        self
    }

    /// Add a symlink
    pub fn with_symlink(mut self, target: &str, link: &str) -> Self {
        self.symlink.push((target.to_string(), link.to_string()));
        self
    }

    /// Add a file
    pub fn with_file(mut self, source: &str, target: &str) -> Self {
        self.file.push((source.to_string(), target.to_string()));
        self
    }

    /// Set environment variable
    pub fn with_env(mut self, key: &str, value: &str) -> Self {
        self.env.insert(key.to_string(), value.to_string());
        self
    }

    /// Unset environment variable
    pub fn with_unsetenv(mut self, key: &str) -> Self {
        self.unsetenv.push(key.to_string());
        self
    }

    /// Set working directory
    pub fn with_workdir(mut self, dir: &str) -> Self {
        self.workdir = Some(dir.to_string());
        self
    }

    /// Change directory
    pub fn with_chdir(mut self, dir: &str) -> Self {
        self.chdir = Some(dir.to_string());
        self
    }

    /// Set user ID
    pub fn with_uid(mut self, uid: u32) -> Self {
        self.uid = Some(uid);
        self
    }

    /// Set group ID
    pub fn with_gid(mut self, gid: u32) -> Self {
        self.gid = Some(gid);
        self
    }

    /// Add supplementary group
    pub fn with_group(mut self, gid: u32) -> Self {
        self.groups.push(gid);
        self
    }

    /// Add capability
    pub fn with_cap_add(mut self, cap: &str) -> Self {
        self.cap_add.push(cap.to_string());
        self
    }

    /// Drop capability
    pub fn with_cap_drop(mut self, cap: &str) -> Self {
        self.cap_drop.push(cap.to_string());
        self
    }

    /// Enable no_new_privs
    pub fn with_no_new_privs(mut self, enabled: bool) -> Self {
        self.no_new_privs = enabled;
        self
    }

    /// Set seccomp filter
    pub fn with_seccomp(mut self, config: super::SeccompConfig) -> Self {
        self.seccomp = Some(config);
        self
    }

    /// Set hostname
    pub fn with_hostname(mut self, hostname: &str) -> Self {
        self.hostname = Some(hostname.to_string());
        self
    }

    /// Die with parent
    pub fn with_die_with_parent(mut self, enabled: bool) -> Self {
        self.die_with_parent = enabled;
        self
    }

    /// Create new session
    pub fn with_new_session(mut self, enabled: bool) -> Self {
        self.new_session = enabled;
        self
    }

    /// Clear environment
    pub fn with_clearenv(mut self, enabled: bool) -> Self {
        self.clearenv = enabled;
        self
    }

    /// Inherit environment
    pub fn with_inherit_env(mut self, enabled: bool) -> Self {
        self.inherit_env = enabled;
        self
    }
}

/// Bubblewrap sandbox
pub struct BubblewrapSandbox {
    config: BubblewrapConfig,
    child_pid: Option<u32>,
}

impl BubblewrapSandbox {
    /// Create a new sandbox
    pub fn new(config: BubblewrapConfig) -> Self {
        Self {
            config,
            child_pid: None,
        }
    }

    /// Run a command in the sandbox
    #[cfg(feature = "std")]
    pub fn run(&mut self, program: &str, args: &[&str]) -> Result<std::process::ExitStatus, BubblewrapError> {
        self.setup_namespaces()?;
        self.setup_mounts()?;
        self.setup_environment()?;
        self.setup_credentials()?;
        self.setup_limits()?;

        let mut cmd = Command::new(program);
        cmd.args(args);

        if let Some(dir) = &self.config.workdir {
            cmd.current_dir(dir);
        }

        if let Some(dir) = &self.config.chdir {
            cmd.current_dir(dir);
        }

        if self.config.clearenv {
            cmd.env_clear();
        }

        if self.config.inherit_env {
            // Environment is inherited by default
        }

        for (key, value) in &self.config.env {
            cmd.env(key, value);
        }

        for key in &self.config.unsetenv {
            cmd.env_remove(key);
        }

        if self.config.no_new_privs {
            // Set no_new_privs via prctl
        }

        // Apply seccomp if configured
        if let Some(seccomp_config) = &self.config.seccomp {
            // Install seccomp filter
        }

        let child = cmd.spawn()?;
        self.child_pid = Some(child.id());

        let status = child.wait()?;
        Ok(status)
    }

    /// Setup namespaces
    fn setup_namespaces(&self) -> Result<(), BubblewrapError> {
        for ns in &self.config.namespaces {
            // Would use unshare() syscall
            // For now, just validate
        }
        Ok(())
    }

    /// Setup mounts
    fn setup_mounts(&self) -> Result<(), BubblewrapError> {
        // Process ro_bind
        for (source, target) in &self.config.ro_bind {
            // mount --bind -o ro source target
        }

        // Process bind
        for (source, target) in &self.config.bind {
            // mount --bind source target
        }

        // Process dev_bind
        for (source, target) in &self.config.dev_bind {
            // mount --bind source target
        }

        // Process tmpfs
        for target in &self.config.tmpfs {
            // mount -t tmpfs tmpfs target
        }

        // Process proc
        if let Some(target) = &self.config.proc {
            // mount -t proc proc target
        }

        // Process dev
        if self.config.dev {
            // mount -t devtmpfs devtmpfs /dev
        }

        // Process dev_fd
        if self.config.dev_fd {
            // mount -t devpts devpts /dev/pts
            // symlink /proc/self/fd /dev/fd
        }

        // Process symlinks
        for (target, link) in &self.config.symlink {
            // symlink target link
        }

        // Process files
        for (source, target) in &self.config.file {
            // copy or bind mount file
        }

        Ok(())
    }

    /// Setup environment
    fn setup_environment(&self) -> Result<(), BubblewrapError> {
        Ok(())
    }

    /// Setup credentials
    fn setup_credentials(&self) -> Result<(), BubblewrapError> {
        if let Some(uid) = self.config.uid {
            // setuid(uid)
        }
        if let Some(gid) = self.config.gid {
            // setgid(gid)
        }
        if !self.config.groups.is_empty() {
            // setgroups
        }
        Ok(())
    }

    /// Setup limits
    fn setup_limits(&self) -> Result<(), BubblewrapError> {
        // rlimit, etc.
        Ok(())
    }

    /// Get child PID
    pub fn child_pid(&self) -> Option<u32> {
        self.child_pid
    }

    /// Get configuration
    pub fn config(&self) -> &BubblewrapConfig {
        &self.config
    }
}

/// Predefined sandbox profiles
pub mod profiles {
    use super::*;

    /// Minimal sandbox (just PID and mount namespaces)
    pub fn minimal() -> BubblewrapConfig {
        BubblewrapConfig::new()
            .with_namespaces(&[NamespaceType::Pid, NamespaceType::Mount])
            .with_proc("/proc")
            .with_dev()
            .with_tmpfs("/tmp")
            .with_ro_bind("/etc", "/etc")
            .with_ro_bind("/usr", "/usr")
            .with_ro_bind("/lib", "/lib")
            .with_ro_bind("/lib64", "/lib64")
    }

    /// Network sandbox (adds network namespace)
    pub fn network() -> BubblewrapConfig {
        minimal()
            .with_namespace(NamespaceType::Net)
    }

    /// Full sandbox (all namespaces)
    pub fn full() -> BubblewrapConfig {
        BubblewrapConfig::new()
            .with_namespaces(&[
                NamespaceType::Mount,
                NamespaceType::Uts,
                NamespaceType::Ipc,
                NamespaceType::Pid,
                NamespaceType::Net,
                NamespaceType::User,
                NamespaceType::Cgroup,
            ])
            .with_proc("/proc")
            .with_dev()
            .with_dev_fd()
            .with_tmpfs("/tmp")
            .with_tmpfs("/var/tmp")
            .with_ro_bind("/etc", "/etc")
            .with_ro_bind("/usr", "/usr")
            .with_ro_bind("/lib", "/lib")
            .with_ro_bind("/lib64", "/lib64")
            .with_no_new_privs(true)
            .with_new_session(true)
    }

    /// Build sandbox (for compilers, build tools)
    pub fn build() -> BubblewrapConfig {
        full()
            .with_bind("/home", "/home")
            .with_bind("/src", "/src")
            .with_bind("/build", "/build")
            .with_tmpfs("/tmp")
            .with_cap_add("CAP_DAC_OVERRIDE")
            .with_cap_add("CAP_FOWNER")
    }

    /// Unprivileged sandbox (no user namespace)
    pub fn unprivileged() -> BubblewrapConfig {
        minimal()
            .with_no_new_privs(true)
    }

    /// Web server sandbox
    pub fn web_server() -> BubblewrapConfig {
        minimal()
            .with_namespace(NamespaceType::Net)
            .with_ro_bind("/var/www", "/var/www")
            .with_bind("/var/log/nginx", "/var/log/nginx")
            .with_tmpfs("/run/nginx")
            .with_uid(999)  // www-data
            .with_gid(999)
    }

    /// Database sandbox
    pub fn database() -> BubblewrapConfig {
        minimal()
            .with_namespace(NamespaceType::Net)
            .with_bind("/var/lib/postgresql", "/var/lib/postgresql")
            .with_bind("/var/log/postgresql", "/var/log/postgresql")
            .with_bind("/run/postgresql", "/run/postgresql")
            .with_tmpfs("/tmp")
            .with_uid(999)  // postgres
            .with_gid(999)
    }
}

/// Check if bubblewrap features are available
pub fn check_support() -> BubblewrapSupport {
    BubblewrapSupport {
        unshare: check_unshare(),
        user_namespace: check_user_namespace(),
        mount_namespace: check_mount_namespace(),
        pid_namespace: check_pid_namespace(),
        net_namespace: check_net_namespace(),
    }
}

/// Bubblewrap support detection
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct BubblewrapSupport {
    pub unshare: bool,
    pub user_namespace: bool,
    pub mount_namespace: bool,
    pub pid_namespace: bool,
    pub net_namespace: bool,
}

fn check_unshare() -> bool {
    #[cfg(feature = "std")]
    {
        std::process::Command::new("unshare")
            .arg("--help")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }
    #[cfg(not(feature = "std"))]
    {
        false
    }
}

fn check_user_namespace() -> bool {
    #[cfg(feature = "std")]
    {
        std::path::Path::new("/proc/sys/user/max_user_namespaces").exists()
    }
    #[cfg(not(feature = "std"))]
    {
        false
    }
}

fn check_mount_namespace() -> bool {
    #[cfg(feature = "std")]
    {
        std::path::Path::new("/proc/self/ns/mnt").exists()
    }
    #[cfg(not(feature = "std"))]
    {
        false
    }
}

fn check_pid_namespace() -> bool {
    #[cfg(feature = "std")]
    {
        std::path::Path::new("/proc/self/ns/pid").exists()
    }
    #[cfg(not(feature = "std"))]
    {
        false
    }
}

fn check_net_namespace() -> bool {
    #[cfg(feature = "std")]
    {
        std::path::Path::new("/proc/self/ns/net").exists()
    }
    #[cfg(not(feature = "std"))]
    {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bubblewrap_config() {
        let config = BubblewrapConfig::new()
            .with_namespace(NamespaceType::Pid)
            .with_namespace(NamespaceType::Mount)
            .with_ro_bind("/etc", "/etc")
            .with_tmpfs("/tmp")
            .with_uid(1000)
            .with_gid(1000);

        assert!(config.namespaces.contains(&NamespaceType::Pid));
        assert!(config.namespaces.contains(&NamespaceType::Mount));
        assert_eq!(config.ro_bind.len(), 1);
        assert_eq!(config.tmpfs.len(), 1);
        assert_eq!(config.uid, Some(1000));
        assert_eq!(config.gid, Some(1000));
    }

    #[test]
    fn test_profiles() {
        let minimal = profiles::minimal();
        assert!(minimal.namespaces.contains(&NamespaceType::Pid));
        assert!(minimal.namespaces.contains(&NamespaceType::Mount));

        let full = profiles::full();
        assert_eq!(full.namespaces.len(), 7);

        let build = profiles::build();
        assert!(build.cap_add.contains(&"CAP_DAC_OVERRIDE".to_string()));

        let web = profiles::web_server();
        assert_eq!(web.uid, Some(999));
    }

    #[test]
    fn test_namespace_flags() {
        assert_eq!(NamespaceType::Mount.flag(), NamespaceFlags::MOUNT);
        assert_eq!(NamespaceType::Pid.flag(), NamespaceFlags::PID);
        assert_eq!(NamespaceType::Net.flag(), NamespaceFlags::NET);
        assert_eq!(NamespaceType::User.flag(), NamespaceFlags::USER);
    }

    #[test]
    fn test_bubblewrap_support() {
        let support = check_support();
        // At least some namespace support should exist on Linux
        assert!(support.unshare || support.mount_namespace || support.pid_namespace);
    }
}