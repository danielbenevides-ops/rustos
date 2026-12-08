//! Landlock LSM Integration
//!
//! Provides safe Rust bindings for Landlock (Linux 5.13+), enabling
//! unprivileged sandboxing with filesystem and network access control.

#![cfg_attr(not(feature = "std"), no_std)]
#![warn(missing_docs)]
#![deny(unsafe_op_in_unsafe_fn)]

extern crate alloc;

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use alloc::format;
use alloc::collections::BTreeMap;
use thiserror::Error;

#[cfg(feature = "std")]
use std::path::{Path, PathBuf};
#[cfg(feature = "std")]
use std::os::unix::io::AsRawFd;

pub mod rules;
pub mod abi;

pub use rules::*;
pub use abi::*;

/// Landlock ABI version
pub const LANDLOCK_ABI_VERSION: u32 = 3;

/// Landlock errors
#[derive(Error, Debug)]
pub enum LandlockError {
    #[error("Landlock not supported (kernel < 5.13)")]
    NotSupported,
    #[error("Invalid ABI version: {0}")]
    InvalidAbiVersion(u32),
    #[error("Rule creation failed: {0}")]
    RuleCreationFailed(String),
    #[error("Rule set compilation failed: {0}")]
    CompilationFailed(String),
    #[error("Sandbox activation failed: {0}")]
    ActivationFailed(String),
    #[error("Invalid path: {0}")]
    InvalidPath(String),
    #[error("Permission denied: {0}")]
    PermissionDenied(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

/// Landlock configuration
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct LandlockConfig {
    pub abi_version: u32,
    pub rules: Vec<Rule>,
    pub best_effort: bool,
}

impl LandlockConfig {
    /// Create default configuration
    pub fn new() -> Self {
        Self {
            abi_version: LANDLOCK_ABI_VERSION,
            rules: Vec::new(),
            best_effort: false,
        }
    }

    /// Add a rule
    pub fn with_rule(mut self, rule: Rule) -> Self {
        self.rules.push(rule);
        self
    }

    /// Add multiple rules
    pub fn with_rules(mut self, rules: Vec<Rule>) -> Self {
        self.rules.extend(rules);
        self
    }

    /// Set best effort mode
    pub fn with_best_effort(mut self, enabled: bool) -> Self {
        self.best_effort = enabled;
        self
    }
}

/// Landlock ruleset handle
pub struct Ruleset {
    fd: Option<libc::c_int>,
    rules: Vec<Rule>,
    abi_version: u32,
}

impl Ruleset {
    /// Create a new ruleset
    pub fn new(config: LandlockConfig) -> Result<Self, LandlockError> {
        if config.abi_version > LANDLOCK_ABI_VERSION {
            return Err(LandlockError::InvalidAbiVersion(config.abi_version));
        }

        // Check kernel support
        if !is_supported() {
            return Err(LandlockError::NotSupported);
        }

        let mut ruleset = Self {
            fd: None,
            rules: config.rules,
            abi_version: config.abi_version,
        };

        ruleset.create()?;
        Ok(ruleset)
    }

    /// Create the ruleset via landlock_create_ruleset syscall
    fn create(&mut self) -> Result<(), LandlockError> {
        let attr = LandlockRulesetAttr {
            handled_access_fs: self.compute_fs_access(),
            handled_access_net: self.compute_net_access(),
        };

        let fd = unsafe {
            libc::syscall(
                libc::SYS_landlock_create_ruleset,
                &attr as *const _,
                core::mem::size_of::<LandlockRulesetAttr>(),
                0,
            )
        };

        if fd < 0 {
            return Err(LandlockError::RuleCreationFailed(
                std::io::Error::last_os_error().to_string()
            ));
        }

        self.fd = Some(fd as libc::c_int);
        Ok(())
    }

    /// Compute filesystem access flags from rules
    fn compute_fs_access(&self) -> u64 {
        let mut access = 0u64;
        for rule in &self.rules {
            if let Rule::Filesystem(fs_rule) = rule {
                access |= fs_rule.access.bits();
            }
        }
        access
    }

    /// Compute network access flags from rules
    fn compute_net_access(&self) -> u64 {
        let mut access = 0u64;
        for rule in &self.rules {
            if let Rule::Network(net_rule) = rule {
                access |= net_rule.access.bits();
            }
        }
        access
    }

    /// Add a filesystem rule
    pub fn add_fs_rule(&mut self, rule: FsRule) -> Result<(), LandlockError> {
        if self.fd.is_none() {
            return Err(LandlockError::RuleCreationFailed("ruleset not created".to_string()));
        }

        let attr = rule.to_abi();
        let ret = unsafe {
            libc::syscall(
                libc::SYS_landlock_add_rule,
                self.fd.unwrap(),
                LANDLOCK_RULE_PATH_BENEATH,
                &attr as *const _,
                0,
            )
        };

        if ret < 0 {
            return Err(LandlockError::RuleCreationFailed(
                std::io::Error::last_os_error().to_string()
            ));
        }

        self.rules.push(Rule::Filesystem(rule));
        Ok(())
    }

    /// Add a network rule
    pub fn add_net_rule(&mut self, rule: NetRule) -> Result<(), LandlockError> {
        if self.fd.is_none() {
            return Err(LandlockError::RuleCreationFailed("ruleset not created".to_string()));
        }

        let attr = rule.to_abi();
        let ret = unsafe {
            libc::syscall(
                libc::SYS_landlock_add_rule,
                self.fd.unwrap(),
                LANDLOCK_RULE_NET_PORT,
                &attr as *const _,
                0,
            )
        };

        if ret < 0 {
            return Err(LandlockError::RuleCreationFailed(
                std::io::Error::last_os_error().to_string()
            ));
        }

        self.rules.push(Rule::Network(rule));
        Ok(())
    }

    /// Restrict self (activate sandbox)
    pub fn restrict_self(&self) -> Result<(), LandlockError> {
        let fd = self.fd.ok_or(LandlockError::ActivationFailed("no ruleset fd".to_string()))?;

        let ret = unsafe {
            libc::syscall(
                libc::SYS_landlock_restrict_self,
                fd,
                0,
            )
        };

        if ret < 0 {
            return Err(LandlockError::ActivationFailed(
                std::io::Error::last_os_error().to_string()
            ));
        }

        Ok(())
    }

    /// Get ruleset file descriptor
    pub fn fd(&self) -> Option<libc::c_int> {
        self.fd
    }

    /// Get rules
    pub fn rules(&self) -> &[Rule] {
        &self.rules
    }
}

impl Drop for Ruleset {
    fn drop(&mut self) {
        if let Some(fd) = self.fd {
            unsafe { libc::close(fd) };
        }
    }
}

/// Check if Landlock is supported
pub fn is_supported() -> bool {
    // Try to create a minimal ruleset
    let attr = LandlockRulesetAttr {
        handled_access_fs: 0,
        handled_access_net: 0,
    };

    let fd = unsafe {
        libc::syscall(
            libc::SYS_landlock_create_ruleset,
            &attr as *const _,
            core::mem::size_of::<LandlockRulesetAttr>(),
            0,
        )
    };

    if fd >= 0 {
        unsafe { libc::close(fd as libc::c_int) };
        true
    } else {
        false
    }
}

/// Get supported ABI version
pub fn supported_abi_version() -> u32 {
    let attr = LandlockRulesetAttr {
        handled_access_fs: u64::MAX,
        handled_access_net: u64::MAX,
    };

    let fd = unsafe {
        libc::syscall(
            libc::SYS_landlock_create_ruleset,
            &attr as *const _,
            core::mem::size_of::<LandlockRulesetAttr>(),
            0,
        )
    };

    if fd < 0 {
        return 0;
    }

    // Try to get version by creating with different versions
    let mut version = 0;
    for v in 1..=LANDLOCK_ABI_VERSION {
        let attr = LandlockRulesetAttr {
            handled_access_fs: 0,
            handled_access_net: 0,
        };
        let fd = unsafe {
            libc::syscall(
                libc::SYS_landlock_create_ruleset,
                &attr as *const _,
                core::mem::size_of::<LandlockRulesetAttr>(),
                v as u64,
            )
        };
        if fd >= 0 {
            version = v;
            unsafe { libc::close(fd as libc::c_int) };
        } else {
            break;
        }
    }

    version
}

/// Predefined Landlock profiles
pub mod profiles {
    use super::*;

    /// Minimal filesystem access (read-only /etc, /usr, /lib)
    pub fn minimal_fs() -> LandlockConfig {
        LandlockConfig::new()
            .with_rule(Rule::Filesystem(FsRule {
                path: "/etc".to_string(),
                access: FsAccess::READ | FsAccess::READ_DIR,
                allow_dir_traversal: true,
            }))
            .with_rule(Rule::Filesystem(FsRule {
                path: "/usr".to_string(),
                access: FsAccess::READ | FsAccess::READ_DIR | FsAccess::EXECUTE,
                allow_dir_traversal: true,
            }))
            .with_rule(Rule::Filesystem(FsRule {
                path: "/lib".to_string(),
                access: FsAccess::READ | FsAccess::READ_DIR,
                allow_dir_traversal: true,
            }))
            .with_rule(Rule::Filesystem(FsRule {
                path: "/lib64".to_string(),
                access: FsAccess::READ | FsAccess::READ_DIR,
                allow_dir_traversal: true,
            }))
    }

    /// Network client profile (outbound connections only)
    pub fn network_client() -> LandlockConfig {
        LandlockConfig::new()
            .with_rule(Rule::Network(NetRule {
                port: 0,  // Any port
                access: NetAccess::TCP_CONNECT | NetAccess::UDP_BIND,
            }))
    }

    /// Web server profile
    pub fn web_server() -> LandlockConfig {
        LandlockConfig::new()
            .with_rules(minimal_fs().rules)
            .with_rule(Rule::Filesystem(FsRule {
                path: "/var/www".to_string(),
                access: FsAccess::READ | FsAccess::READ_DIR,
                allow_dir_traversal: true,
            }))
            .with_rule(Rule::Filesystem(FsRule {
                path: "/var/log/nginx".to_string(),
                access: FsAccess::WRITE | FsAccess::APPEND | FsAccess::CREATE_FILE | FsAccess::CREATE_DIR,
                allow_dir_traversal: true,
            }))
            .with_rule(Rule::Network(NetRule {
                port: 80,
                access: NetAccess::TCP_BIND,
            }))
            .with_rule(Rule::Network(NetRule {
                port: 443,
                access: NetAccess::TCP_BIND,
            }))
    }

    /// Database server profile
    pub fn database_server() -> LandlockConfig {
        LandlockConfig::new()
            .with_rules(minimal_fs().rules)
            .with_rule(Rule::Filesystem(FsRule {
                path: "/var/lib/postgresql".to_string(),
                access: FsAccess::all(),
                allow_dir_traversal: true,
            }))
            .with_rule(Rule::Filesystem(FsRule {
                path: "/var/log/postgresql".to_string(),
                access: FsAccess::WRITE | FsAccess::APPEND | FsAccess::CREATE_FILE,
                allow_dir_traversal: true,
            }))
            .with_rule(Rule::Network(NetRule {
                port: 5432,
                access: NetAccess::TCP_BIND,
            }))
    }

    /// Unprivileged service profile (very restrictive)
    pub fn unprivileged_service() -> LandlockConfig {
        LandlockConfig::new()
            .with_rule(Rule::Filesystem(FsRule {
                path: "/etc".to_string(),
                access: FsAccess::READ | FsAccess::READ_DIR,
                allow_dir_traversal: true,
            }))
            .with_rule(Rule::Filesystem(FsRule {
                path: "/usr".to_string(),
                access: FsAccess::READ | FsAccess::READ_DIR | FsAccess::EXECUTE,
                allow_dir_traversal: true,
            }))
            .with_rule(Rule::Filesystem(FsRule {
                path: "/tmp".to_string(),
                access: FsAccess::READ | FsAccess::WRITE | FsAccess::CREATE_FILE | FsAccess::CREATE_DIR,
                allow_dir_traversal: true,
            }))
    }
}

/// Helper to create and activate a sandbox
pub fn sandbox(config: LandlockConfig) -> Result<Ruleset, LandlockError> {
    let mut ruleset = Ruleset::new(config)?;
    ruleset.restrict_self()?;
    Ok(ruleset)
}

/// Run a closure in a Landlock sandbox
#[cfg(feature = "std")]
pub fn run_sandboxed<F, R>(config: LandlockConfig, f: F) -> Result<R, LandlockError>
where
    F: FnOnce() -> R,
{
    let mut ruleset = Ruleset::new(config)?;
    ruleset.restrict_self()?;
    Ok(f())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_landlock_config() {
        let config = LandlockConfig::new()
            .with_rule(Rule::Filesystem(FsRule {
                path: "/tmp".to_string(),
                access: FsAccess::READ | FsAccess::WRITE,
                allow_dir_traversal: true,
            }));

        assert_eq!(config.rules.len(), 1);
    }

    #[test]
    fn test_profiles() {
        let minimal = profiles::minimal_fs();
        assert!(!minimal.rules.is_empty());

        let web = profiles::web_server();
        assert!(!web.rules.is_empty());

        let db = profiles::database_server();
        assert!(!db.rules.is_empty());

        let unpriv = profiles::unprivileged_service();
        assert!(!unpriv.rules.is_empty());
    }

    #[test]
    fn test_supported_abi_version() {
        let version = supported_abi_version();
        // Should return 0 if not supported, or valid version
        assert!(version <= LANDLOCK_ABI_VERSION);
    }
}