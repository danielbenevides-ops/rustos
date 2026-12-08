//! AppArmor integration for RUSTOS
//!
//! Provides safe Rust bindings to libapparmor, profile management,
//! and integration with runit service supervision.

#![cfg_attr(not(feature = "std"), no_std)]
#![warn(missing_docs)]
#![deny(unsafe_op_in_unsafe_fn)]

extern crate alloc;

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use alloc::format;
use core::ffi::{CStr, CString};
use core::ptr;
use thiserror::Error;

#[cfg(feature = "std")]
use std::os::unix::ffi::OsStrExt;
#[cfg(feature = "std")]
use std::path::Path;
#[cfg(feature = "std")]
use std::process::Command;

pub mod bindings;
pub mod profile;
pub mod runit;

pub use bindings::*;
pub use profile::*;
pub use runit::*;

// Re-export the bindings functions
pub use bindings::{
    aa_is_enabled,
    aa_is_enforce,
    aa_get_mode,
    aa_getcon,
    aa_get_profile_mode,
    aa_profile_exists,
    aa_change_profile,
    aa_change_hat,
    aa_load_profile,
    aa_replace_profiles,
    aa_remove_profile,
    aa_list_profiles,
    aa_free_profiles,
    aa_compute_transition,
    aa_get_label,
    aa_free_label,
    aa_find_mountpoint,
    aa_free_mountpoint,
    aa_get_link_label,
    aa_exec_profile,
    aa_get_task_confinement,
    aa_set_task_confinement,
    aa_get_peer_confinement,
    aa_feature_available,
    aa_version,
};

/// AppArmor enforcement mode
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum EnforcementMode {
    /// Profile is enforcing
    Enforce = 1,
    /// Profile is in complain mode (logs violations)
    Complain = 2,
    /// Profile is unconfined (disabled)
    Unconfined = 3,
    /// Profile is disabled
    Disabled = 0,
    /// Unknown mode
    Unknown = -1,
}

/// AppArmor error types
#[derive(Error, Debug)]
pub enum AppArmorError {
    #[error("AppArmor is not available on this system")]
    NotAvailable,
    #[error("Failed to get enforcement mode: {0}")]
    GetEnforce(String),
    #[error("Failed to set enforcement mode: {0}")]
    SetEnforce(String),
    #[error("Profile not found: {0}")]
    ProfileNotFound(String),
    #[error("Profile already exists: {0}")]
    ProfileExists(String),
    #[error("Profile compilation failed: {0}")]
    CompileFailed(String),
    #[error("Profile load failed: {0}")]
    LoadFailed(String),
    #[error("Profile replace failed: {0}")]
    ReplaceFailed(String),
    #[error("Profile remove failed: {0}")]
    RemoveFailed(String),
    #[error("Invalid profile: {0}")]
    InvalidProfile(String),
    #[error("Runit integration error: {0}")]
    Runit(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("FFI error: {0}")]
    Ffi(String),
}

/// Initialize AppArmor subsystem
pub fn init() -> Result<(), AppArmorError> {
    if !is_available() {
        return Err(AppArmorError::NotAvailable);
    }
    tracing::info!("AppArmor initialized");
    Ok(())
}

/// Check if AppArmor is available
pub fn is_available() -> bool {
    // Check if apparmor module is loaded
    #[cfg(feature = "std")]
    {
        std::path::Path::new("/sys/module/apparmor").exists()
    }
    #[cfg(not(feature = "std"))]
    {
        false
    }
}

/// Check if AppArmor is enabled
pub fn is_enabled() -> bool {
    unsafe { aa_is_enabled() == 1 }
}

/// Check if AppArmor is in enforce mode
pub fn is_enforce() -> bool {
    unsafe { aa_is_enforce() == 1 }
}

/// Get current enforcement mode
pub fn get_enforcement_mode() -> Result<EnforcementMode, AppArmorError> {
    let mode = unsafe { aa_get_mode() };
    match mode {
        1 => Ok(EnforcementMode::Enforce),
        2 => Ok(EnforcementMode::Complain),
        3 => Ok(EnforcementMode::Unconfined),
        0 => Ok(EnforcementMode::Disabled),
        _ => Err(AppArmorError::GetEnforce(format!("unknown mode: {}", mode))),
    }
}

/// Set enforcement mode for a profile
pub fn set_profile_mode(profile: &str, mode: EnforcementMode) -> Result<(), AppArmorError> {
    let profile_cstr = CString::new(profile).map_err(|_| {
        AppArmorError::InvalidProfile("null byte in profile name".to_string())
    })?;

    let result = unsafe {
        aa_change_profile(profile_cstr.as_ptr(), mode as i32)
    };
    if result != 0 {
        return Err(AppArmorError::SetEnforce(
            std::io::Error::last_os_error().to_string()
        ));
    }
    Ok(())
}

