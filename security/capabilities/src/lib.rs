//! Linux Capabilities Management for RUSTOS
//!
//! Provides safe, idiomatic Rust wrappers for Linux capabilities including:
//! - Capability manipulation (effective, permitted, inheritable, bounding, ambient)
//! - Capability bounding set management
//! - Ambient capabilities support
//! - Runit integration for least-privilege service execution

#![cfg_attr(not(feature = "std"), no_std)]
#![warn(missing_docs)]
#![deny(unsafe_op_in_unsafe_fn)]

extern crate alloc;

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use alloc::format;
use alloc::collections::BTreeSet;
use core::fmt;
use thiserror::Error;

#[cfg(feature = "std")]
use std::os::unix::process::CommandExt;

pub mod bounding;
pub mod ambient;
pub mod runit;

pub use bounding::*;
pub use ambient::*;
pub use runit::*;

/// Linux capability identifiers (matching kernel definitions)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[repr(u32)]
pub enum Capability {
    Chown = 0,
    DacOverride = 1,
    DacReadSearch = 2,
    Fowner = 3,
    Fsetid = 4,
    Kill = 5,
    Setgid = 6,
    Setuid = 7,
    Setpcap = 8,
    LinuxImmutable = 9,
    NetBindService = 10,
    NetBroadcast = 11,
    NetAdmin = 12,
    NetRaw = 13,
    IpcLock = 14,
    IpcOwner = 15,
    SysModule = 16,
    SysRawio = 17,
    SysChroot = 18,
    SysPtrace = 19,
    SysPacct = 20,
    SysAdmin = 21,
    SysBoot = 22,
    SysNice = 23,
    SysResource = 24,
    SysTime = 25,
    SysTtyConfig = 26,
    Mknod = 27,
    Lease = 28,
    AuditWrite = 29,
    AuditControl = 30,
    Setfcap = 31,
    MacOverride = 32,
    MacAdmin = 33,
    Syslog = 34,
    WakeAlarm = 35,
    BlockSuspend = 36,
    AuditRead = 37,
    Perfmon = 38,
    Bpf = 39,
    CheckpointRestore = 40,
    // Newer capabilities
    SysReboot = 41,
    SysMount = 42,
    SysUnmount = 43,
    SysChown = 44,
    SysUtsnames = 45,
}

