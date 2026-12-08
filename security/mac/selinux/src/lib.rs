//! SELinux integration for RUSTOS
//!
//! Provides safe Rust bindings to libselinux, policy compilation utilities,
//! and a targeted policy for RUSTOS services.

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
#[cfg(feature = "std")]
use once_cell::sync::Lazy;

pub mod bindings;
pub mod context;
pub mod policy;
pub mod fsm;
pub mod runit;

pub use bindings::*;
pub use context::*;
pub use policy::*;
pub use fsm::*;
pub use runit::*;

// Re-export the bindings functions
pub use bindings::{
    is_selinux_enabled,
    security_getenforce,
    security_setenforce,
    getcon,
    getpidcon,
    getfilecon,
    setfilecon,
    freecon,
    security_compute_av,
    security_compute_create,
    security_compute_member,
    security_compute_relabel,
    selinux_load_policy,
    selinux_policy_root,
    selinux_check_access,
    get_initial_context,
    check_passwd_access,
    getpeercon,
    setexeccon,
    getexeccon,
    setfscreatecon,
    getfscreatecon,
    setkeycreatecon,
    getkeycreatecon,
    setsockcreatecon,
    getsockcreatecon,
    selinux_get_callback,
    selinux_set_callback,
    selinux_trans_to_raw_context,
    selinux_raw_to_trans_context,
    selinux_file_context_path,
    selinux_file_context_homedir_path,
    selinux_file_context_local_path,
    selinux_file_context_subs_path,
    selinux_seusers_path,
    selinux_seuifaces_path,
    selinux_booleans_path,
    selinux_booleans_subs_path,
    selinux_users_path,
    selinux_users_subs_path,
    selinux_colors_path,
    selinux_netifcon_path,
    selinux_nodecon_path,
    selinux_portcon_path,
    selinux_virtual_domain_path,
    selinux_virtual_image_path,
    selinux_xen_context_path,
    selinux_context_path,
    selinux_default_context_path,
};

/// SELinux enforcement mode
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum EnforcementMode {
    /// SELinux is enforcing policy
    Enforcing = 1,
    /// SELinux is permissive (logs violations but allows)
    Permissive = 0,
    /// SELinux is disabled
    Disabled = -1,
}

/// SELinux error types
#[derive(Error, Debug)]
pub enum SelinuxError {
    #[error("SELinux is not enabled on this system")]
    NotEnabled,
    #[error("Failed to get enforcement mode: {0}")]
    GetEnforce(String),
    #[error("Failed to set enforcement mode: {0}")]
    SetEnforce(String),
    #[error("Invalid security context: {0}")]
    InvalidContext(String),
    #[error("Failed to compute context transition: {0}")]
    ComputeTransition(String),
    #[error("Policy compilation failed: {0}")]
    PolicyCompile(String),
    #[error("Policy load failed: {0}")]
    PolicyLoad(String),
    #[error("File context operation failed: {0}")]
    FileContext(String),
    #[error("Runit integration error: {0}")]
    Runit(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("FFI error: {0}")]
    Ffi(String),
}

/// Initialize SELinux subsystem
pub fn init() -> Result<(), SelinuxError> {
    unsafe {
        if is_selinux_enabled() == 0 {
            return Err(SelinuxError::NotEnabled);
        }
    }
    tracing::info!("SELinux initialized");
    Ok(())
}

/// Check if SELinux is enabled
pub fn is_enabled() -> bool {
    unsafe { is_selinux_enabled() == 1 }
}

/// Check if SELinux is in enforcing mode
pub fn is_enforcing() -> bool {
    unsafe { security_getenforce() == 1 }
}

/// Get current enforcement mode
pub fn get_enforcement_mode() -> Result<EnforcementMode, SelinuxError> {
    let mode = unsafe { security_getenforce() };
    match mode {
        1 => Ok(EnforcementMode::Enforcing),
        0 => Ok(EnforcementMode::Permissive),
        -1 => Ok(EnforcementMode::Disabled),
        _ => Err(SelinuxError::GetEnforce(format!("unknown mode: {}", mode))),
    }
}

/// Set enforcement mode (requires CAP_MAC_ADMIN)
pub fn set_enforcement_mode(mode: EnforcementMode) -> Result<(), SelinuxError> {
    let result = unsafe { security_setenforce(mode as i32) };
    if result != 0 {
        return Err(SelinuxError::SetEnforce(
            std::io::Error::last_os_error().to_string()
        ));
    }
    Ok(())
}

