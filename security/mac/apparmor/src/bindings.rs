//! Low-level FFI bindings to libapparmor
//!
//! This module provides direct bindings to the libapparmor C library.

#![allow(non_camel_case_types)]
#![allow(non_upper_case_globals)]
#![allow(non_snake_case)]
#![allow(dead_code)]
#![allow(improper_ctypes)]

use libc::{c_char, c_int, c_uint, c_ulong, pid_t, size_t};

extern "C" {
    /// Check if AppArmor is enabled
    pub fn aa_is_enabled() -> c_int;

    /// Check if AppArmor is in enforce mode
    pub fn aa_is_enforce() -> c_int;

    /// Get current AppArmor mode
    pub fn aa_get_mode() -> c_int;

    /// Get confinement status for current process
    pub fn aa_getcon(con: *mut *mut c_char) -> c_int;

    /// Get confinement status for a PID
    pub fn aa_getcon(pid: pid_t, con: *mut *mut c_char) -> c_int;

    /// Get profile mode
    pub fn aa_get_profile_mode(profile: *const c_char, mode: *mut c_int) -> c_int;

    /// Check if profile exists
    pub fn aa_profile_exists(profile: *const c_char) -> c_int;

    /// Change profile
    pub fn aa_change_profile(profile: *const c_char, mode: c_int) -> c_int;

    /// Change hat (sub-profile)
    pub fn aa_change_hat(hat: *const c_char, flags: c_ulong, token: *mut u64) -> c_int;

    /// Load profile from file
    pub fn aa_load_profile(path: *const c_char) -> c_int;

    /// Replace profiles from file
    pub fn aa_replace_profiles(path: *const c_char) -> c_int;

    /// Remove profile
    pub fn aa_remove_profile(profile: *const c_char) -> c_int;

    /// List loaded profiles
    pub fn aa_list_profiles(profiles: *mut *mut *mut c_char) -> c_int;

    /// Free profiles list
    pub fn aa_free_profiles(profiles: *mut *mut c_char, count: c_int) -> c_int;

    /// Compute transition
    pub fn aa_compute_transition(
        current: *const c_char,
        target: *const c_char,
        class: *const c_char,
        trans: *mut *mut c_char,
    ) -> c_int;

    /// Get label from path
    pub fn aa_get_label(path: *const c_char, label: *mut *mut c_char) -> c_int;

    /// Free label
    pub fn aa_free_label(label: *mut c_char);

    /// Find mount point
    pub fn aa_find_mountpoint(path: *const c_char, mountpoint: *mut *mut c_char) -> c_int;

    /// Free mountpoint
    pub fn aa_free_mountpoint(mountpoint: *mut c_char);

    /// Get link label
    pub fn aa_get_link_label(path: *const c_char, label: *mut *mut c_char) -> c_int;

    /// Execute with profile
    pub fn aa_exec_profile(profile: *const c_char, argv: *const *const c_char) -> c_int;

    /// Get task confinement
    pub fn aa_get_task_confinement(pid: pid_t, confinement: *mut *mut c_char) -> c_int;

    /// Set task confinement
    pub fn aa_set_task_confinement(pid: pid_t, confinement: *const c_char) -> c_int;

    /// Get peer confinement
    pub fn aa_get_peer_confinement(fd: c_int, confinement: *mut *mut c_char) -> c_int;

    /// Check if feature is available
    pub fn aa_feature_available(feature: *const c_char) -> c_int;

    /// Get AppArmor version
    pub fn aa_version() -> *const c_char;
}

/// AppArmor feature names
pub const AA_FEATURES: &[&str] = &[
    "capability",
    "rlimit",
    "network",
    "mount",
    "ptrace",
    "signal",
    "file",
    "dbus",
    "namespaces",
    "cgroup",
];

/// Check if a feature is available
pub fn feature_available(feature: &str) -> bool {
    let c_feature = match core::ffi::CString::new(feature) {
        Ok(s) => s,
        Err(_) => return false,
    };
    unsafe { libapparmor_sys::aa_feature_available(c_feature.as_ptr()) == 1 }
}

/// Get AppArmor version
pub fn version() -> Option<String> {
    let ver_ptr = unsafe { libapparmor_sys::aa_version() };
    if ver_ptr.is_null() {
        None
    } else {
        unsafe { core::ffi::CStr::from_ptr(ver_ptr).to_str().ok().map(|s| s.to_string()) }
    }
}