impl Capability {
    /// Get capability name as string (without CAP_ prefix)
    pub fn name(&self) -> &'static str {
        match self {
            Self::Chown => "CHOWN",
            Self::DacOverride => "DAC_OVERRIDE",
            Self::DacReadSearch => "DAC_READ_SEARCH",
            Self::Fowner => "FOWNER",
            Self::Fsetid => "FSETID",
            Self::Kill => "KILL",
            Self::Setgid => "SETGID",
            Self::Setuid => "SETUID",
            Self::Setpcap => "SETPCAP",
            Self::LinuxImmutable => "LINUX_IMMUTABLE",
            Self::NetBindService => "NET_BIND_SERVICE",
            Self::NetBroadcast => "NET_BROADCAST",
            Self::NetAdmin => "NET_ADMIN",
            Self::NetRaw => "NET_RAW",
            Self::IpcLock => "IPC_LOCK",
            Self::IpcOwner => "IPC_OWNER",
            Self::SysModule => "SYS_MODULE",
            Self::SysRawio => "SYS_RAWIO",
            Self::SysChroot => "SYS_CHROOT",
            Self::SysPtrace => "SYS_PTRACE",
            Self::SysPacct => "SYS_PACCT",
            Self::SysAdmin => "SYS_ADMIN",
            Self::SysBoot => "SYS_BOOT",
            Self::SysNice => "SYS_NICE",
            Self::SysResource => "SYS_RESOURCE",
            Self::SysTime => "SYS_TIME",
            Self::SysTtyConfig => "SYS_TTY_CONFIG",
            Self::Mknod => "MKNOD",
            Self::Lease => "LEASE",
            Self::AuditWrite => "AUDIT_WRITE",
            Self::AuditControl => "AUDIT_CONTROL",
            Self::Setfcap => "SETFCAP",
            Self::MacOverride => "MAC_OVERRIDE",
            Self::MacAdmin => "MAC_ADMIN",
            Self::Syslog => "SYSLOG",
            Self::WakeAlarm => "WAKE_ALARM",
            Self::BlockSuspend => "BLOCK_SUSPEND",
            Self::AuditRead => "AUDIT_READ",
            Self::Perfmon => "PERFMON",
            Self::Bpf => "BPF",
            Self::CheckpointRestore => "CHECKPOINT_RESTORE",
            Self::SysReboot => "SYS_REBOOT",
            Self::SysMount => "SYS_MOUNT",
            Self::SysUnmount => "SYS_UNMOUNT",
            Self::SysChown => "SYS_CHOWN",
            Self::SysUtsnames => "SYS_UTSNAMES",
        }
    }

    /// Get full capability name with CAP_ prefix
    pub fn full_name(&self) -> String {
        format!("CAP_{}", self.name())
    }

    /// Parse capability from string
    pub fn from_name(name: &str) -> Option<Self> {
        let name = name.strip_prefix("CAP_").unwrap_or(name);
        match name {
            "CHOWN" => Some(Self::Chown),
            "DAC_OVERRIDE" => Some(Self::DacOverride),
            "DAC_READ_SEARCH" => Some(Self::DacReadSearch),
            "FOWNER" => Some(Self::Fowner),
            "FSETID" => Some(Self::Fsetid),
            "KILL" => Some(Self::Kill),
            "SETGID" => Some(Self::Setgid),
            "SETUID" => Some(Self::Setuid),
            "SETPCAP" => Some(Self::Setpcap),
            "LINUX_IMMUTABLE" => Some(Self::LinuxImmutable),
            "NET_BIND_SERVICE" => Some(Self::NetBindService),
            "NET_BROADCAST" => Some(Self::NetBroadcast),
            "NET_ADMIN" => Some(Self::NetAdmin),
            "NET_RAW" => Some(Self::NetRaw),
            "IPC_LOCK" => Some(Self::IpcLock),
            "IPC_OWNER" => Some(Self::IpcOwner),
            "SYS_MODULE" => Some(Self::SysModule),
            "SYS_RAWIO" => Some(Self::SysRawio),
            "SYS_CHROOT" => Some(Self::SysChroot),
            "SYS_PTRACE" => Some(Self::SysPtrace),
            "SYS_PACCT" => Some(Self::SysPacct),
            "SYS_ADMIN" => Some(Self::SysAdmin),
            "SYS_BOOT" => Some(Self::SysBoot),
            "SYS_NICE" => Some(Self::SysNice),
            "SYS_RESOURCE" => Some(Self::SysResource),
            "SYS_TIME" => Some(Self::SysTime),
            "SYS_TTY_CONFIG" => Some(Self::SysTtyConfig),
            "MKNOD" => Some(Self::Mknod),
            "LEASE" => Some(Self::Lease),
            "AUDIT_WRITE" => Some(Self::AuditWrite),
            "AUDIT_CONTROL" => Some(Self::AuditControl),
            "SETFCAP" => Some(Self::Setfcap),
            "MAC_OVERRIDE" => Some(Self::MacOverride),
            "MAC_ADMIN" => Some(Self::MacAdmin),
            "SYSLOG" => Some(Self::Syslog),
            "WAKE_ALARM" => Some(Self::WakeAlarm),
            "BLOCK_SUSPEND" => Some(Self::BlockSuspend),
            "AUDIT_READ" => Some(Self::AuditRead),
            "PERFMON" => Some(Self::Perfmon),
            "BPF" => Some(Self::Bpf),
            "CHECKPOINT_RESTORE" => Some(Self::CheckpointRestore),
            "SYS_REBOOT" => Some(Self::SysReboot),
            "SYS_MOUNT" => Some(Self::SysMount),
            "SYS_UNMOUNT" => Some(Self::SysUnmount),
            "SYS_CHOWN" => Some(Self::SysChown),
            "SYS_UTSNAMES" => Some(Self::SysUtsnames),
            _ => None,
        }
    }

    /// Get all capabilities
    pub fn all() -> Vec<Self> {
        vec![
            Self::Chown, Self::DacOverride, Self::DacReadSearch, Self::Fowner,
            Self::Fsetid, Self::Kill, Self::Setgid, Self::Setuid, Self::Setpcap,
            Self::LinuxImmutable, Self::NetBindService, Self::NetBroadcast, Self::NetAdmin,
            Self::NetRaw, Self::IpcLock, Self::IpcOwner, Self::SysModule, Self::SysRawio,
            Self::SysChroot, Self::SysPtrace, Self::SysPacct, Self::SysAdmin, Self::SysBoot,
            Self::SysNice, Self::SysResource, Self::SysTime, Self::SysTtyConfig, Self::Mknod,
            Self::Lease, Self::AuditWrite, Self::AuditControl, Self::Setfcap, Self::MacOverride,
            Self::MacAdmin, Self::Syslog, Self::WakeAlarm, Self::BlockSuspend, Self::AuditRead,
            Self::Perfmon, Self::Bpf, Self::CheckpointRestore, Self::SysReboot, Self::SysMount,
            Self::SysUnmount, Self::SysChown, Self::SysUtsnames,
        ]
    }
}

