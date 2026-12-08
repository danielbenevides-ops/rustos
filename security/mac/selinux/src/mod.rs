//! SELinux integration for RUSTOS
//!
//! This crate provides comprehensive SELinux support for RUSTOS including:
//! - Safe Rust bindings to libselinux
//! - Security context parsing and manipulation
//! - Policy compilation and management
//! - Finite state machine for policy transitions
//! - Runit service supervision integration

pub mod bindings;
pub mod context;
pub mod policy;
pub mod fsm;
pub mod runit;

// Re-exports
pub use bindings::*;
pub use context::{SecurityContext, ContextError, ContextBuilder};
pub use policy::{PolicyConfig, PolicyModule, PolicyCompiler, PolicyError, targeted, default_config, generate_policy_sources};
pub use fsm::{SelinuxState, SelinuxEvent, SelinuxFsm, TransitionResult, TransitionManager, ServiceState, ServiceContext, ServiceRegistry};
pub use runit::{RunitService, RunitServiceManager, RunitSelinuxError, predefined};

// Main entry points
pub use crate::{
    init,
    is_enabled,
    is_enforcing,
    get_enforcement_mode,
    set_enforcement_mode,
    get_self_context,
    get_pid_context,
    compute_transition,
    check_access,
    load_policy_module,
    check_file_context,
    SelinuxError,
    EnforcementMode,
};