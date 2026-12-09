//! Namespace sandbox implementation.

use std::path::PathBuf;
use portable_core::{Error, Result};
use nix::sched::{CloneFlags, unshare};
use nix::unistd::{getpid, Gid, Uid};
use std::fs;

/// Namespace configuration
#[derive(Debug, Clone)]
pub struct NamespaceConfig {
    pub unshare_user: bool,
    pub unshare_pid: bool,
    pub unshare_net: bool,
    pub unshare_ipc: bool,
    pub unshare_uts: bool,
    pub unshare_cgroup: bool,
    pub unshare_time: bool,
    pub mount_propagation: MountPropagation,
    pub rootfs: Option<PathBuf>,
}

impl NamespaceConfig {
    pub fn strict() -> Self {
        Self {
            unshare_user: true,
            unshare_pid: true,
            unshare_net: true,
            unshare_ipc: true,
            unshare_uts: true,
            unshare_cgroup: true,
            unshare_time: true,
            mount_propagation: MountPropagation::Private,
            rootfs: None,
        }
    }

    pub fn desktop() -> Self {
        Self {
            unshare_user: true,
            unshare_pid: true,
            unshare_net: false,
            unshare_ipc: true,
            unshare_uts: true,
            unshare_cgroup: false,
            unshare_time: false,
            mount_propagation: MountPropagation::Private,
            rootfs: None,
        }
    }

    pub fn minimal() -> Self {
        Self {
            unshare_user: false,
            unshare_pid: false,
            unshare_net: false,
            unshare_ipc: false,
            unshare_uts: false,
            unshare_cgroup: false,
            unshare_time: false,
            mount_propagation: MountPropagation::Shared,
            rootfs: None,
        }
    }
}

impl Default for NamespaceConfig {
    fn default() -> Self {
        Self::desktop()
    }
}

/// Mount propagation type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MountPropagation {
    Private,
    Shared,
    Slave,
    Unbindable,
}

/// Namespace sandbox
pub struct NamespaceSandbox {
    config: NamespaceConfig,
    applied: bool,
    original_uid: Option<u32>,
    original_gid: Option<u32>,
}

impl NamespaceSandbox {
    pub fn new(config: NamespaceConfig) -> Self {
        Self {
            config,
            applied: false,
            original_uid: None,
            original_gid: None,
        }
    }

    /// Apply namespace isolation
    pub fn apply(&mut self) -> Result<()> {
        if self.applied {
            return Ok(());
        }

        let mut flags = CloneFlags::empty();

        if self.config.unshare_user {
            flags |= CloneFlags::CLONE_NEWUSER;
        }
        if self.config.unshare_pid {
            flags |= CloneFlags::CLONE_NEWPID;
        }
        if self.config.unshare_net {
            flags |= CloneFlags::CLONE_NEWNET;
        }
        if self.config.unshare_ipc {
            flags |= CloneFlags::CLONE_NEWIPC;
        }
        if self.config.unshare_uts {
            flags |= CloneFlags::CLONE_NEWUTS;
        }
        if self.config.unshare_cgroup {
            flags |= CloneFlags::CLONE_NEWCGROUP;
        }
        if self.config.unshare_time {
            flags |= CloneFlags::CLONE_NEWTIME;
        }

        // Save original credentials
        self.original_uid = Some(nix::unistd::getuid().as_raw());
        self.original_gid = Some(nix::unistd::getgid().as_raw());

        // Unshare namespaces
        unshare(flags)
            .map_err(|e| Error::Internal(format!("unshare failed: {}", e)))?;

        // Setup user namespace mapping if needed
        if self.config.unshare_user {
            self.setup_user_mapping()?;
        }

        // Setup mount propagation
        self.setup_mount_propagation()?;

        // Setup rootfs if provided
        if let Some(rootfs) = &self.config.rootfs {
            self.setup_rootfs(rootfs)?;
        }

        self.applied = true;
        Ok(())
    }

