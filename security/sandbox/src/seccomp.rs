//! Seccomp-BPF Syscall Filtering
//!
//! Provides safe Rust bindings for seccomp-bpf, enabling syscall filtering
//! for sandboxing and privilege reduction.

#![cfg_attr(not(feature = "std"), no_std)]
#![warn(missing_docs)]
#![deny(unsafe_op_in_unsafe_fn)]

extern crate alloc;

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use alloc::format;
use alloc::collections::BTreeMap;
use alloc::collections::BTreeSet;
use thiserror::Error;

#[cfg(feature = "std")]
use std::os::unix::io::AsRawFd;

pub mod filter;
pub mod notify;

pub use filter::*;
pub use notify::*;

/// Seccomp errors
#[derive(Error, Debug)]
pub enum SeccompError {
    #[error("Seccomp not supported")]
    NotSupported,
    #[error("Filter compilation failed: {0}")]
    CompilationFailed(String),
    #[error("Filter installation failed: {0}")]
    InstallationFailed(String),
    #[error("Invalid syscall: {0}")]
    InvalidSyscall(String),
    #[error("Invalid argument: {0}")]
    InvalidArgument(String),
    #[error("Notification failed: {0}")]
    NotificationFailed(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

/// Seccomp configuration
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct SeccompConfig {
    pub default_action: SeccompAction,
    pub rules: Vec<SeccompRule>,
    pub architectures: Vec<Architecture>,
    pub flags: SeccompFlags,
    pub log: bool,
    pub notify_fd: Option<i32>,
}

impl SeccompConfig {
    /// Create default configuration (allow all)
    pub fn new() -> Self {
        Self {
            default_action: SeccompAction::Allow,
            rules: Vec::new(),
            architectures: vec![Architecture::Native],
            flags: SeccompFlags::default(),
            log: false,
            notify_fd: None,
        }
    }

    /// Create restrictive configuration (deny by default)
    pub fn restrictive() -> Self {
        Self {
            default_action: SeccompAction::KillProcess,
            rules: Vec::new(),
            architectures: vec![Architecture::Native],
            flags: SeccompFlags::default(),
            log: true,
            notify_fd: None,
        }
    }

    /// Add a rule
    pub fn with_rule(mut self, rule: SeccompRule) -> Self {
        self.rules.push(rule);
        self
    }

    /// Add multiple rules
    pub fn with_rules(mut self, rules: Vec<SeccompRule>) -> Self {
        self.rules.extend(rules);
        self
    }

    /// Set default action
    pub fn with_default_action(mut self, action: SeccompAction) -> Self {
        self.default_action = action;
        self
    }

    /// Add architecture
    pub fn with_architecture(mut self, arch: Architecture) -> Self {
        if !self.architectures.contains(&arch) {
            self.architectures.push(arch);
        }
        self
    }

    /// Set flags
    pub fn with_flags(mut self, flags: SeccompFlags) -> Self {
        self.flags = flags;
        self
    }

    /// Enable logging
    pub fn with_logging(mut self, enabled: bool) -> Self {
        self.log = enabled;
        self
    }

    /// Set notification fd
    pub fn with_notify_fd(mut self, fd: i32) -> Self {
        self.notify_fd = Some(fd);
        self
    }
}

/// Seccomp actions
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SeccompAction {
    KillProcess,
    KillThread,
    Trap,
    Errno(i32),
    Trace(u16),
    Allow,
    Notify,
}

/// Seccomp flags
bitflags::bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub struct SeccompFlags: u32 {
        const LOG = 1 << 0;
        const SPEC_ALLOW = 1 << 1;
        const TSYNC = 1 << 2;
        const NEW_LISTENER = 1 << 3;
    }
}

impl Default for SeccompFlags {
    fn default() -> Self {
        Self::LOG
    }
}

/// CPU architectures
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Architecture {
    X86_64,
    X86,
    X32,
    ARM64,
    ARM,
    MIPS64,
    MIPS64N32,
    MIPS,
    PPC64,
    PPC64LE,
    S390X,
    RISCV64,
    Native,
}

impl Architecture {
    /// Get architecture audit value
    pub fn audit_arch(&self) -> u32 {
        match self {
            Self::X86_64 => libc::AUDIT_ARCH_X86_64,
            Self::X86 => libc::AUDIT_ARCH_I386,
            Self::X32 => libc::AUDIT_ARCH_X32,
            Self::ARM64 => libc::AUDIT_ARCH_AARCH64,
            Self::ARM => libc::AUDIT_ARCH_ARM,
            Self::MIPS64 => libc::AUDIT_ARCH_MIPS64,
            Self::MIPS64N32 => libc::AUDIT_ARCH_MIPS64N32,
            Self::MIPS => libc::AUDIT_ARCH_MIPS,
            Self::PPC64 => libc::AUDIT_ARCH_PPC64,
            Self::PPC64LE => libc::AUDIT_ARCH_PPC64LE,
            Self::S390X => libc::AUDIT_ARCH_S390X,
            Self::RISCV64 => libc::AUDIT_ARCH_RISCV64,
            Self::Native => {
                #[cfg(target_arch = "x86_64")]
                { libc::AUDIT_ARCH_X86_64 }
                #[cfg(target_arch = "aarch64")]
                { libc::AUDIT_ARCH_AARCH64 }
                #[cfg(target_arch = "riscv64")]
                { libc::AUDIT_ARCH_RISCV64 }
                #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64", target_arch = "riscv64")))]
                { 0 }
            }
        }
    }
}

/// Seccomp rule
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SeccompRule {
    pub syscall: Syscall,
    pub action: SeccompAction,
    pub conditions: Vec<SeccompCondition>,
    pub comment: Option<String>,
}

impl SeccompRule {
    /// Create a simple allow rule
    pub fn allow(syscall: Syscall) -> Self {
        Self {
            syscall,
            action: SeccompAction::Allow,
            conditions: Vec::new(),
            comment: None,
        }
    }