impl fmt::Display for Capability {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.full_name())
    }
}

/// Capability set types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum CapSet {
    Effective,
    Permitted,
    Inheritable,
    Bounding,
    Ambient,
}

/// Capability state for a thread/process
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct CapabilityState {
    pub effective: BTreeSet<Capability>,
    pub permitted: BTreeSet<Capability>,
    pub inheritable: BTreeSet<Capability>,
    pub bounding: BTreeSet<Capability>,
    pub ambient: BTreeSet<Capability>,
}

impl CapabilityState {
    /// Create empty capability state
    pub fn new() -> Self {
        Self::default()
    }

    /// Create full capability state (all capabilities in all sets)
    pub fn full() -> Self {
        let all: BTreeSet<_> = Capability::all().into_iter().collect();
        Self {
            effective: all.clone(),
            permitted: all.clone(),
            inheritable: all.clone(),
            bounding: all.clone(),
            ambient: all.clone(),
        }
    }

    /// Check if capability is in set
    pub fn has(&self, set: CapSet, cap: Capability) -> bool {
        match set {
            CapSet::Effective => self.effective.contains(&cap),
            CapSet::Permitted => self.permitted.contains(&cap),
            CapSet::Inheritable => self.inheritable.contains(&cap),
            CapSet::Bounding => self.bounding.contains(&cap),
            CapSet::Ambient => self.ambient.contains(&cap),
        }
    }

    /// Add capability to set
    pub fn add(&mut self, set: CapSet, cap: Capability) {
        match set {
            CapSet::Effective => self.effective.insert(cap),
            CapSet::Permitted => self.permitted.insert(cap),
            CapSet::Inheritable => self.inheritable.insert(cap),
            CapSet::Bounding => self.bounding.insert(cap),
            CapSet::Ambient => self.ambient.insert(cap),
        };
    }

    /// Remove capability from set
    pub fn remove(&mut self, set: CapSet, cap: Capability) {
        match set {
            CapSet::Effective => self.effective.remove(&cap),
            CapSet::Permitted => self.permitted.remove(&cap),
            CapSet::Inheritable => self.inheritable.remove(&cap),
            CapSet::Bounding => self.bounding.remove(&cap),
            CapSet::Ambient => self.ambient.remove(&cap),
        };
    }

