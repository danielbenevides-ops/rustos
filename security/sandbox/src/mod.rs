//! Sandbox Mechanisms for RUSTOS
//!
//! This crate provides multiple sandboxing technologies:
//! - Landlock (Linux 5.13+) - filesystem and network access control
//! - seccomp-bpf - syscall filtering
//! - Bubblewrap alternative - namespace-based sandboxing
//! - Runit service integration

pub mod landlock;
pub mod seccomp;
pub mod bubblewrap;
pub mod runit;

// Re-exports
pub use landlock::{LandlockConfig, Ruleset, FsRule, NetRule, Rule, FsAccess, NetAccess, 
                   profiles, sandbox, run_sandboxed, is_supported, supported_abi_version, LandlockError};
pub use seccomp::{SeccompConfig, SeccompRule, SeccompAction, SeccompFlags, Architecture, Syscall,
                  SeccompCondition, SeccompOp, SeccompFilter, profiles, install_filter, is_available,
                  SeccompError};
pub use bubblewrap::{BubblewrapConfig, BubblewrapSandbox, NamespaceType, NamespaceFlags, MountSpec,
                     profiles, check_support, BubblewrapSupport, BubblewrapError};
pub use runit::{ServiceSandboxConfig, ServiceSandboxType, ServiceLandlockConfig, ServiceSeccompConfig,
                ServiceBubblewrapConfig, SandboxedService, RunitSandboxManager, services,
                generate_sandbox_wrapper, RunitSandboxError};

// Main types
pub use crate::{
    SandboxType,
    SandboxConfig,
    SandboxError,
    check_support,
    init,
    SandboxSupport,
};