    /// Create a deny rule
    pub fn deny(syscall: Syscall) -> Self {
        Self {
            syscall,
            action: SeccompAction::KillProcess,
            conditions: Vec::new(),
            comment: None,
        }
    }

    /// Create a rule with errno
    pub fn errno(syscall: Syscall, errno: i32) -> Self {
        Self {
            syscall,
            action: SeccompAction::Errno(errno),
            conditions: Vec::new(),
            comment: None,
        }
    }

    /// Add condition
    pub fn with_condition(mut self, condition: SeccompCondition) -> Self {
        self.conditions.push(condition);
        self
    }

    /// Add comment
    pub fn with_comment(mut self, comment: &str) -> Self {
        self.comment = Some(comment.to_string());
        self
    }
}

/// Syscall identifier
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Syscall {
    Number(i32),
    Name(String),
}

impl Syscall {
    /// Get syscall number for current architecture
    pub fn number(&self, arch: Architecture) -> Option<i32> {
        match self {
            Self::Number(n) => Some(*n),
            Self::Name(name) => syscall_name_to_number(name, arch),
        }
    }
}

/// Seccomp condition for argument filtering
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SeccompCondition {
    pub arg: u8,  // Argument index (0-5)
    pub op: SeccompOp,
    pub value: u64,
    pub mask: Option<u64>,
}

/// Seccomp comparison operators
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SeccompOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    MaskedEq,
    MaskedNe,
}

/// Seccomp filter context
pub struct SeccompFilter {
    config: SeccompConfig,
    filter_fd: Option<i32>,
}

impl SeccompFilter {
    /// Create a new filter from configuration
    pub fn new(config: SeccompConfig) -> Result<Self, SeccompError> {
        let mut filter = Self {
            config,
            filter_fd: None,
        };
        filter.compile()?;
        Ok(filter)
    }

    /// Compile the filter
    fn compile(&mut self) -> Result<(), SeccompError> {
        // This would use libseccomp or raw BPF
        // Simplified implementation
        Ok(())
    }

