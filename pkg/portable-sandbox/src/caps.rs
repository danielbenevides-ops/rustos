//! Capability sandbox implementation.

use std::collections::HashSet;
use portable_core::{Error, Result};
use caps::{CapSet, Capability, cap_get_proc, cap_set_proc, cap_free, cap_init, cap_set_flag};

/// Capability set
#[derive(Debug, Clone)]
pub struct CapabilitySet {
    pub effective: HashSet<Capability>,
    pub permitted: HashSet<Capability>,
    pub inheritable: HashSet<Capability>,
    pub bounding: HashSet<Capability>,
    pub ambient: HashSet<Capability>,
}

impl CapabilitySet {
    pub fn new() -> Self {
        Self {
            effective: HashSet::new(),
            permitted: HashSet::new(),
            inheritable: HashSet::new(),
            bounding: HashSet::new(),
            ambient: HashSet::new(),
        }
    }

    pub fn all() -> Self {
        let all_caps: HashSet<_> = (0..=caps::CAP_LAST_CAP)
            .filter_map(|n| Capability::from_raw(n))
            .collect();
        
        Self {
            effective: all_caps.clone(),
            permitted: all_caps.clone(),
            inheritable: all_caps.clone(),
            bounding: all_caps.clone(),
            ambient: all_caps.clone(),
        }
    }

    pub fn minimal() -> Self {
        Self::new()
    }

    pub fn default() -> Self {
        let mut set = Self::new();
        // Keep commonly needed capabilities
        set.effective.extend([
            Capability::CAP_DAC_OVERRIDE,
            Capability::CAP_CHOWN,
            Capability::CAP_FOWNER,
            Capability::CAP_SETGID,
            Capability::CAP_SETUID,
        ]);
        set.permitted = set.effective.clone();
        set.inheritable = set.effective.clone();
        set.bounding = set.effective.clone();
        set
    }

    pub fn add(mut self, cap: Capability) -> Self {
        self.effective.insert(cap);
        self.permitted.insert(cap);
        self.inheritable.insert(cap);
        self.bounding.insert(cap);
        self
    }

    pub fn remove(mut self, cap: Capability) -> Self {
        self.effective.remove(&cap);
        self.permitted.remove(&cap);
        self.inheritable.remove(&cap);
        self.bounding.remove(&cap);
        self.ambient.remove(&cap);
        self
    }

    pub fn drop_all(mut self) -> Self {
        self.effective.clear();
        self.permitted.clear();
        self.inheritable.clear();
        self.bounding.clear();
        self.ambient.clear();
        self
    }
}

impl Default for CapabilitySet {
    fn default() -> Self {
        Self::default()
    }
}

/// Capability sandbox
pub struct CapabilitySandbox {
    capability_set: CapabilitySet,
    applied: bool,
    original_caps: Option<caps::CapUserData>,
}

impl CapabilitySandbox {
    pub fn new(capability_set: CapabilitySet) -> Self {
        Self {
            capability_set,
            applied: false,
            original_caps: None,
        }
    }

    /// Apply capability restrictions
    pub fn apply(&mut self) -> Result<()> {
        if self.applied {
            return Ok(());
        }

        // Get current capabilities
        let current = cap_get_proc()
            .map_err(|e| Error::Internal(format!("Failed to get capabilities: {}", e)))?;
        
        self.original_caps = Some(current);

        // Create new capability set
        let mut new_caps = cap_init()
            .map_err(|e| Error::Internal(format!("Failed to init capabilities: {}", e)))?;

        // Set effective capabilities
        let effective: Vec<Capability> = self.capability_set.effective.iter().cloned().collect();
        cap_set_flag(new_caps, CapSet::Effective, &effective, true)
            .map_err(|e| Error::Internal(format!("Failed to set effective caps: {}", e)))?;

        // Set permitted capabilities
        let permitted: Vec<Capability> = self.capability_set.permitted.iter().cloned().collect();
        cap_set_flag(new_caps, CapSet::Permitted, &permitted, true)
            .map_err(|e| Error::Internal(format!("Failed to set permitted caps: {}", e)))?;

        // Set inheritable capabilities
        let inheritable: Vec<Capability> = self.capability_set.inheritable.iter().cloned().collect();
        cap_set_flag(new_caps, CapSet::Inheritable, &inheritable, true)
            .map_err(|e| Error::Internal(format!("Failed to set inheritable caps: {}", e)))?;

        // Set bounding capabilities
        let bounding: Vec<Capability> = self.capability_set.bounding.iter().cloned().collect();
        cap_set_flag(new_caps, CapSet::Bounding, &bounding, true)
            .map_err(|e| Error::Internal(format!("Failed to set bounding caps: {}", e)))?;

        // Apply capabilities
        cap_set_proc(new_caps)
            .map_err(|e| Error::Internal(format!("Failed to apply capabilities: {}", e)))?;

        // Set ambient capabilities
        for cap in &self.capability_set.ambient {
            caps::cap_ambient_raise(*cap)
                .map_err(|e| Error::Internal(format!("Failed to raise ambient cap: {}", e)))?;
        }

        self.applied = true;
        Ok(())
    }

