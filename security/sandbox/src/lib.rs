//! Sandbox Mechanisms for RUSTOS
//!
//! Provides multiple sandboxing technologies:
//! - Landlock (Linux 5.13+) - filesystem and network access control
//! - seccomp-bpf - syscall filtering
//! - Bubblewrap alternative - namespace-based sandboxing

#![cfg_attr(not(feature = "std"), no_std)]
#![warn(missing_docs)]
#![deny(unsafe_op_in_unsafe_fn)]

extern crate alloc;

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use alloc::format;
use thiserror::Error;

pub mod landlock;
pub mod seccomp;
pub mod bubblewrap;
pub mod runit;

pub use landlock::*;
pub use seccomp::*;
pub use bubblewrap::*;
pub use runit::*;

/// Sandbox types
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SandboxType {
    Landlock,
    Seccomp,
    Bubblewrap,
    Combined,
}

/// Sandbox configuration
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SandboxConfig {
    pub sandbox_type: SandboxType,
    pub landlock: Option<LandlockConfig>,
    pub seccomp: Option<SeccompConfig>,
    pub bubblewrap: Option<BubblewrapConfig>,
}

impl Default for SandboxConfig {
    fn default() -> Self {
        Self {
            sandbox_type: SandboxType::Combined,
            landlock: Some(LandlockConfig::default()),
            seccomp: Some(SeccompConfig::default()),
            bubblewrap: Some(BubblewrapConfig::default()),
        }
    }
}

/// Sandbox errors
#[derive(Error, Debug)]
pub enum SandboxError {
    #[error("Landlock not supported (kernel < 5.13)")]
    LandlockNotSupported,
    #[error("Seccomp not supported")]
    SeccompNotSupported,
    #[error("Bubblewrap not available")]
    BubblewrapNotAvailable,
    #[error("Namespace creation failed: {0}")]
    NamespaceFailed(String),
    #[error("Rule compilation failed: {0}")]
    RuleCompilationFailed(String),
    #[error("Sandbox activation failed: {0}")]
    ActivationFailed(String),
    #[error("Invalid configuration: {0}")]
    InvalidConfig(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

/// Check if sandboxing is supported
pub fn check_support() -> SandboxSupport {
    SandboxSupport {
        landlock: check_landlock_support(),
        seccomp: check_seccomp_support(),
        bubblewrap: check_bubblewrap_support(),
        namespaces: check_namespace_support(),
    }
}

/// Sandbox support detection
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SandboxSupport {
    pub landlock: bool,
    pub seccomp: bool,
    pub bubblewrap: bool,
    pub namespaces: bool,
}

fn check_landlock_support() -> bool {
    // Check kernel version >= 5.13
    #[cfg(feature = "std")]
    {
        if let Ok(version) = std::fs::read_to_string("/proc/version") {
            if let Some(ver_str) = version.split_whitespace().nth(2) {
                if let Ok(major_minor) = ver_str.split('.').take(2).collect::<Vec<_>>().join(".").parse::<f32>() {
                    return major_minor >= 5.13;
                }
            }
        }
    }
    false
}

fn check_seccomp_support() -> bool {
    #[cfg(feature = "std")]
    {
        std::path::Path::new("/proc/self/status").exists()
    }
    #[cfg(not(feature = "std"))]
    {
        false
    }
}

fn check_bubblewrap_support() -> bool {
    #[cfg(feature = "std")]
    {
        std::process::Command::new("bwrap")
            .arg("--version")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }
    #[cfg(not(feature = "std"))]
    {
        false
    }
}

fn check_namespace_support() -> bool {
    #[cfg(feature = "std")]
    {
        // Check for unshare command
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

/// Initialize sandbox subsystem
pub fn init() -> Result<(), SandboxError> {
    tracing::info!("Sandbox subsystem initialized");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sandbox_config_default() {
        let config = SandboxConfig::default();
        assert_eq!(config.sandbox_type, SandboxType::Combined);
        assert!(config.landlock.is_some());
        assert!(config.seccomp.is_some());
        assert!(config.bubblewrap.is_some());
    }

    #[test]
    fn test_sandbox_support() {
        let support = check_support();
        // At least seccomp should be available on Linux
        assert!(support.seccomp);
    }
}