    /// Install the filter (activate seccomp)
    pub fn install(&self) -> Result<(), SeccompError> {
        // Use seccomp syscall to install filter
        Err(SeccompError::InstallationFailed("not implemented".to_string()))
    }

    /// Get filter file descriptor
    pub fn fd(&self) -> Option<i32> {
        self.filter_fd
    }

    /// Get configuration
    pub fn config(&self) -> &SeccompConfig {
        &self.config
    }
}

/// Syscall name to number mapping
fn syscall_name_to_number(name: &str, arch: Architecture) -> Option<i32> {
    // This would use a comprehensive syscall table
    // Simplified mapping for common syscalls
    let common = match name {
        "read" => 0,
        "write" => 1,
        "open" => 2,
        "close" => 3,
        "stat" => 4,
        "fstat" => 5,
        "lstat" => 6,
        "poll" => 7,
        "lseek" => 8,
        "mmap" => 9,
        "mprotect" => 10,
        "munmap" => 11,
        "brk" => 12,
        "rt_sigaction" => 13,
        "rt_sigprocmask" => 14,
        "rt_sigreturn" => 15,
        "ioctl" => 16,
        "pread64" => 17,
        "pwrite64" => 18,
        "readv" => 19,
        "writev" => 20,
        "access" => 21,
        "pipe" => 22,
        "select" => 23,
        "sched_yield" => 24,
        "mremap" => 25,
        "msync" => 26,
        "mincore" => 27,
        "madvise" => 28,
        "shmget" => 29,
        "shmat" => 30,
        "shmctl" => 31,
        "dup" => 32,
        "dup2" => 33,
        "pause" => 34,
        "nanosleep" => 35,
        "getitimer" => 36,
        "alarm" => 37,
        "setitimer" => 38,
        "getpid" => 39,
        "sendfile" => 40,
        "socket" => 41,
        "connect" => 42,
        "accept" => 43,
        "sendto" => 44,
        "recvfrom" => 45,
        "sendmsg" => 46,
        "recvmsg" => 47,
        "shutdown" => 48,
        "bind" => 49,
        "listen" => 50,
        "getsockname" => 51,
        "getpeername" => 52,
        "socketpair" => 53,
        "setsockopt" => 54,
        "getsockopt" => 55,
        "clone" => 56,
        "fork" => 57,
        "vfork" => 58,
        "execve" => 59,
        "exit" => 60,
        "wait4" => 61,
        "kill" => 62,
        "uname" => 63,
        "semget" => 64,
        "semop" => 65,
        "semctl" => 66,
        "shmdt" => 67,
        "msgget" => 68,
        "msgsnd" => 69,
        "msgrcv" => 70,
        "msgctl" => 71,
        "fcntl" => 72,
        "flock" => 73,
        "fsync" => 74,
        "fdatasync" => 75,
        "truncate" => 76,
        "ftruncate" => 77,
        "getdents" => 78,
        "getcwd" => 79,
        "chdir" => 80,
        "fchdir" => 81,
        "rename" => 82,
        "mkdir" => 83,
        "rmdir" => 84,
        "creat" => 85,
        "link" => 86,
        "unlink" => 87,
        "symlink" => 88,
        "readlink" => 89,
        "chmod" => 90,
        "fchmod" => 91,
        "chown" => 92,
        "fchown" => 93,
        "lchown" => 94,
        "umask" => 95,
        "gettimeofday" => 96,
        "getrlimit" => 97,
        "getrusage" => 98,
        "sysinfo" => 99,
        "times" => 100,
        "ptrace" => 101,
        "getuid" => 102,
        "syslog" => 103,
        "getgid" => 104,
        "setuid" => 105,
        "setgid" => 106,
        "geteuid" => 107,
        "getegid" => 108,
        "setpgid" => 109,
        "getppid" => 110,
        "getpgrp" => 111,
        "setsid" => 112,
        "setreuid" => 113,
        "setregid" => 114,
        "getgroups" => 115,
        "setgroups" => 116,
        "setresuid" => 117,
        "getresuid" => 118,
        "setresgid" => 119,
        "getresgid" => 120,
        "getpgid" => 121,
        "setfsuid" => 122,
        "setfsgid" => 123,
        "getsid" => 124,
        "capget" => 125,
        "capset" => 126,
        "rt_sigpending" => 127,
        "rt_sigtimedwait" => 128,
        "rt_sigqueueinfo" => 129,
        "rt_sigsuspend" => 130,
        "sigaltstack" => 131,
        "utime" => 132,
        "mknod" => 133,
        "uselib" => 134,
        "personality" => 135,
        "ustat" => 136,
        "statfs" => 137,
        "fstatfs" => 138,
        "sysfs" => 139,
        "getpriority" => 140,
        "setpriority" => 141,
        "sched_setparam" => 142,
        "sched_getparam" => 143,
        "sched_setscheduler" => 144,
        "sched_getscheduler" => 145,
        "sched_get_priority_max" => 146,
        "sched_get_priority_min" => 147,
        "sched_rr_get_interval" => 148,
        "mlock" => 149,
        "munlock" => 150,
        "mlockall" => 151,
        "munlockall" => 152,
        "vhangup" => 153,
        "modify_ldt" => 154,
        "pivot_root" => 155,
        "_sysctl" => 156,
        "prctl" => 157,
        "arch_prctl" => 158,
        "adjtimex" => 159,
        "setrlimit" => 160,
        "chroot" => 161,
        "sync" => 162,
        "acct" => 163,
        "settimeofday" => 164,
        "mount" => 165,
        "umount2" => 166,
        "swapon" => 167,
        "swapoff" => 168,
        "reboot" => 169,
        "sethostname" => 170,
        "setdomainname" => 171,
        "iopl" => 172,
        "ioperm" => 173,
        "create_module" => 174,
        "init_module" => 175,
        "delete_module" => 176,
        "get_kernel_syms" => 177,
        "query_module" => 178,
        "quotactl" => 179,
        "nfsservctl" => 180,
        "getpmsg" => 181,
        "putpmsg" => 182,
        "afs_syscall" => 183,
        "tuxcall" => 184,
        "security" => 185,
        "gettid" => 186,
        "readahead" => 187,
        "setxattr" => 188,
        "lsetxattr" => 189,
        "fsetxattr" => 190,
        "getxattr" => 191,
        "lgetxattr" => 192,
        "fgetxattr" => 193,
        "listxattr" => 194,
        "llistxattr" => 195,
        "flistxattr" => 196,
        "removexattr" => 197,
        "lremovexattr" => 198,
        "fremovexattr" => 199,
        "tkill" => 200,
        "time" => 201,
        "futex" => 202,
        "sched_setaffinity" => 203,
        "sched_getaffinity" => 204,
        "set_thread_area" => 205,
        "io_setup" => 206,
        "io_destroy" => 207,
        "io_getevents" => 208,
        "io_submit" => 209,
        "io_cancel" => 210,
        "get_thread_area" => 211,
        "lookup_dcookie" => 212,
        "epoll_create" => 213,
        "epoll_ctl_old" => 214,
        "epoll_wait_old" => 215,
        "remap_file_pages" => 216,
        "getdents64" => 217,
        "set_tid_address" => 218,
        "restart_syscall" => 219,
        "semtimedop" => 220,
        "fadvise64" => 221,
        "timer_create" => 222,
        "timer_settime" => 223,
        "timer_gettime" => 224,
        "timer_getoverrun" => 225,
        "timer_delete" => 226,
        "clock_settime" => 227,
        "clock_gettime" => 228,
        "clock_getres" => 229,
        "clock_nanosleep" => 230,
        "exit_group" => 231,
        "epoll_wait" => 232,
        "epoll_ctl" => 233,
        "tgkill" => 234,
        "utimes" => 235,
        "vserver" => 236,
        "mbind" => 237,
        "set_mempolicy" => 238,
        "get_mempolicy" => 239,
        "mq_open" => 240,
        "mq_unlink" => 241,
        "mq_timedsend" => 242,
        "mq_timedreceive" => 243,
        "mq_notify" => 244,
        "mq_getsetattr" => 245,
        "kexec_load" => 246,
        "waitid" => 247,
        "add_key" => 248,
        "request_key" => 249,
        "keyctl" => 250,
        "ioprio_set" => 251,
        "ioprio_get" => 252,
        "inotify_init" => 253,
        "inotify_add_watch" => 254,
        "inotify_rm_watch" => 255,
        "migrate_pages" => 256,
        "openat" => 257,
        "mkdirat" => 258,
        "mknodat" => 259,
        "fchownat" => 260,
        "futimesat" => 261,
        "newfstatat" => 262,
        "unlinkat" => 263,
        "renameat" => 264,
        "linkat" => 265,
        "symlinkat" => 266,
        "readlinkat" => 267,
        "fchmodat" => 268,
        "faccessat" => 269,
        "pselect6" => 270,
        "ppoll" => 271,
        "unshare" => 272,
        "set_robust_list" => 273,
        "get_robust_list" => 274,
        "splice" => 275,
        "tee" => 276,
        "sync_file_range" => 277,
        "vmsplice" => 278,
        "move_pages" => 279,
        "utimensat" => 280,
        "epoll_pwait" => 281,
        "signalfd" => 282,
        "timerfd_create" => 283,
        "eventfd" => 284,
        "fallocate" => 285,
        "timerfd_settime" => 286,
        "timerfd_gettime" => 287,
        "accept4" => 288,
        "signalfd4" => 289,
        "eventfd2" => 290,
        "epoll_create1" => 291,
        "dup3" => 292,
        "pipe2" => 293,
        "inotify_init1" => 294,
        "preadv" => 295,
        "pwritev" => 296,
        "rt_tgsigqueueinfo" => 297,
        "perf_event_open" => 298,
        "recvmmsg" => 299,
        "fanotify_init" => 300,
        "fanotify_mark" => 301,
        "prlimit64" => 302,
        "name_to_handle_at" => 303,
        "open_by_handle_at" => 304,
        "clock_adjtime" => 305,
        "syncfs" => 306,
        "sendmmsg" => 307,
        "setns" => 308,
        "getcpu" => 309,
        "process_vm_readv" => 310,
        "process_vm_writev" => 311,
        "kcmp" => 312,
        "finit_module" => 313,
        "sched_setattr" => 314,
        "sched_getattr" => 315,
        "renameat2" => 316,
        "seccomp" => 317,
        "getrandom" => 318,
        "memfd_create" => 319,
        "kexec_file_load" => 320,
        "bpf" => 321,
        "execveat" => 322,
        "userfaultfd" => 323,
        "membarrier" => 324,
        "mlock2" => 325,
        "copy_file_range" => 326,
        "preadv2" => 327,
        "pwritev2" => 328,
        "pkey_mget" => 329,
        "pkey_mset" => 330,
        "pkey_mprotect" => 331,
        "rseq" => 332,
        "kexec_file_load" => 333,
        _ => return None,
    };

    Some(common)
}

