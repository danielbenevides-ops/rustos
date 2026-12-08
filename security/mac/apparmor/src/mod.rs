//! AppArmor integration for RUSTOS
//!
//! This crate provides comprehensive AppArmor support for RUSTOS including:
//! - Safe Rust bindings to libapparmor
//! - Profile creation and management
//! - Runit service supervision integration

pub mod bindings;
pub mod profile;
pub mod runit;

// Re-exports
pub use bindings::*;
pub use profile::{Profile, ProfileMode, ProfileBuilder, Rule, FilePerm, Modifier, NetworkFamily, SockType, PtracePerm, SignalPerm, DbusPerm, rustos_base_profile, runit_profile, sshd_profile, all_profiles, ProfileError};
pub use runit::{RunitService, RunitServiceManager, RunitAppArmorError, predefined, hats};

// Main entry points
pub use crate::{
    init,
    is_available,
    is_enabled,
    is_enforce,
    get_enforcement_mode,
    set_profile_mode,
    get_confinement,
    get_pid_confinement,
    list_profiles,
    load_profile,
    replace_profile,
    remove_profile,
    change_hat,
    change_hat_back,
    change_profile,
    profile_exists,
    get_profile_mode,
    compute_transition,
    AppArmorError,
    EnforcementMode,
    ProfileInfo,
    feature_available,
    version,
};