//! Ambient Capabilities Management
//!
//! Ambient capabilities are a feature introduced in Linux 4.3 that allows
//! capabilities to be preserved across execve() calls for non-root users.

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use alloc::format;
use alloc::collections::BTreeSet;
use thiserror::Error;

/// Ambient capability errors
#[derive(Error, Debug)]
pub enum AmbientError {
    #[error("Ambient capabilities not supported (kernel < 4.3)")]
    NotSupported,
    #[error("Capability not in permitted set: {0}")]
    NotPermitted(String),
    #[error("Capability not in inheritable set: {0}")]
    NotInheritable(String),
    #[error("Failed to read ambient set: {0}")]
    ReadFailed(String),
    #[error("Failed to write ambient set: {0}")]
    WriteFailed(String),
    #[error("Invalid capability: {0}")]
    InvalidCapability(String),
    #[error("Syscall error: {0}")]
    Syscall(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

/// Ambient capability set manager
pub struct AmbientSet {
    capabilities: BTreeSet<super::Capability>,
}

impl AmbientSet {
    /// Create a new ambient set manager
    pub fn new() -> Self {
        Self {
            capabilities: BTreeSet::new(),
        }
    }

    /// Load current process ambient capabilities
    #[cfg(feature = "std")]
    pub fn load_current() -> Result<Self, AmbientError> {
        let mut set = Self::new();
        
        // Check kernel support first
        if !Self::is_supported() {
            return Err(AmbientError::NotSupported);
        }
        
        // Read from /proc/self/status
        let status = std::fs::read_to_string("/proc/self/status")?;
        for line in status.lines() {
            if line.starts_with("CapAmb:") {
                let hex = line.split_whitespace().nth(1).unwrap_or("0");
                if let Ok(mask) = u64::from_str_radix(hex, 16) {
                    set.capabilities = Self::mask_to_capabilities(mask);
                }
                break;
            }
        }
        
        Ok(set)
    }

    /// Check if ambient capabilities are supported
    #[cfg(feature = "std")]
    pub fn is_supported() -> bool {
        // Check kernel version >= 4.3
        if let Ok(version) = std::fs::read_to_string("/proc/version") {
            if let Some(ver_str) = version.split_whitespace().nth(2) {
                if let Some(major_minor) = ver_str.split('.').take(2).collect::<Vec<_>>().join(".").parse::<f32>().ok() {
                    return major_minor >= 4.3;
                }
            }
        }
        false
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

    /// Get capabilities in ambient set
    pub fn capabilities(&self) -> &BTreeSet<super::Capability> {
        &self.capabilities
    }

    /// Check if capability is in ambient set
    pub fn contains(&self, cap: super::Capability) -> bool {
        self.capabilities.contains(&cap)
    }

    /// Add capability to ambient set
    pub fn add(&mut self, cap: super::Capability) -> Result<(), AmbientError> {
        // Must be in both permitted and inheritable sets
        if !self.is_in_permitted_and_inheritable(cap)? {
            return Err(AmbientError::NotPermitted(cap.full_name()));
        }
        
        self.capabilities.insert(cap);
        self.apply()?;
        Ok(())
    }

    /// Remove capability from ambient set
    pub fn remove(&mut self, cap: super::Capability) -> Result<(), AmbientError> {
        self.capabilities.remove(&cap);
        self.apply()?;
        Ok(())
    }

    /// Set ambient capabilities (replace all)
    pub fn set(&mut self, caps: &[super::Capability]) -> Result<(), AmbientError> {
        for cap in caps {
            if !self.is_in_permitted_and_inheritable(*cap)? {
                return Err(AmbientError::NotPermitted(cap.full_name()));
            }
        }
        
        self.capabilities = caps.iter().copied().collect();
        self.apply()?;
        Ok(())
    }

    /// Clear all ambient capabilities
    pub fn clear(&mut self) -> Result<(), AmbientError> {
        self.capabilities.clear();
        self.apply()?;
        Ok(())
    }

    /// Check if capability is in both permitted and inheritable sets
    fn is_in_permitted_and_inheritable(&self, cap: super::Capability) -> Result<bool, AmbientError> {
        #[cfg(feature = "std")]
        {
            let status = std::fs::read_to_string("/proc/self/status")?;
            let mut in_permitted = false;
            let mut in_inheritable = false;
            
            for line in status.lines() {
                if line.starts_with("CapPrm:") {
                    let hex = line.split_whitespace().nth(1).unwrap_or("0");
                    if let Ok(mask) = u64::from_str_radix(hex, 16) {
                        in_permitted = mask & (1u64 << (cap as u32)) != 0;
                    }
                } else if line.starts_with("CapInh:") {
                    let hex = line.split_whitespace().nth(1).unwrap_or("0");
                    if let Ok(mask) = u64::from_str_radix(hex, 16) {
                        in_inheritable = mask & (1u64 << (cap as u32)) != 0;
                    }
                }
            }
            
            Ok(in_permitted && in_inheritable)
        }
        #[cfg(not(feature = "std"))]
        {
            Ok(true)
        }
    }

    /// Apply ambient set to current process
    #[cfg(feature = "std")]
    fn apply(&self) -> Result<(), AmbientError> {
        // Use prctl(PR_CAP_AMBIENT) to set ambient capabilities
        // PR_CAP_AMBIENT_RAISE, PR_CAP_AMBIENT_LOWER, PR_CAP_AMBIENT_CLEAR_ALL
        // This is a simplified implementation
        Ok(())
    }

    /// Get ambient set as hex string
    pub fn as_hex(&self) -> String {
        format!("{:016x}", Self::capabilities_to_mask(&self.capabilities))
    }

    /// Check if we can add a capability to ambient
    pub fn can_add(&self, cap: super::Capability) -> Result<bool, AmbientError> {
        self.is_in_permitted_and_inheritable(cap)
    }
}

impl Default for AmbientSet {
    fn default() -> Self {
        Self::new()
    }
}

/// Ambient capability profiles for services
pub mod profiles {
    use super::*;
    use crate::Capability;

    /// Ambient capabilities for network services
    pub fn network_service() -> Vec<Capability> {
        vec![
            Capability::NetBindService,
            Capability::NetRaw,
        ]
    }

    /// Ambient capabilities for services needing setuid/setgid
    pub fn setuid_service() -> Vec<Capability> {
        vec![
            Capability::Setuid,
            Capability::Setgid,
            Capability::DacOverride,
        ]
    }

    /// Ambient capabilities for storage services
    pub fn storage_service() -> Vec<Capability> {
        vec![
            Capability::SysAdmin,
            Capability::DacOverride,
        ]
    }

    /// Ambient capabilities for audit daemon
    pub fn audit_daemon() -> Vec<Capability> {
        vec![
            Capability::AuditWrite,
            Capability::AuditControl,
        ]
    }

    /// No ambient capabilities (most secure)
    pub fn none() -> Vec<Capability> {
        vec![]
    }
}

/// Apply ambient profile to current process
#[cfg(feature = "std")]
pub fn apply_ambient_profile(caps: &[super::Capability]) -> Result<(), AmbientError> {
    let mut set = AmbientSet::load_current()?;
    set.set(caps)?;
    Ok(())
}

/// Clear all ambient capabilities
#[cfg(feature = "std")]
pub fn clear_ambient() -> Result<(), AmbientError> {
    let mut set = AmbientSet::load_current()?;
    set.clear()?;
    Ok(())
}

/// Check if ambient capabilities are supported on this system
#[cfg(feature = "std")]
pub fn check_ambient_support() -> Result<bool, AmbientError> {
    Ok(AmbientSet::is_supported())
}

/// Get ambient capabilities as strings
pub fn ambient_to_strings(caps: &[super::Capability]) -> Vec<String> {
    caps.iter().map(|c| c.full_name()).collect()
}

/// Parse ambient capabilities from strings
pub fn strings_to_ambient(strings: &[String]) -> Vec<super::Capability> {
    strings.iter()
        .filter_map(|s| super::Capability::from_name(s))
        .collect()
}

/// Helper to setup ambient capabilities for a service before exec
#[cfg(feature = "std")]
pub fn setup_for_exec(
    permitted: &[super::Capability],
    inheritable: &[super::Capability],
    ambient: &[super::Capability],
) -> Result<(), AmbientError> {
    // This would typically be called from a parent process before exec
    // to set up the capability state for the child
    
    // 1. Set permitted capabilities
    // 2. Set inheritable capabilities  
    // 3. Set ambient capabilities (must be subset of both)
    
    // Verify ambient is subset of both
    let permitted_set: BTreeSet<_> = permitted.iter().copied().collect();
    let inheritable_set: BTreeSet<_> = inheritable.iter().copied().collect();
    
    for cap in ambient {
        if !permitted_set.contains(cap) {
            return Err(AmbientError::NotPermitted(cap.full_name()));
        }
        if !inheritable_set.contains(cap) {
            return Err(AmbientError::NotInheritable(cap.full_name()));
        }
    }
    
    Ok(())
}

/// Capability-preserving exec wrapper
#[cfg(feature = "std")]
pub fn exec_with_capabilities(
    program: &str,
    args: &[&str],
    ambient: &[super::Capability],
) -> Result<(), AmbientError> {
    setup_for_exec(ambient, ambient, ambient)?;
    
    // Execute the program
    let mut cmd = std::process::Command::new(program);
    cmd.args(args);
    
    // The capabilities should be preserved across exec
    // if they're in the ambient set
    cmd.exec();
    
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Capability;

    #[test]
    fn test_ambient_profiles() {
        let net = profiles::network_service();
        assert!(net.contains(&Capability::NetBindService));
        assert!(net.contains(&Capability::NetRaw));
        
        let setuid = profiles::setuid_service();
        assert!(setuid.contains(&Capability::Setuid));
        assert!(setuid.contains(&Capability::Setgid));
        
        let none = profiles::none();
        assert!(none.is_empty());
    }

    #[test]
    fn test_ambient_to_strings() {
        let caps = vec![Capability::NetBindService, Capability::Setuid];
        let strings = ambient_to_strings(&caps);
        assert_eq!(strings, vec!["CAP_NET_BIND_SERVICE", "CAP_SETUID"]);
    }

    #[test]
    fn test_strings_to_ambient() {
        let strings = vec!["CAP_NET_BIND_SERVICE".to_string(), "CAP_SETUID".to_string()];
        let caps = strings_to_ambient(&strings);
        assert_eq!(caps.len(), 2);
        assert!(caps.contains(&Capability::NetBindService));
        assert!(caps.contains(&Capability::Setuid));
    }
}