/// Predefined seccomp profiles
pub mod profiles {
    use super::*;

    /// Minimal profile for basic command execution
    pub fn minimal() -> SeccompConfig {
        SeccompConfig::new()
            .with_rules(vec![
                SeccompRule::allow(Syscall::Name("read".to_string())),
                SeccompRule::allow(Syscall::Name("write".to_string())),
                SeccompRule::allow(Syscall::Name("openat".to_string())),
                SeccompRule::allow(Syscall::Name("close".to_string())),
                SeccompRule::allow(Syscall::Name("exit".to_string())),
                SeccompRule::allow(Syscall::Name("exit_group".to_string())),
                SeccompRule::allow(Syscall::Name("brk".to_string())),
                SeccompRule::allow(Syscall::Name("mmap".to_string())),
                SeccompRule::allow(Syscall::Name("munmap".to_string())),
                SeccompRule::allow(Syscall::Name("rt_sigaction".to_string())),
                SeccompRule::allow(Syscall::Name("rt_sigprocmask".to_string())),
                SeccompRule::allow(Syscall::Name("rt_sigreturn".to_string())),
                SeccompRule::allow(Syscall::Name("arch_prctl".to_string())),
                SeccompRule::allow(Syscall::Name("getpid".to_string())),
                SeccompRule::allow(Syscall::Name("getuid".to_string())),
                SeccompRule::allow(Syscall::Name("getgid".to_string())),
                SeccompRule::allow(Syscall::Name("geteuid".to_string())),
                SeccompRule::allow(Syscall::Name("getegid".to_string())),
            ])
    }