/// Get the current process confinement status
pub fn get_confinement() -> Result<String, AppArmorError> {
    let mut conf: *mut libc::c_char = ptr::null_mut();
    let result = unsafe { aa_getcon(&mut conf) };
    if result < 0 {
        return Err(AppArmorError::GetEnforce(
            std::io::Error::last_os_error().to_string()
        ));
    }
    let confinement = unsafe { CStr::from_ptr(conf).to_string_lossy().into_owned() };
    unsafe { libc::free(conf as *mut libc::c_void) };
    Ok(confinement)
}

/// Get confinement status for a PID
pub fn get_pid_confinement(pid: libc::pid_t) -> Result<String, AppArmorError> {
    let mut conf: *mut libc::c_char = ptr::null_mut();
    let result = unsafe { aa_getcon(pid, &mut conf) };
    if result < 0 {
        return Err(AppArmorError::GetEnforce(
            std::io::Error::last_os_error().to_string()
        ));
    }
    let confinement = unsafe { CStr::from_ptr(conf).to_string_lossy().into_owned() };
    unsafe { libc::free(conf as *mut libc::c_void) };
    Ok(confinement)
}

/// List loaded profiles
#[cfg(feature = "std")]
pub fn list_profiles() -> Result<Vec<ProfileInfo>, AppArmorError> {
    let mut profiles: *mut *mut libc::c_char = ptr::null_mut();
    let count = unsafe { aa_list_profiles(&mut profiles) };
    if count < 0 {
        return Err(AppArmorError::GetEnforce(
            std::io::Error::last_os_error().to_string()
        ));
    }

    let mut result = Vec::new();
    for i in 0..count as usize {
        let profile_ptr = unsafe { *profiles.add(i) };
        if !profile_ptr.is_null() {
            let name = unsafe { CStr::from_ptr(profile_ptr).to_string_lossy().into_owned() };
            result.push(ProfileInfo::parse(&name));
        }
    }

    unsafe { aa_free_profiles(profiles, count) };
    Ok(result)
}

/// Profile information
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ProfileInfo {
    pub name: String,
    pub mode: EnforcementMode,
    pub path: Option<String>,
    pub hash: Option<String>,
}

impl ProfileInfo {
    fn parse(s: &str) -> Self {
        // Format: "profile_name (mode) [path] [hash]"
        let parts: Vec<&str> = s.split_whitespace().collect();
        let mut info = Self {
            name: parts.get(0).unwrap_or(&"").to_string(),
            mode: EnforcementMode::Unknown,
            path: None,
            hash: None,
        };

        if parts.len() > 1 {
            if let Some(mode_str) = parts[1].strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
                info.mode = match mode_str {
                    "enforce" => EnforcementMode::Enforce,
                    "complain" => EnforcementMode::Complain,
                    "unconfined" => EnforcementMode::Unconfined,
                    "disabled" => EnforcementMode::Disabled,
                    _ => EnforcementMode::Unknown,
                };
            }
        }

        info
    }
}

/// Load a profile from file
#[cfg(feature = "std")]
pub fn load_profile(path: &Path) -> Result<(), AppArmorError> {
    let path_str = path.as_os_str().to_string_lossy();
    let c_path = CString::new(path_str.as_ref()).map_err(|_| {
        AppArmorError::InvalidProfile("invalid path".to_string())
    })?;

    let result = unsafe { aa_load_profile(c_path.as_ptr()) };
    if result != 0 {
        return Err(AppArmorError::LoadFailed(
            std::io::Error::last_os_error().to_string()
        ));
    }
    Ok(())
}

/// Replace a profile
#[cfg(feature = "std")]
pub fn replace_profile(path: &Path) -> Result<(), AppArmorError> {
    let path_str = path.as_os_str().to_string_lossy();
    let c_path = CString::new(path_str.as_ref()).map_err(|_| {
        AppArmorError::InvalidProfile("invalid path".to_string())
    })?;

    let result = unsafe { aa_replace_profiles(c_path.as_ptr()) };
    if result != 0 {
        return Err(AppArmorError::ReplaceFailed(
            std::io::Error::last_os_error().to_string()
        ));
    }
    Ok(())
}

/// Remove a profile
pub fn remove_profile(name: &str) -> Result<(), AppArmorError> {
    let name_cstr = CString::new(name).map_err(|_| {
        AppArmorError::InvalidProfile("null byte in profile name".to_string())
    })?;

    let result = unsafe { aa_remove_profile(name_cstr.as_ptr()) };
    if result != 0 {
        return Err(AppArmorError::RemoveFailed(
            std::io::Error::last_os_error().to_string()
        ));
    }
    Ok(())
}

