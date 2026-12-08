//! Linux Capabilities Management for RUSTOS
//!
//! This crate provides comprehensive capability management for RUSTOS including:
//! - Capability manipulation (effective, permitted, inheritable, bounding, ambient)
//! - Capability bounding set management
//! - Ambient capabilities support
//! - Runit service supervision integration

pub mod bounding;
pub mod ambient;
pub mod runit;

// Re-exports
pub use bounding::{BoundingSet, BoundingError, BoundingProfile, secure, apply_profile, apply_profile_by_name};
pub use ambient::{AmbientSet, AmbientError, profiles, apply_ambient_profile, clear_ambient, check_ambient_support, ambient_to_strings, strings_to_ambient, setup_for_exec, exec_with_capabilities};
pub use runit::{RunitService, RunitCapabilityManager, RunitCapError, CapabilityConfig, configs, services, generate_capsh_wrapper, verify_config};

// Main types and functions
pub use crate::{
    Capability,
    CapSet,
    CapabilityState,
    CapabilityError,
    init,
    get_current_state,
    raise_effective,
    lower_effective,
    drop_all_except,
    is_root,
    in_bounding_set,
};