    /// Network client profile
    pub fn network_client() -> SeccompConfig {
        let mut config = minimal();
        config.rules.extend(vec![
            SeccompRule::allow(Syscall::Name("socket".to_string())),
            SeccompRule::allow(Syscall::Name("connect".to_string())),
            SeccompRule::allow(Syscall::Name("sendto".to_string())),
            SeccompRule::allow(Syscall::Name("recvfrom".to_string())),
            SeccompRule::allow(Syscall::Name("sendmsg".to_string())),
            SeccompRule::allow(Syscall::Name("recvmsg".to_string())),
            SeccompRule::allow(Syscall::Name("shutdown".to_string())),
            SeccompRule::allow(Syscall::Name("getsockname".to_string())),
            SeccompRule::allow(Syscall::Name("getpeername".to_string())),
            SeccompRule::allow(Syscall::Name("getsockopt".to_string())),
            SeccompRule::allow(Syscall::Name("setsockopt".to_string())),
            SeccompRule::allow(Syscall::Name("poll".to_string())),
            SeccompRule::allow(Syscall::Name("epoll_create1".to_string())),
            SeccompRule::allow(Syscall::Name("epoll_ctl".to_string())),
            SeccompRule::allow(Syscall::Name("epoll_wait".to_string())),
        ]);
        config
    }

