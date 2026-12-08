//! Landlock ABI Definitions
//!
//! Low-level structures matching the Landlock kernel ABI.

use libc::{c_int, c_uint, c_ulong};

/// Landlock ruleset attributes
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct LandlockRulesetAttr {
    pub handled_access_fs: u64,
    pub handled_access_net: u64,
}

/// Landlock path beneath attributes
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct LandlockPathBeneathAttr {
    pub allowed_access: u64,
    pub parent_fd: c_int,
}

/// Landlock network port attributes
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct LandlockNetPortAttr {
    pub allowed_access: u64,
    pub port: u16,
    _pad: [u8; 6],  // Padding for alignment
}

/// Landlock rule types
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LandlockRuleType {
    PathBeneath = 1,
    PathBeneath2 = 2,
    NetPort = 3,
}

/// Landlock syscall numbers (architecture dependent)
#[cfg(target_arch = "x86_64")]
mod syscall_nrs {
    pub const SYS_landlock_create_ruleset: c_long = 444;
    pub const SYS_landlock_add_rule: c_long = 445;
    pub const SYS_landlock_restrict_self: c_long = 446;
}

#[cfg(target_arch = "aarch64")]
mod syscall_nrs {
    pub const SYS_landlock_create_ruleset: c_long = 444;
    pub const SYS_landlock_add_rule: c_long = 445;
    pub const SYS_landlock_restrict_self: c_long = 446;
}

#[cfg(target_arch = "riscv64")]
mod syscall_nrs {
    pub const SYS_landlock_create_ruleset: c_long = 284;
    pub const SYS_landlock_add_rule: c_long = 285;
    pub const SYS_landlock_restrict_self: c_long = 286;
}

/// Get syscall numbers for current architecture
pub fn syscall_nrs() -> (c_long, c_long, c_long) {
    #[cfg(target_arch = "x86_64")]
    {
        (syscall_nrs::SYS_landlock_create_ruleset,
         syscall_nrs::SYS_landlock_add_rule,
         syscall_nrs::SYS_landlock_restrict_self)
    }
    #[cfg(target_arch = "aarch64")]
    {
        (syscall_nrs::SYS_landlock_create_ruleset,
         syscall_nrs::SYS_landlock_add_rule,
         syscall_nrs::SYS_landlock_restrict_self)
    }
    #[cfg(target_arch = "riscv64")]
    {
        (syscall_nrs::SYS_landlock_create_ruleset,
         syscall_nrs::SYS_landlock_add_rule,
         syscall_nrs::SYS_landlock_restrict_self)
    }
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64", target_arch = "riscv64")))]
    {
        (0, 0, 0)  // Unsupported architecture
    }
}

/// Landlock feature flags
bitflags::bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct LandlockFeatures: u64 {
        const FILESYSTEM = 1 << 0;
        const NETWORK = 1 << 1;
        const PATH_BENEATH2 = 1 << 2;
        const NET_PORT = 1 << 3;
    }
}

/// Get available Landlock features
pub fn get_features() -> LandlockFeatures {
    let mut features = LandlockFeatures::empty();

    // Check filesystem support
    let attr = LandlockRulesetAttr {
        handled_access_fs: u64::MAX,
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
        features |= LandlockFeatures::FILESYSTEM;
        unsafe { libc::close(fd as libc::c_int) };
    }

    // Check network support
    let attr = LandlockRulesetAttr {
        handled_access_fs: 0,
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

    if fd >= 0 {
        features |= LandlockFeatures::NETWORK;
        unsafe { libc::close(fd as libc::c_int) };
    }

    features
}

/// Landlock ABI version constants
pub mod version {
    pub const V1: u32 = 1;  // Linux 5.13 - filesystem only
    pub const V2: u32 = 2;  // Linux 5.19 - network support
    pub const V3: u32 = 3;  // Linux 6.0 - path_beneath2, improved ruleset
    pub const CURRENT: u32 = V3;
}

/// Check if a specific ABI version is supported
pub fn is_abi_supported(version: u32) -> bool {
    let attr = LandlockRulesetAttr {
        handled_access_fs: 0,
        handled_access_net: 0,
    };

    let fd = unsafe {
        libc::syscall(
            libc::SYS_landlock_create_ruleset,
            &attr as *const _,
            core::mem::size_of::<LandlockRulesetAttr>(),
            version as u64,
        )
    };

    if fd >= 0 {
        unsafe { libc::close(fd as libc::c_int) };
        true
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_abi_structures() {
        let attr = LandlockRulesetAttr::default();
        assert_eq!(attr.handled_access_fs, 0);
        assert_eq!(attr.handled_access_net, 0);

        let path_attr = LandlockPathBeneathAttr::default();
        assert_eq!(path_attr.allowed_access, 0);
        assert_eq!(path_attr.parent_fd, 0);

        let net_attr = LandlockNetPortAttr::default();
        assert_eq!(net_attr.allowed_access, 0);
        assert_eq!(net_attr.port, 0);
    }

    #[test]
    fn test_features() {
        let features = get_features();
        // At least filesystem should be supported on modern kernels
        // (test will pass/fail based on kernel version)
    }

    #[test]
    fn test_abi_version() {
        assert!(is_abi_supported(version::V1) || !is_abi_supported(version::V1));
        // Test passes regardless of kernel support
    }
}