    /// Restore original capabilities
    pub fn restore(&mut self) -> Result<()> {
        if let Some(original) = self.original_caps.take() {
            cap_set_proc(original)
                .map_err(|e| Error::Internal(format!("Failed to restore capabilities: {}", e)))?;
        }
        self.applied = false;
        Ok(())
    }

    /// Check if applied
    pub fn is_applied(&self) -> bool {
        self.applied
    }

    /// Get current capabilities
    pub fn current() -> Result<CapabilitySet> {
        let caps = cap_get_proc()
            .map_err(|e| Error::Internal(format!("Failed to get capabilities: {}", e)))?;

        let mut set = CapabilitySet::new();

        // This is simplified - would need to read from caps structure
        // For now, return default
        Ok(CapabilitySet::default())
    }

    /// Check if capability is available
    pub fn has_capability(cap: Capability) -> Result<bool> {
        let caps = cap_get_proc()
            .map_err(|e| Error::Internal(format!("Failed to get capabilities: {}", e)))?;
        
        // Check if capability is in effective set
        // This is simplified
        Ok(false)
    }
}

/// Capability builder
pub struct CapabilityBuilder {
    set: CapabilitySet,
}

impl CapabilityBuilder {
    pub fn new() -> Self {
        Self {
            set: CapabilitySet::new(),
        }
    }

    pub fn from_default() -> Self {
        Self {
            set: CapabilitySet::default(),
        }
    }

    pub fn from_minimal() -> Self {
        Self {
            set: CapabilitySet::minimal(),
        }
    }

    pub fn from_all() -> Self {
        Self {
            set: CapabilitySet::all(),
        }
    }

    pub fn add(mut self, cap: Capability) -> Self {
        self.set.effective.insert(cap);
        self.set.permitted.insert(cap);
        self.set.inheritable.insert(cap);
        self.set.bounding.insert(cap);
        self
    }

    pub fn remove(mut self, cap: Capability) -> Self {
        self.set.effective.remove(&cap);
        self.set.permitted.remove(&cap);
        self.set.inheritable.remove(&cap);
        self.set.bounding.remove(&cap);
        self.set.ambient.remove(&cap);
        self
    }

    pub fn add_ambient(mut self, cap: Capability) -> Self {
        self.set.ambient.insert(cap);
        self
    }

    pub fn drop(mut self, cap: Capability) -> Self {
        self.set.effective.remove(&cap);
        self.set.permitted.remove(&cap);
        self.set.inheritable.remove(&cap);
        self.set.bounding.remove(&cap);
        self.set.ambient.remove(&cap);
        self
    }

    pub fn drop_all(mut self) -> Self {
        self.set.effective.clear();
        self.set.permitted.clear();
        self.set.inheritable.clear();
        self.set.bounding.clear();
        self.set.ambient.clear();
        self
    }

    pub fn build(self) -> CapabilitySet {
        self.set
    }
}

impl Default for CapabilityBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// Common capability presets
pub mod presets {
    use super::*;
    use caps::Capability;

    /// Minimal capabilities for basic execution
    pub fn minimal() -> CapabilitySet {
        CapabilitySet::minimal()
    }

    /// Default capabilities for sandboxed apps
    pub fn default_sandbox() -> CapabilitySet {
        CapabilitySet::default()
    }

    /// Network capabilities
    pub fn network() -> CapabilitySet {
        let mut set = CapabilitySet::new();
        set.effective.extend([
            Capability::CAP_NET_BIND_SERVICE,
            Capability::CAP_NET_RAW,
            Capability::CAP_NET_ADMIN,
        ]);
        set.permitted = set.effective.clone();
        set
    }

    /// Filesystem capabilities
    pub fn filesystem() -> CapabilitySet {
        let mut set = CapabilitySet::new();
        set.effective.extend([
            Capability::CAP_DAC_OVERRIDE,
            Capability::CAP_DAC_READ_SEARCH,
            Capability::CAP_FOWNER,
            Capability::CAP_CHOWN,
        ]);
        set.permitted = set.effective.clone();
        set
    }

    /// Development capabilities (more permissive)
    pub fn development() -> CapabilitySet {
        let mut set = CapabilitySet::default();
        set.effective.extend([
            Capability::CAP_SYS_PTRACE,
            Capability::CAP_SYS_ADMIN,
            Capability::CAP_SYS_RESOURCE,
        ]);
        set.permitted = set.effective.clone();
        set
    }
}