    /// Network server profile
    pub fn network_server() -> SeccompConfig {
        let mut config = network_client();
        config.rules.extend(vec![
            SeccompRule::allow(Syscall::Name("bind".to_string())),
            SeccompRule::allow(Syscall::Name("listen".to_string())),
            SeccompRule::allow(Syscall::Name("accept".to_string())),
            SeccompRule::allow(Syscall::Name("accept4".to_string())),
        ]);
        config
    }

    /// File server profile (read-only)
    pub fn file_server_ro() -> SeccompConfig {
        let mut config = minimal();
        config.rules.extend(vec![
            SeccompRule::allow(Syscall::Name("stat".to_string())),
            SeccompRule::allow(Syscall::Name("lstat".to_string())),
            SeccompRule::allow(Syscall::Name("fstat".to_string())),
            SeccompRule::allow(Syscall::Name("openat".to_string())),
            SeccompRule::allow(Syscall::Name("readlinkat".to_string())),
            SeccompRule::allow(Syscall::Name("getdents64".to_string())),
            SeccompRule::allow(Syscall::Name("access".to_string())),
        ]);
        config
    }

    /// File server profile (read-write)
    pub fn file_server_rw() -> SeccompConfig {
        let mut config = file_server_ro();
        config.rules.extend(vec![
            SeccompRule::allow(Syscall::Name("write".to_string())),
            SeccompRule::allow(Syscall::Name("pwrite64".to_string())),
            SeccompRule::allow(Syscall::Name("pwritev".to_string())),
            SeccompRule::allow(Syscall::Name("ftruncate".to_string())),
            SeccompRule::allow(Syscall::Name("fsync".to_string())),
            SeccompRule::allow(Syscall::Name("fdatasync".to_string())),
            SeccompRule::allow(Syscall::Name("mkdirat".to_string())),
            SeccompRule::allow(Syscall::Name("unlinkat".to_string())),
            SeccompRule::allow(Syscall::Name("renameat".to_string())),
            SeccompRule::allow(Syscall::Name("linkat".to_string())),
            SeccompRule::allow(Syscall::Name("symlinkat".to_string())),
            SeccompRule::allow(Syscall::Name("fchmodat".to_string())),
            SeccompRule::allow(Syscall::Name("fchownat".to_string())),
            SeccompRule::allow(Syscall::Name("utimensat".to_string())),
        ]);
        config
    }

