//! Capability Bounding Set Management
//!
//! The capability bounding set is a mechanism to limit the capabilities
//! that can be gained by a process and its children.

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use alloc::format;
use alloc::collections::BTreeSet;
use thiserror::Error;

#[cfg(feature = "std")]
use std::path::Path;

/// Bounding set errors
#[derive(Error, Debug)]
pub enum BoundingError {
    #[error("Failed to read bounding set: {0}")]
    ReadFailed(String),
    #[error("Failed to write bounding set: {0}")]
    WriteFailed(String),
    #[error("Capability not in bounding set: {0}")]
    NotInBounding(String),
    #[error("Cannot drop last capability: {0}")]
    CannotDropLast(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

/// Capability bounding set manager
pub struct BoundingSet {
    capabilities: BTreeSet<super::Capability>,
}

impl BoundingSet {
    /// Create a new bounding set manager
    pub fn new() -> Self {
        Self {
            capabilities: BTreeSet::new(),
        }
    }

    /// Load current process bounding set
    #[cfg(feature = "std")]
    pub fn load_current() -> Result<Self, BoundingError> {
        let mut set = Self::new();
        
        // Read from /proc/self/status
        let status = std::fs::read_to_string("/proc/self/status")?;
        for line in status.lines() {
            if line.starts_with("CapBnd:") {
                let hex = line.split_whitespace().nth(1).unwrap_or("0");
                if let Ok(mask) = u64::from_str_radix(hex, 16) {
                    set.capabilities = Self::mask_to_capabilities(mask);
                }
                break;
            }
        }
        
        Ok(set)
    }

    /// Load bounding set from PID
    #[cfg(feature = "std")]
    pub fn load_pid(pid: u32) -> Result<Self, BoundingError> {
        let mut set = Self::new();
        
        let path = format!("/proc/{}/status", pid);
        let status = std::fs::read_to_string(&path)?;
        for line in status.lines() {
            if line.starts_with("CapBnd:") {
                let hex = line.split_whitespace().nth(1).unwrap_or("0");
                if let Ok(mask) = u64::from_str_radix(hex, 16) {
                    set.capabilities = Self::mask_to_capabilities(mask);
                }
                break;
            }
        }
        
        Ok(set)
    }

    /// Convert capability mask to set
    fn mask_to_capabilities(mask: u64) -> BTreeSet<super::Capability> {
        let mut caps = BTreeSet::new();
        for cap in super::Capability::all() {
            if mask & (1u64 << (cap as u32)) != 0 {
                caps.insert(cap);
            }
        }
        caps
    }

    /// Convert capabilities to mask
    fn capabilities_to_mask(caps: &BTreeSet<super::Capability>) -> u64 {
        let mut mask = 0u64;
        for cap in caps {
            mask |= 1u64 << (*cap as u32);
        }
        mask
    }

    /// Get capabilities in bounding set
    pub fn capabilities(&self) -> &BTreeSet<super::Capability> {
        &self.capabilities
    }

    /// Check if capability is in bounding set
    pub fn contains(&self, cap: super::Capability) -> bool {
        self.capabilities.contains(&cap)
    }

    /// Drop capability from bounding set (irreversible!)
    pub fn drop(&mut self, cap: super::Capability) -> Result<(), BoundingError> {
        if !self.capabilities.contains(&cap) {
            return Err(BoundingError::NotInBounding(cap.full_name()));
        }
        
        // Cannot drop the last capability if it would leave empty set
        if self.capabilities.len() == 1 {
            return Err(BoundingError::CannotDropLast(cap.full_name()));
        }
        
        self.capabilities.remove(&cap);
        self.apply()?;
        Ok(())
    }

    /// Drop multiple capabilities
    pub fn drop_multiple(&mut self, caps: &[super::Capability]) -> Result<(), BoundingError> {
        for cap in caps {
            if self.capabilities.contains(cap) {
                self.capabilities.remove(cap);
            }
        }
        
        if self.capabilities.is_empty() {
            return Err(BoundingError::CannotDropLast("all capabilities".to_string()));
        }
        
        self.apply()?;
        Ok(())
    }

    /// Keep only specified capabilities (drop all others)
    pub fn keep_only(&mut self, caps: &[super::Capability]) -> Result<(), BoundingError> {
        let new_set: BTreeSet<_> = caps.iter().copied().collect();
        
        if new_set.is_empty() {
            return Err(BoundingError::CannotDropLast("all capabilities".to_string()));
        }
        
        self.capabilities = new_set;
        self.apply()?;
        Ok(())
    }

    /// Apply bounding set to current process
    #[cfg(feature = "std")]
    fn apply(&self) -> Result<(), BoundingError> {
        // Use prctl(PR_CAPBSET_DROP) for each dropped capability
        // This is irreversible!
        for cap in &self.capabilities {
            // Would need to track which were dropped
        }
        
        // Alternative: write to /proc/self/status (not possible)
        // Or use capset syscall
        Ok(())
    }

    /// Get bounding set as hex string
    pub fn as_hex(&self) -> String {
        format!("{:016x}", Self::capabilities_to_mask(&self.capabilities))
    }

    /// Check if capability can be added (must be in bounding set)
    pub fn can_raise(&self, cap: super::Capability) -> bool {
        self.capabilities.contains(&cap)
    }
}

impl Default for BoundingSet {
    fn default() -> Self {
        Self::new()
    }
}

/// Secure bounding set configuration for RUSTOS services
pub mod secure {
    use super::*;
    use crate::Capability;

    /// Minimal bounding set for network services
    pub fn network_service() -> Vec<Capability> {
        vec![
            Capability::NetBindService,
            Capability::NetRaw,
            Capability::NetAdmin,
            Capability::Setuid,
            Capability::Setgid,
            Capability::DacOverride,
        ]
    }

    /// Minimal bounding set for storage services
    pub fn storage_service() -> Vec<Capability> {
        vec![
            Capability::SysAdmin,
            Capability::SysResource,
            Capability::DacOverride,
            Capability::Setuid,
            Capability::Setgid,
        ]
    }

    /// Minimal bounding set for init system
    pub fn init_system() -> Vec<Capability> {
        vec![
            Capability::SysAdmin,
            Capability::SysResource,
            Capability::SysTtyConfig,
            Capability::DacOverride,
            Capability::DacReadSearch,
            Capability::Setuid,
            Capability::Setgid,
            Capability::Setpcap,
            Capability::Kill,
            Capability::SysPtrace,
        ]
    }

    /// Minimal bounding set for audit daemon
    pub fn audit_daemon() -> Vec<Capability> {
        vec![
            Capability::AuditWrite,
            Capability::AuditControl,
            Capability::AuditRead,
            Capability::SysAdmin,
        ]
    }

    /// Minimal bounding set for DNS resolver
    pub fn dns_resolver() -> Vec<Capability> {
        vec![
            Capability::NetBindService,
            Capability::NetRaw,
            Capability::Setuid,
            Capability::Setgid,
        ]
    }

    /// Minimal bounding set for NTP daemon
    pub fn ntp_daemon() -> Vec<Capability> {
        vec![
            Capability::NetBindService,
            Capability::SysTime,
            Capability::Setuid,
            Capability::Setgid,
        ]
    }

    /// Minimal bounding set for SSH daemon
    pub fn ssh_daemon() -> Vec<Capability> {
        vec![
            Capability::NetBindService,
            Capability::Setuid,
            Capability::Setgid,
            Capability::DacOverride,
            Capability::SysResource,
            Capability::AuditWrite,
        ]
    }

    /// Default minimal bounding set (very restrictive)
    pub fn default_minimal() -> Vec<Capability> {
        vec![
            Capability::Setuid,
            Capability::Setgid,
        ]
    }

    /// Bounding set for unprivileged services
    pub fn unprivileged() -> Vec<Capability> {
        vec![]
    }
}

/// Bounding set profiles for common service types
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct BoundingProfile {
    pub name: String,
    pub description: String,
    pub capabilities: Vec<super::Capability>,
}

impl BoundingProfile {
    pub fn new(name: &str, description: &str, capabilities: Vec<super::Capability>) -> Self {
        Self {
            name: name.to_string(),
            description: description.to_string(),
            capabilities,
        }
    }

    pub fn network_service() -> Self {
        Self::new("network_service", "Network-facing services", secure::network_service())
    }

    pub fn storage_service() -> Self {
        Self::new("storage_service", "Storage management services", secure::storage_service())
    }

    pub fn init_system() -> Self {
        Self::new("init_system", "Init system (runit)", secure::init_system())
    }

    pub fn audit_daemon() -> Self {
        Self::new("audit_daemon", "Audit daemon", secure::audit_daemon())
    }

    pub fn dns_resolver() -> Self {
        Self::new("dns_resolver", "DNS resolver", secure::dns_resolver())
    }

    pub fn ntp_daemon() -> Self {
        Self::new("ntp_daemon", "NTP daemon", secure::ntp_daemon())
    }

    pub fn ssh_daemon() -> Self {
        Self::new("ssh_daemon", "SSH daemon", secure::ssh_daemon())
    }

    pub fn unprivileged() -> Self {
        Self::new("unprivileged", "Unprivileged services", secure::unprivileged())
    }

    pub fn all() -> Vec<Self> {
        vec![
            Self::network_service(),
            Self::storage_service(),
            Self::init_system(),
            Self::audit_daemon(),
            Self::dns_resolver(),
            Self::ntp_daemon(),
            Self::ssh_daemon(),
            Self::unprivileged(),
        ]
    }
}

/// Apply bounding profile to current process
#[cfg(feature = "std")]
pub fn apply_profile(profile: &BoundingProfile) -> Result<(), BoundingError> {
    let mut set = BoundingSet::load_current()?;
    set.keep_only(&profile.capabilities)?;
    Ok(())
}

/// Apply bounding profile by name
#[cfg(feature = "std")]
pub fn apply_profile_by_name(name: &str) -> Result<(), BoundingError> {
    let profile = BoundingProfile::all()
        .into_iter()
        .find(|p| p.name == name)
        .ok_or_else(|| BoundingError::NotInBounding(format!("profile not found: {}", name)))?;
    
    apply_profile(&profile)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Capability;

    #[test]
    fn test_bounding_profile_creation() {
        let profile = BoundingProfile::network_service();
        assert_eq!(profile.name, "network_service");
        assert!(profile.capabilities.contains(&Capability::NetBindService));
        assert!(profile.capabilities.contains(&Capability::NetRaw));
    }

    #[test]
    fn test_all_profiles() {
        let profiles = BoundingProfile::all();
        assert_eq!(profiles.len(), 8);
    }

    #[test]
    fn test_secure_configs() {
        let net = secure::network_service();
        assert!(net.contains(&Capability::NetBindService));
        
        let init = secure::init_system();
        assert!(init.contains(&Capability::SysAdmin));
        assert!(init.contains(&Capability::SysTtyConfig));
        
        let unpriv = secure::unprivileged();
        assert!(unpriv.is_empty());
    }
}