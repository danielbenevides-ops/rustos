//! Snap confinement engine - minimal stub implementation.

use std::path::PathBuf;
use portable_core::{Error, Result, SandboxProfile, SandboxInstance};

/// Confinement profile - minimal stub
#[derive(Debug, Clone)]
pub struct ConfinementProfile {
    pub name: String,
}

impl ConfinementProfile {
    pub fn new(name: String) -> Self {
        Self { name }
    }

    pub fn strict(name: String) -> Self {
        Self { name }
    }

    pub fn permissive(name: String) -> Self {
        Self { name }
    }

    pub fn with_apparmor(mut self, _profile: String) -> Self {
        self
    }

    /// Apply this confinement profile (placeholder)
    pub fn apply(&self) -> Result<ConfinementInstance> {
        Err(Error::Unsupported("Confinement not implemented".into()))
    }
}

/// Active confinement instance
pub struct ConfinementInstance;

impl ConfinementInstance {
    pub fn apply(_profile: &ConfinementProfile) -> Result<Self> {
        Err(portable_core::Error::Unsupported("Confinement not implemented".into()))
    }
}

/// Landlock profile stub
#[derive(Debug, Clone, Default)]
pub struct LandlockProfile;

impl LandlockProfile {
    pub fn standard() -> Self { Self }
    pub fn strict() -> Self { Self }
    pub fn permissive() -> Self { Self }
}

/// Seccomp profile stub
#[derive(Debug, Clone, Default)]
pub struct SeccompProfile;

impl SeccompProfile {
    pub fn standard() -> Self { Self }
    pub fn strict() -> Self { Self }
    pub fn permissive() -> Self { Self }
}

/// Landlock rule stub
#[derive(Debug, Clone, Default)]
pub struct LandlockRule;

impl LandlockRule {
    pub fn allow_read(_path: std::path::PathBuf) -> Self { Self }
    pub fn allow_write(_path: std::path::PathBuf) -> Self { Self }
    pub fn allow_read_write(_path: std::path::PathBuf) -> Self { Self }
    pub fn allow_all(_path: std::path::PathBuf) -> Self { Self }
}

/// Landlock access stub
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LandlockAccess {
    Read,
    Write,
    ReadWrite,
    Execute,
    All,
}

/// Landlock rule type stub
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LandlockRuleType {
    Path,
    Network,
}

/// Seccomp rule stub
#[derive(Debug, Clone, Default)]
pub struct SeccompRule {
    pub syscall: String,
    pub action: SeccompAction,
}

impl SeccompRule {
    pub fn allow(syscall: &str) -> Self { Self { syscall: syscall.to_string(), action: SeccompAction::Allow } }
    pub fn log(syscall: &str) -> Self { Self { syscall: syscall.to_string(), action: SeccompAction::Log } }
    pub fn deny(syscall: &str) -> Self { Self { syscall: syscall.to_string(), action: SeccompAction::Kill } }
}

/// Seccomp action stub
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeccompAction {
    Allow,
    Log,
    Kill,
    Trap,
    Errno(i32),
}

/// Seccomp profile stub
#[derive(Debug, Clone, Default)]
pub struct SeccompProfile {
    pub default_action: SeccompAction,
    pub rules: Vec<SeccompRule>,
}

impl SeccompProfile {
    pub fn standard() -> Self { Self { default_action: SeccompAction::Allow, rules: vec![] } }
    pub fn strict() -> Self { Self { default_action: SeccompAction::Kill, rules: vec![] } }
    pub fn permissive() -> Self { Self { default_action: SeccompAction::Allow, rules: vec![] } }
}