    fn setup_user_mapping(&self) -> Result<()> {
        let uid = self.original_uid.unwrap();
        let gid = self.original_gid.unwrap();

        // Write uid_map
        let uid_map = format!("0 {} 1\n", uid);
        fs::write("/proc/self/uid_map", uid_map)
            .map_err(|e| Error::Internal(format!("Failed to write uid_map: {}", e)))?;

        // Write gid_map
        let gid_map = format!("0 {} 1\n", gid);
        fs::write("/proc/self/gid_map", gid_map)
            .map_err(|e| Error::Internal(format!("Failed to write gid_map: {}", e)))?;

        // Disable setgroups
        fs::write("/proc/self/setgroups", "deny")
            .map_err(|e| Error::Internal(format!("Failed to write setgroups: {}", e)))?;

        Ok(())
    }

    fn setup_mount_propagation(&self) -> Result<()> {
        let propagation = match self.config.mount_propagation {
            MountPropagation::Private => "private",
            MountPropagation::Shared => "shared",
            MountPropagation::Slave => "slave",
            MountPropagation::Unbindable => "unbindable",
        };

        // Make all mounts private by default
        let output = std::process::Command::new("mount")
            .args(["--make-rprivate", "/"])
            .output()
            .map_err(|e| Error::Internal(format!("mount failed: {}", e)))?;

        if !output.status.success() {
            return Err(Error::Internal(format!("Failed to set mount propagation: {}", String::from_utf8_lossy(&output.stderr))));
        }

        Ok(())
    }

    fn setup_rootfs(&self, rootfs: &PathBuf) -> Result<()> {
        // Bind mount rootfs as new root
        let output = std::process::Command::new("mount")
            .args(["--bind", rootfs.to_str().unwrap(), "/"])
            .output()
            .map_err(|e| Error::Internal(format!("mount failed: {}", e)))?;

        if !output.status.success() {
            return Err(Error::Internal(format!("Failed to bind mount rootfs: {}", String::from_utf8_lossy(&output.stderr))));
        }

        // Pivot root
        // This would require more complex setup with pivot_root syscall
        Ok(())
    }

    /// Run command in namespace
    pub fn run_command(&self, cmd: &str, args: &[&str]) -> Result<std::process::Output> {
        if !self.applied {
            return Err(Error::Internal("Namespace not applied".into()));
        }

        let mut command = std::process::Command::new(cmd);
        command.args(args);

        // Set up environment for namespaced process
        command.env("NAMESPACED", "1");

        let output = command.output()
            .map_err(|e| Error::Internal(format!("Command failed: {}", e)))?;

        Ok(output)
    }

    /// Check if applied
    pub fn is_applied(&self) -> bool {
        self.applied
    }

    /// Get config
    pub fn config(&self) -> &NamespaceConfig {
        &self.config
    }
}

/// Namespace builder
pub struct NamespaceBuilder {
    config: NamespaceConfig,
}

impl NamespaceBuilder {
    pub fn new() -> Self {
        Self {
            config: NamespaceConfig::default(),
        }
    }

    pub fn unshare_user(mut self, yes: bool) -> Self {
        self.config.unshare_user = yes;
        self
    }

    pub fn unshare_pid(mut self, yes: bool) -> Self {
        self.config.unshare_pid = yes;
        self
    }

    pub fn unshare_net(mut self, yes: bool) -> Self {
        self.config.unshare_net = yes;
        self
    }

    pub fn unshare_ipc(mut self, yes: bool) -> Self {
        self.config.unshare_ipc = yes;
        self
    }

    pub fn unshare_uts(mut self, yes: bool) -> Self {
        self.config.unshare_uts = yes;
        self
    }

    pub fn unshare_cgroup(mut self, yes: bool) -> Self {
        self.config.unshare_cgroup = yes;
        self
    }

    pub fn unshare_time(mut self, yes: bool) -> Self {
        self.config.unshare_time = yes;
        self
    }

    pub fn mount_propagation(mut self, propagation: MountPropagation) -> Self {
        self.config.mount_propagation = propagation;
        self
    }

    pub fn rootfs(mut self, path: PathBuf) -> Self {
        self.config.rootfs = Some(path);
        self
    }

    pub fn build(self) -> NamespaceSandbox {
        NamespaceSandbox::new(self.config)
    }
}

impl Default for NamespaceBuilder {
    fn default() -> Self {
        Self::new()
    }
}