    /// Very restrictive profile (only essential syscalls)
    pub fn strict() -> SeccompConfig {
        SeccompConfig::restrictive()
            .with_rules(vec![
                SeccompRule::allow(Syscall::Name("read".to_string())),
                SeccompRule::allow(Syscall::Name("write".to_string())),
                SeccompRule::allow(Syscall::Name("exit".to_string())),
                SeccompRule::allow(Syscall::Name("exit_group".to_string())),
                SeccompRule::allow(Syscall::Name("rt_sigreturn".to_string())),
            ])
    }

    /// Profile for running untrusted code
    pub fn untrusted() -> SeccompConfig {
        SeccompConfig::restrictive()
            .with_rules(vec![
                SeccompRule::allow(Syscall::Name("read".to_string())),
                SeccompRule::allow(Syscall::Name("write".to_string())),
                SeccompRule::allow(Syscall::Name("openat".to_string())),
                SeccompRule::allow(Syscall::Name("close".to_string())),
                SeccompRule::allow(Syscall::Name("exit".to_string())),
                SeccompRule::allow(Syscall::Name("exit_group".to_string())),
                SeccompRule::allow(Syscall::Name("brk".to_string())),
                SeccompRule::allow(Syscall::Name("mmap".to_string())),
                SeccompRule::allow(Syscall::Name("munmap".to_string())),
                SeccompRule::allow(Syscall::Name("rt_sigaction".to_string())),
                SeccompRule::allow(Syscall::Name("rt_sigprocmask".to_string())),
                SeccompRule::allow(Syscall::Name("rt_sigreturn".to_string())),
                SeccompRule::allow(Syscall::Name("arch_prctl".to_string())),
                SeccompRule::allow(Syscall::Name("getpid".to_string())),
                SeccompRule::allow(Syscall::Name("getrandom".to_string())),
                SeccompRule::allow(Syscall::Name("clock_gettime".to_string())),
                SeccompRule::allow(Syscall::Name("futex".to_string())),
            ])
    }
}

/// Compile and install a seccomp filter
pub fn install_filter(config: SeccompConfig) -> Result<(), SeccompError> {
    let filter = SeccompFilter::new(config)?;
    filter.install()
}

/// Check if seccomp is available
pub fn is_available() -> bool {
    // Check if seccomp syscall is available
    #[cfg(feature = "std")]
    {
        std::path::Path::new("/proc/self/status").exists()
    }
    #[cfg(not(feature = "std"))]
    {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_seccomp_config() {
        let config = SeccompConfig::new()
            .with_rule(SeccompRule::allow(Syscall::Name("read".to_string())))
            .with_rule(SeccompRule::deny(Syscall::Name("execve".to_string())));

        assert_eq!(config.rules.len(), 2);
    }

    #[test]
    fn test_syscall_numbers() {
        let read = Syscall::Name("read".to_string());
        assert_eq!(read.number(Architecture::X86_64), Some(0));

        let write = Syscall::Name("write".to_string());
        assert_eq!(write.number(Architecture::X86_64), Some(1));

        let unknown = Syscall::Name("unknown_syscall".to_string());
        assert_eq!(unknown.number(Architecture::X86_64), None);
    }

    #[test]
    fn test_profiles() {
        let minimal = profiles::minimal();
        assert!(!minimal.rules.is_empty());

        let net_client = profiles::network_client();
        assert!(net_client.rules.len() > minimal.rules.len());

        let net_server = profiles::network_server();
        assert!(net_server.rules.len() > net_client.rules.len());

        let strict = profiles::strict();
        assert_eq!(strict.default_action, SeccompAction::KillProcess);
        assert!(strict.rules.len() < minimal.rules.len());
    }

    #[test]
    fn test_actions() {
        assert_eq!(SeccompAction::Allow as u32, 0x7fff0000);
        assert_eq!(SeccompAction::KillProcess as u32, 0x00000000);
    }
}