/// Get the current process security context
pub fn get_self_context() -> Result<SecurityContext, SelinuxError> {
    let mut context_ptr: *mut libc::c_char = ptr::null_mut();
    let result = unsafe { getcon(&mut context_ptr) };
    if result < 0 {
        return Err(SelinuxError::InvalidContext(
            std::io::Error::last_os_error().to_string()
        ));
    }
    let context = unsafe { CStr::from_ptr(context_ptr).to_string_lossy().into_owned() };
    unsafe { freecon(context_ptr) };
    SecurityContext::new(context)
}

/// Get security context of a PID
pub fn get_pid_context(pid: libc::pid_t) -> Result<SecurityContext, SelinuxError> {
    let mut context_ptr: *mut libc::c_char = ptr::null_mut();
    let result = unsafe { getpidcon(pid, &mut context_ptr) };
    if result < 0 {
        return Err(SelinuxError::InvalidContext(
            std::io::Error::last_os_error().to_string()
        ));
    }
    let context = unsafe { CStr::from_ptr(context_ptr).to_string_lossy().into_owned() };
    unsafe { freecon(context_ptr) };
    SecurityContext::new(context)
}

/// Compute a context transition
pub fn compute_transition(
    source: &SecurityContext,
    target: &SecurityContext,
    class: SecurityClass,
) -> Result<SecurityContext, SelinuxError> {
    let mut new_context_ptr: *mut libc::c_char = ptr::null_mut();
    let result = unsafe {
        security_compute_av(
            source.as_ptr(),
            target.as_ptr(),
            class as u32,
            &mut new_context_ptr,
        )
    };
    if result < 0 {
        return Err(SelinuxError::ComputeTransition(
            std::io::Error::last_os_error().to_string()
        ));
    }
    let context = unsafe { CStr::from_ptr(new_context_ptr).to_string_lossy().into_owned() };
    unsafe { freecon(new_context_ptr) };
    SecurityContext::new(context)
}

/// Check if an access vector is permitted
pub fn check_access(
    source: &SecurityContext,
    target: &SecurityContext,
    class: SecurityClass,
    perm: AccessVector,
) -> Result<bool, SelinuxError> {
    let mut avd: access_vector_t = 0;
    let result = unsafe {
        security_compute_av(
            source.as_ptr(),
            target.as_ptr(),
            class as u32,
            &mut avd,
        )
    };
    if result < 0 {
        return Err(SelinuxError::ComputeTransition(
            std::io::Error::last_os_error().to_string()
        ));
    }
    Ok((avd & perm.bits()) != 0)
}

/// Load a compiled SELinux policy module
#[cfg(feature = "std")]
pub fn load_policy_module(module_path: &Path) -> Result<(), SelinuxError> {
    let path_str = module_path.as_os_str().to_string_lossy();
    let c_path = CString::new(path_str.as_ref()).map_err(|_| {
        SelinuxError::PolicyLoad("invalid path".to_string())
    })?;

    let result = unsafe { selinux_load_policy(c_path.as_ptr()) };
    if result < 0 {
        return Err(SelinuxError::PolicyLoad(
            std::io::Error::last_os_error().to_string()
        ));
    }
    Ok(())
}

/// Check if a file context matches expected
#[cfg(feature = "std")]
pub fn check_file_context(path: &Path, expected: &SecurityContext) -> Result<bool, SelinuxError> {
    let mut context_ptr: *mut libc::c_char = ptr::null_mut();
    let path_cstr = CString::new(path.as_os_str().as_bytes()).map_err(|_| {
        SelinuxError::FileContext("invalid path".to_string())
    })?;

    let result = unsafe { getfilecon(path_cstr.as_ptr(), &mut context_ptr) };
    if result < 0 {
        return Err(SelinuxError::FileContext(
            std::io::Error::last_os_error().to_string()
        ));
    }
    let actual = unsafe { CStr::from_ptr(context_ptr).to_string_lossy().into_owned() };
    unsafe { freecon(context_ptr) };
    Ok(actual == expected.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_enforcement_mode_parsing() {
        assert_eq!(EnforcementMode::Enforcing as i32, 1);
        assert_eq!(EnforcementMode::Permissive as i32, 0);
        assert_eq!(EnforcementMode::Disabled as i32, -1);
    }
}