/// Change hat (sub-profile) for current process
pub fn change_hat(hat: &str) -> Result<u64, AppArmorError> {
    let hat_cstr = CString::new(hat).map_err(|_| {
        AppArmorError::InvalidProfile("null byte in hat name".to_string())
    })?;

    let mut token: u64 = 0;
    let result = unsafe { aa_change_hat(hat_cstr.as_ptr(), 0, &mut token) };
    if result != 0 {
        return Err(AppArmorError::SetEnforce(
            std::io::Error::last_os_error().to_string()
        ));
    }
    Ok(token)
}

/// Change hat back using token
pub fn change_hat_back(token: u64) -> Result<(), AppArmorError> {
    let result = unsafe { aa_change_hat(ptr::null(), token, ptr::null_mut()) };
    if result != 0 {
        return Err(AppArmorError::SetEnforce(
            std::io::Error::last_os_error().to_string()
        ));
    }
    Ok(())
}

/// Change to a specific profile
pub fn change_profile(profile: &str) -> Result<(), AppArmorError> {
    let profile_cstr = CString::new(profile).map_err(|_| {
        AppArmorError::InvalidProfile("null byte in profile name".to_string())
    })?;

    let result = unsafe { aa_change_profile(profile_cstr.as_ptr(), 1) };
    if result != 0 {
        return Err(AppArmorError::SetEnforce(
            std::io::Error::last_os_error().to_string()
        ));
    }
    Ok(())
}

/// Check if a profile exists
pub fn profile_exists(name: &str) -> bool {
    let name_cstr = match CString::new(name) {
        Ok(s) => s,
        Err(_) => return false,
    };
    unsafe { aa_profile_exists(name_cstr.as_ptr()) == 1 }
}

/// Get profile mode
pub fn get_profile_mode(name: &str) -> Result<EnforcementMode, AppArmorError> {
    let name_cstr = CString::new(name).map_err(|_| {
        AppArmorError::InvalidProfile("null byte in profile name".to_string())
    })?;

    let mut mode: i32 = 0;
    let result = unsafe { aa_get_profile_mode(name_cstr.as_ptr(), &mut mode) };
    if result != 0 {
        return Err(AppArmorError::GetEnforce(
            std::io::Error::last_os_error().to_string()
        ));
    }
    match mode {
        1 => Ok(EnforcementMode::Enforce),
        2 => Ok(EnforcementMode::Complain),
        3 => Ok(EnforcementMode::Unconfined),
        0 => Ok(EnforcementMode::Disabled),
        _ => Err(AppArmorError::GetEnforce(format!("unknown mode: {}", mode))),
    }
}

/// Compute a transition
pub fn compute_transition(current: &str, target: &str, class: &str) -> Result<String, AppArmorError> {
    let current_cstr = CString::new(current).map_err(|_| {
        AppArmorError::InvalidProfile("null byte in current profile".to_string())
    })?;
    let target_cstr = CString::new(target).map_err(|_| {
        AppArmorError::InvalidProfile("null byte in target profile".to_string())
    })?;
    let class_cstr = CString::new(class).map_err(|_| {
        AppArmorError::InvalidProfile("null byte in class".to_string())
    })?;

    let mut trans: *mut libc::c_char = ptr::null_mut();
    let result = unsafe {
        aa_compute_transition(
            current_cstr.as_ptr(),
            target_cstr.as_ptr(),
            class_cstr.as_ptr(),
            &mut trans,
        )
    };
    if result != 0 {
        return Err(AppArmorError::GetEnforce(
            std::io::Error::last_os_error().to_string()
        ));
    }
    let transition = unsafe { CStr::from_ptr(trans).to_string_lossy().into_owned() };
    unsafe { libc::free(trans as *mut libc::c_void) };
    Ok(transition)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_enforcement_mode_values() {
        assert_eq!(EnforcementMode::Enforce as i32, 1);
        assert_eq!(EnforcementMode::Complain as i32, 2);
        assert_eq!(EnforcementMode::Unconfined as i32, 3);
        assert_eq!(EnforcementMode::Disabled as i32, 0);
    }

    #[test]
    fn test_profile_info_parsing() {
        let info = ProfileInfo::parse("test_profile (enforce)");
        assert_eq!(info.name, "test_profile");
        assert_eq!(info.mode, EnforcementMode::Enforce);

        let info = ProfileInfo::parse("other_profile (complain) /path/to/profile");
        assert_eq!(info.name, "other_profile");
        assert_eq!(info.mode, EnforcementMode::Complain);
    }
}