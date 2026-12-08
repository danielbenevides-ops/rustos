//! rustos-libc: musl libc bindings and build system for rustos
//!
//! This crate provides:
//! - Build system for musl libc (statically linked)
//! - Rust bindings to musl via musl-sys
//! - Integration with rustos userspace

#[cfg(feature = "musl-sys/std")]
pub use musl_sys::*;

/// Re-export core libc types for convenience
pub mod prelude {
    #[cfg(feature = "musl-sys/std")]
    pub use musl_sys::{
        c_int, c_long, c_ulong, c_char, c_schar, c_uchar,
        c_short, c_ushort, c_uint, c_ulong, c_longlong, c_ulonglong,
        size_t, ssize_t, ptrdiff_t, intptr_t, uintptr_t,
        off_t, mode_t, pid_t, uid_t, gid_t, time_t, clock_t,
        dev_t, ino_t, nlink_t, blksize_t, blkcnt_t, fsblkcnt_t, fsfilcnt_t,
        socklen_t, sa_family_t, in_addr_t, in_port_t,
        FILE, DIR, dirent, stat, statvfs, utsname, passwd, group,
        tm, timeval, timespec, timezone, sigset_t, sigaction,
        mcontext_t, ucontext_t, stack_t, fpos_t, mbstate_t,
        wchar_t, wint_t, wctype_t,
    };
}

/// Initialize the libc environment
pub fn init() {
    // Any initialization needed for musl in rustos context
    // For example, setting up allocators, thread locals, etc.
}

/// Get the musl version string
pub fn version() -> &'static str {
    "musl-1.2.5"
}

/// Target triple this libc was built for
pub fn target_triple() -> &'static str {
    option_env!("TARGET").unwrap_or("unknown")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version() {
        assert!(version().contains("musl"));
    }

    #[test]
    fn test_target() {
        assert!(!target_triple().is_empty());
    }
}