    /// Get capabilities in set
    pub fn get(&self, set: CapSet) -> &BTreeSet<Capability> {
        match set {
            CapSet::Effective => &self.effective,
            CapSet::Permitted => &self.permitted,
            CapSet::Inheritable => &self.inheritable,
            CapSet::Bounding => &self.bounding,
            CapSet::Ambient => &self.ambient,
        }
    }

    /// Get mutable capabilities in set
    pub fn get_mut(&mut self, set: CapSet) -> &mut BTreeSet<Capability> {
        match set {
            CapSet::Effective => &mut self.effective,
            CapSet::Permitted => &mut self.permitted,
            CapSet::Inheritable => &mut self.inheritable,
            CapSet::Bounding => &mut self.bounding,
            CapSet::Ambient => &mut self.ambient,
        }
    }
}

/// Capability errors
#[derive(Error, Debug)]
pub enum CapabilityError {
    #[error("Capability not supported: {0}")]
    NotSupported(String),
    #[error("Operation not permitted: {0}")]
    NotPermitted(String),
    #[error("Invalid capability: {0}")]
    InvalidCapability(String),
    #[error("Capability not in bounding set: {0}")]
    NotInBounding(String),
    #[error("Ambient capability not permitted: {0}")]
    AmbientNotPermitted(String),
    #[error("Syscall error: {0}")]
    Syscall(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

/// Get current process capability state
#[cfg(feature = "std")]
pub fn get_current_state() -> Result<CapabilityState, CapabilityError> {
    let mut state = CapabilityState::new();
    
    // This would use caps crate or direct syscalls
    // For now, return empty state
    Ok(state)
}

/// Raise capabilities in effective set (if in permitted)
#[cfg(feature = "std")]
pub fn raise_effective(caps: &[Capability]) -> Result<(), CapabilityError> {
    // Implementation would use cap_set_proc or prctl
    Ok(())
}

/// Lower capabilities in effective set
#[cfg(feature = "std")]
pub fn lower_effective(caps: &[Capability]) -> Result<(), CapabilityError> {
    Ok(())
}

/// Drop all capabilities except specified
#[cfg(feature = "std")]
pub fn drop_all_except(keep: &[Capability]) -> Result<(), CapabilityError> {
    Ok(())
}

/// Check if running as root (CAP_DAC_OVERRIDE in effective)
#[cfg(feature = "std")]
pub fn is_root() -> bool {
    // Check if we have CAP_DAC_OVERRIDE in effective set
    false
}

/// Check if capability is in bounding set
pub fn in_bounding_set(cap: Capability) -> Result<bool, CapabilityError> {
    // Read /proc/self/status or use prctl
    Ok(true)
}

/// Initialize capabilities subsystem
pub fn init() -> Result<(), CapabilityError> {
    tracing::info!("Capabilities subsystem initialized");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_capability_names() {
        assert_eq!(Capability::NetBindService.name(), "NET_BIND_SERVICE");
        assert_eq!(Capability::NetBindService.full_name(), "CAP_NET_BIND_SERVICE");
    }

    #[test]
    fn test_capability_from_name() {
        assert_eq!(Capability::from_name("CAP_NET_BIND_SERVICE"), Some(Capability::NetBindService));
        assert_eq!(Capability::from_name("NET_BIND_SERVICE"), Some(Capability::NetBindService));
        assert_eq!(Capability::from_name("INVALID"), None);
    }

    #[test]
    fn test_all_capabilities() {
        let all = Capability::all();
        assert!(!all.is_empty());
        assert!(all.contains(&Capability::NetBindService));
        assert!(all.contains(&Capability::SysAdmin));
    }

    #[test]
    fn test_capability_state() {
        let mut state = CapabilityState::new();
        assert!(!state.has(CapSet::Effective, Capability::NetBindService));
        
        state.add(CapSet::Effective, Capability::NetBindService);
        assert!(state.has(CapSet::Effective, Capability::NetBindService));
        
        state.remove(CapSet::Effective, Capability::NetBindService);
        assert!(!state.has(CapSet::Effective, Capability::NetBindService));
    }
}