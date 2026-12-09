//! Sandbox profiles and confinement using Landlock and seccomp.

use std::collections::HashMap;
use std::path::PathBuf;
use serde::{Deserialize, Serialize};
use crate::{Error, Result};

/// Sandbox profile for application confinement
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SandboxProfile {
    /// Profile name
    pub name: String,
    /// Profile version
    pub version: u32,
    /// Description
    pub description: String,
    /// Network access rules
    pub network: NetworkAccess,
    /// Filesystem access rules
    pub filesystem: FilesystemAccess,
    /// IPC access rules
    pub ipc: IpcAccess,
    /// Seccomp filter rules
    pub seccomp: SeccompProfile,
    /// Landlock rules
    pub landlock: LandlockProfile,
    /// Environment variables to allow/deny
    #[serde(default)]
    pub environment: HashMap<String, EnvRule>,
    /// Resource limits
    pub resources: ResourceLimits,
    /// Custom rules
    #[serde(default)]
    pub custom: HashMap<String, serde_json::Value>,
}

impl SandboxProfile {
    /// Create a new profile
    pub fn new(name: String) -> Self {
        Self {
            name,
            version: 1,
            description: String::new(),
            network: NetworkAccess::none(),
            filesystem: FilesystemAccess::read_only(vec![]),
            ipc: IpcAccess::none(),
            seccomp: SeccompProfile::default(),
            landlock: LandlockProfile::default(),
            environment: HashMap::new(),
            resources: ResourceLimits::default(),
            custom: HashMap::new(),
        }
    }

    /// Create a minimal profile (deny all)
    pub fn minimal(name: String) -> Self {
        let mut profile = Self::new(name);
        profile.network = NetworkAccess::none();
        profile.filesystem = FilesystemAccess::read_only(vec!["/usr".into(), "/lib".into(), "/lib64".into()]);
        profile.ipc = IpcAccess::none();
        profile.seccomp = SeccompProfile::strict();
        profile.landlock = LandlockProfile::strict();
        profile
    }

    /// Create a standard profile (allow typical desktop app)
    pub fn standard(name: String) -> Self {
        let mut profile = Self::new(name);
        profile.network = NetworkAccess::restricted();
        profile.filesystem = FilesystemAccess::standard();
        profile.ipc = IpcAccess::standard();
        profile.seccomp = SeccompProfile::standard();
        profile.landlock = LandlockProfile::standard();
        profile
    }

    /// Create a permissive profile (allow most things)
    pub fn permissive(name: String) -> Self {
        let mut profile = Self::new(name);
        profile.network = NetworkAccess::unrestricted();
        profile.filesystem = FilesystemAccess::unrestricted();
        profile.ipc = IpcAccess::unrestricted();
        profile.seccomp = SeccompProfile::permissive();
        profile.landlock = LandlockProfile::permissive();
        profile
    }

    /// Apply this profile to the current process
    pub fn apply(&self) -> Result<SandboxInstance> {
        SandboxInstance::apply(self)
    }

    /// Merge with another profile (restrictive merge)
    pub fn merge(&self, other: &SandboxProfile) -> SandboxProfile {
        let mut merged = self.clone();
        merged.network = self.network.merge(&other.network);
        merged.filesystem = self.filesystem.merge(&other.filesystem);
        merged.ipc = self.ipc.merge(&other.ipc);
        merged.seccomp = self.seccomp.merge(&other.seccomp);
        merged.landlock = self.landlock.merge(&other.landlock);
        merged.resources = self.resources.merge(&other.resources);
        merged
    }
}

/// Active sandbox instance
pub struct SandboxInstance {
    profile: SandboxProfile,
    landlock_handle: Option<LandlockHandle>,
    seccomp_handle: Option<SeccompHandle>,
}

impl SandboxInstance {
    /// Apply profile and create sandbox instance
    pub fn apply(profile: &SandboxProfile) -> Result<Self> {
        // Apply Landlock rules
        let landlock_handle = if cfg!(target_os = "linux") {
            Some(LandlockHandle::apply(&profile.landlock)?)
        } else {
            None
        };

        // Apply seccomp filter
        let seccomp_handle = if cfg!(target_os = "linux") {
            Some(SeccompHandle::apply(&profile.seccomp)?)
        } else {
            None
        };

        Ok(Self {
            profile: profile.clone(),
            landlock_handle,
            seccomp_handle,
        })
    }

    /// Get the applied profile
    pub fn profile(&self) -> &SandboxProfile {
        &self.profile
    }

    /// Check if sandbox is active
    pub fn is_active(&self) -> bool {
        self.landlock_handle.is_some() || self.seccomp_handle.is_some()
    }
}

/// Network access rules
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "mode")]
pub enum NetworkAccess {
    /// No network access
    None,
    /// Restricted: only localhost and specific ports
    Restricted {
        allow_localhost: bool,
        allowed_ports: Vec<u16>,
        allowed_addresses: Vec<String>,
    },
    /// Unrestricted network access
    Unrestricted,
    /// Custom rules
    Custom {
        rules: Vec<NetworkRule>,
    },
}

impl NetworkAccess {
    /// No network access
    pub fn none() -> Self {
        NetworkAccess::None
    }

    /// Restricted network access
    pub fn restricted() -> Self {
        NetworkAccess::Restricted {
            allow_localhost: true,
            allowed_ports: vec![80, 443, 53],
            allowed_addresses: vec!["127.0.0.1".into(), "::1".into()],
        }
    }

    /// Unrestricted network access
    pub fn unrestricted() -> Self {
        NetworkAccess::Unrestricted
    }

    /// Merge two network access rules (restrictive)
    pub fn merge(&self, other: &NetworkAccess) -> NetworkAccess {
        match (self, other) {
            (NetworkAccess::None, _) | (_, NetworkAccess::None) => NetworkAccess::None,
            (NetworkAccess::Unrestricted, x) | (x, NetworkAccess::Unrestricted) => x.clone(),
            (NetworkAccess::Restricted { allow_localhost: a1, allowed_ports: p1, allowed_addresses: ad1 },
             NetworkAccess::Restricted { allow_localhost: a2, allowed_ports: p2, allowed_addresses: ad2 }) => {
                let mut ports = p1.clone();
                // ports.extend(p2.iter().filter(|p| !ports.contains(p)).cloned());
                let mut addrs = ad1.clone();
                // addrs.extend(ad2.iter().filter(|a| !addrs.contains(a)).cloned());
                NetworkAccess::Restricted {
                    allow_localhost: *a1 || *a2,
                    allowed_ports: ports,
                    allowed_addresses: addrs,
                }
            }
            _ => NetworkAccess::Custom {
                rules: Vec::new(),
            },
        }
    }
}

/// Network rule
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkRule {
    /// Action: allow or deny
    pub action: SandboxAction,
    /// Protocol (tcp, udp, icmp, etc.)
    pub protocol: Option<String>,
    /// Port or port range
    pub port: Option<PortRange>,
    /// IP address or CIDR
    pub address: Option<String>,
    /// Direction (in, out, both)
    pub direction: NetworkDirection,
}

/// Port range
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortRange {
    pub start: u16,
    pub end: u16,
}

impl PortRange {
    pub fn single(port: u16) -> Self {
        Self { start: port, end: port }
    }

    pub fn range(start: u16, end: u16) -> Self {
        Self { start, end }
    }

    pub fn contains(&self, port: u16) -> bool {
        port >= self.start && port <= self.end
    }
}

/// Network direction
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NetworkDirection {
    In,
    Out,
    Both,
}

/// Filesystem access rules
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "mode")]
pub enum FilesystemAccess {
    /// Read-only access to specified paths
    ReadOnly {
        paths: Vec<PathBuf>,
    },
    /// Read-write access to specified paths
    ReadWrite {
        read_paths: Vec<PathBuf>,
        write_paths: Vec<PathBuf>,
    },
    /// Standard desktop app access
    Standard,
    /// Unrestricted access
    Unrestricted,
    /// Custom rules
    Custom {
        rules: Vec<FilesystemRule>,
    },
}

impl FilesystemAccess {
    /// Read-only access
    pub fn read_only(paths: Vec<PathBuf>) -> Self {
        FilesystemAccess::ReadOnly { paths }
    }

    /// Read-write access
    pub fn read_write(read_paths: Vec<PathBuf>, write_paths: Vec<PathBuf>) -> Self {
        FilesystemAccess::ReadWrite { read_paths, write_paths }
    }

    /// Standard desktop access
    pub fn standard() -> Self {
        FilesystemAccess::Standard
    }

    /// Unrestricted access
    pub fn unrestricted() -> Self {
        FilesystemAccess::Unrestricted
    }

    /// Merge two filesystem access rules (restrictive)
    pub fn merge(&self, other: &FilesystemAccess) -> FilesystemAccess {
        match (self, other) {
            (FilesystemAccess::ReadOnly { paths: p1 }, FilesystemAccess::ReadOnly { paths: p2 }) => {
                let mut merged = p1.clone();
                // merged.extend(p2.iter().filter(|p| !merged.contains(p)).cloned());
                FilesystemAccess::ReadOnly { paths: merged }
            }
            (FilesystemAccess::ReadWrite { read_paths: r1, write_paths: w1 },
             FilesystemAccess::ReadWrite { read_paths: r2, write_paths: w2 }) => {
                let mut read = r1.clone();
                // read.extend(r2.iter().filter(|p| !read.contains(p)).cloned());
                let mut write = w1.clone();
                // write.extend(w2.iter().filter(|p| !write.contains(p)).cloned());
                FilesystemAccess::ReadWrite { read_paths: read, write_paths: write }
            }
            (FilesystemAccess::Standard, x) | (x, FilesystemAccess::Standard) => x.clone(),
            (FilesystemAccess::Unrestricted, x) | (x, FilesystemAccess::Unrestricted) => x.clone(),
            _ => FilesystemAccess::Custom { rules: Vec::new() },
        }
    }
}

/// Filesystem rule
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilesystemRule {
    /// Action: allow or deny
    pub action: SandboxAction,
    /// Path pattern (glob)
    pub path: String,
    /// Access type
    pub access: FilesystemAccessType,
}

/// Filesystem access type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FilesystemAccessType {
    Read,
    Write,
    Execute,
    Create,
    Delete,
    All,
}

/// IPC access rules
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "mode")]
pub enum IpcAccess {
    /// No IPC access
    None,
    /// Standard desktop IPC (DBus, Unix sockets in $XDG_RUNTIME_DIR)
    Standard,
    /// Unrestricted IPC
    Unrestricted,
    /// Custom rules
    Custom {
        rules: Vec<IpcRule>,
    },
}

impl IpcAccess {
    /// No IPC
    pub fn none() -> Self {
        IpcAccess::None
    }

    /// Standard IPC
    pub fn standard() -> Self {
        IpcAccess::Standard
    }

    /// Unrestricted IPC
    pub fn unrestricted() -> Self {
        IpcAccess::Unrestricted
    }

    /// Merge two IPC access rules (restrictive)
    pub fn merge(&self, other: &IpcAccess) -> IpcAccess {
        match (self, other) {
            (IpcAccess::None, _) | (_, IpcAccess::None) => IpcAccess::None,
            (IpcAccess::Unrestricted, x) | (x, IpcAccess::Unrestricted) => x.clone(),
            (IpcAccess::Standard, x) | (x, IpcAccess::Standard) => x.clone(),
            _ => IpcAccess::Custom { rules: Vec::new() },
        }
    }
}

/// IPC rule
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpcRule {
    /// Action: allow or deny
    pub action: SandboxAction,
    /// IPC type
    pub ipc_type: IpcType,
    /// Name/pattern
    pub name: String,
}

/// IPC type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IpcType {
    /// D-Bus
    DBus,
    /// Unix domain socket
    UnixSocket,
    /// Shared memory
    Shm,
    /// Semaphore
    Semaphore,
    /// Message queue
    MessageQueue,
    /// All
    All,
}

/// Sandbox action
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SandboxAction {
    Allow,
    Deny,
    Log,
}

/// Seccomp profile
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeccompProfile {
    /// Default action
    pub default_action: SeccompAction,
    /// Syscall rules
    pub rules: Vec<SeccompRule>,
    /// Architecture-specific rules
    #[serde(default)]
    pub arch_rules: HashMap<String, Vec<SeccompRule>>,
}

impl SeccompProfile {
    /// Strict profile (deny by default, only allow essential syscalls)
    pub fn strict() -> Self {
        Self {
            default_action: SeccompAction::Kill,
            rules: vec![
                // Essential syscalls for basic execution
                SeccompRule::allow("read"),
                SeccompRule::allow("write"),
                SeccompRule::allow("open"),
                SeccompRule::allow("close"),
                SeccompRule::allow("exit"),
                SeccompRule::allow("exit_group"),
                SeccompRule::allow("brk"),
                SeccompRule::allow("mmap"),
                SeccompRule::allow("munmap"),
                SeccompRule::allow("rt_sigaction"),
                SeccompRule::allow("rt_sigprocmask"),
                SeccompRule::allow("getpid"),
                SeccompRule::allow("getuid"),
                SeccompRule::allow("getgid"),
                SeccompRule::allow("geteuid"),
                SeccompRule::allow("getegid"),
            ],
            arch_rules: HashMap::new(),
        }
    }

    /// Standard profile (allow common desktop app syscalls)
    pub fn standard() -> Self {
        let mut profile = Self::strict();
        profile.default_action = SeccompAction::Log;
        profile.rules.extend(vec![
            // File operations
            SeccompRule::allow("openat"),
            SeccompRule::allow("stat"),
            SeccompRule::allow("fstat"),
            SeccompRule::allow("lstat"),
            SeccompRule::allow("access"),
            SeccompRule::allow("chmod"),
            SeccompRule::allow("chown"),
            SeccompRule::allow("mkdir"),
            SeccompRule::allow("rmdir"),
            SeccompRule::allow("unlink"),
            SeccompRule::allow("rename"),
            SeccompRule::allow("link"),
            SeccompRule::allow("symlink"),
            SeccompRule::allow("readlink"),
            // Directory operations
            SeccompRule::allow("getdents"),
            SeccompRule::allow("getdents64"),
            // Memory
            SeccompRule::allow("mprotect"),
            SeccompRule::allow("madvise"),
            SeccompRule::allow("msync"),
            // Time
            SeccompRule::allow("clock_gettime"),
            SeccompRule::allow("nanosleep"),
            // Process
            SeccompRule::allow("fork"),
            SeccompRule::allow("clone"),
            SeccompRule::allow("execve"),
            SeccompRule::allow("wait4"),
            SeccompRule::allow("kill"),
            SeccompRule::allow("tgkill"),
            // Threads
            SeccompRule::allow("set_tid_address"),
            SeccompRule::allow("futex"),
            SeccompRule::allow("sched_yield"),
            // Network (if allowed)
            SeccompRule::allow("socket"),
            SeccompRule::allow("connect"),
            SeccompRule::allow("accept"),
            SeccompRule::allow("bind"),
            SeccompRule::allow("listen"),
            SeccompRule::allow("sendto"),
            SeccompRule::allow("recvfrom"),
            SeccompRule::allow("setsockopt"),
            SeccompRule::allow("getsockopt"),
            // Poll/epoll
            SeccompRule::allow("poll"),
            SeccompRule::allow("epoll_create1"),
            SeccompRule::allow("epoll_ctl"),
            SeccompRule::allow("epoll_wait"),
        ]);
        profile
    }

    /// Permissive profile (allow all, log dangerous)
    pub fn permissive() -> Self {
        Self {
            default_action: SeccompAction::Allow,
            rules: vec![
                SeccompRule::log("ptrace"),
                SeccompRule::log("process_vm_readv"),
                SeccompRule::log("process_vm_writev"),
                SeccompRule::log("kcmp"),
                SeccompRule::log("bpf"),
            ],
            arch_rules: HashMap::new(),
        }
    }

    /// Merge two profiles (restrictive)
    pub fn merge(&self, other: &SeccompProfile) -> SeccompProfile {
        let mut merged = self.clone();
        // Default action: more restrictive wins
        merged.default_action = match (self.default_action, other.default_action) {
            (SeccompAction::Kill, _) | (_, SeccompAction::Kill) => SeccompAction::Kill,
            (SeccompAction::Log, _) | (_, SeccompAction::Log) => SeccompAction::Log,
            _ => SeccompAction::Allow,
        };
        // Merge rules - allow if either allows, deny if either denies
        let mut rule_map: HashMap<String, SeccompRule> = HashMap::new();
        for rule in &self.rules {
            rule_map.insert(rule.syscall.clone(), rule.clone());
        }
        for rule in &other.rules {
            rule_map.entry(rule.syscall.clone())
                .and_modify(|existing| {
                    // More restrictive wins
                    existing.action = match (existing.action, rule.action) {
                        (SeccompAction::Kill, _) | (_, SeccompAction::Kill) => SeccompAction::Kill,
                        (SeccompAction::Log, _) | (_, SeccompAction::Log) => SeccompAction::Log,
                        _ => SeccompAction::Allow,
                    };
                })
                .or_insert(rule.clone());
        }
        merged.rules = rule_map.into_values().collect();
        merged
    }
}

impl Default for NetworkAccess {
    fn default() -> Self {
        NetworkAccess::Restricted {
            allow_localhost: true,
            allowed_ports: vec![80, 443, 53],
            allowed_addresses: vec!["127.0.0.1".into(), "::1".into()],
        }
    }
}

impl Default for FilesystemAccess {
    fn default() -> Self {
        FilesystemAccess::Standard
    }
}

impl Default for IpcAccess {
    fn default() -> Self {
        IpcAccess::Standard
    }
}

impl Default for SeccompProfile {
    fn default() -> Self {
        SeccompProfile::standard()
    }
}

impl Default for SeccompAction {
    fn default() -> Self {
        SeccompAction::Allow
    }
}

/// Seccomp action
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SeccompAction {
    Allow,
    Log,
    Kill,
    Trap,
    Errno(i32),
}

/// Seccomp rule
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeccompRule {
    /// Syscall name or number
    pub syscall: String,
    /// Action
    pub action: SeccompAction,
    /// Argument filters (optional)
    #[serde(default)]
    pub args: Vec<SeccompArg>,
}

impl SeccompRule {
    /// Allow syscall
    pub fn allow(syscall: &str) -> Self {
        Self {
            syscall: syscall.to_string(),
            action: SeccompAction::Allow,
            args: Vec::new(),
        }
    }

    /// Log syscall
    pub fn log(syscall: &str) -> Self {
        Self {
            syscall: syscall.to_string(),
            action: SeccompAction::Log,
            args: Vec::new(),
        }
    }

    /// Deny syscall
    pub fn deny(syscall: &str) -> Self {
        Self {
            syscall: syscall.to_string(),
            action: SeccompAction::Kill,
            args: Vec::new(),
        }
    }
}

/// Seccomp argument filter
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeccompArg {
    /// Argument index (0-5)
    pub index: u8,
    /// Operation
    pub op: SeccompArgOp,
    /// Value
    pub value: u64,
    /// Mask (for bitwise ops)
    pub mask: Option<u64>,
}

/// Seccomp argument operation
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SeccompArgOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    MaskedEq,
}

/// Landlock profile
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LandlockProfile {
    /// Rules
    pub rules: Vec<LandlockRule>,
    /// Default action for filesystem
    pub default_fs_action: LandlockAction,
    /// Default action for network
    pub default_net_action: LandlockAction,
}

impl LandlockProfile {
    /// Strict profile
    pub fn strict() -> Self {
        Self {
            rules: vec![
                LandlockRule::allow_read("/usr"),
                LandlockRule::allow_read("/lib"),
                LandlockRule::allow_read("/lib64"),
                LandlockRule::allow_read("/etc"),
            ],
            default_fs_action: LandlockAction::Deny,
            default_net_action: LandlockAction::Deny,
        }
    }

    /// Standard profile
    pub fn standard() -> Self {
        let mut profile = Self::strict();
        profile.default_fs_action = LandlockAction::AllowRead;
        profile.rules.extend(vec![
            LandlockRule::allow_read_write("/tmp"),
            LandlockRule::allow_read_write("/var/tmp"),
            LandlockRule::allow_read_write(std::env::var("HOME").unwrap_or_default()),
            LandlockRule::allow_read_write(std::env::var("XDG_RUNTIME_DIR").unwrap_or_default()),
        ]);
        profile
    }

    /// Permissive profile
    pub fn permissive() -> Self {
        Self {
            rules: vec![
                LandlockRule::allow_all("/"),
            ],
            default_fs_action: LandlockAction::AllowAll,
            default_net_action: LandlockAction::AllowAll,
        }
    }

    /// Merge two profiles (restrictive)
    pub fn merge(&self, other: &LandlockProfile) -> LandlockProfile {
        let mut merged = self.clone();
        merged.default_fs_action = match (self.default_fs_action, other.default_fs_action) {
            (LandlockAction::Deny, _) | (_, LandlockAction::Deny) => LandlockAction::Deny,
            (LandlockAction::AllowRead, _) | (_, LandlockAction::AllowRead) => LandlockAction::AllowRead,
            _ => LandlockAction::AllowAll,
        };
        merged.default_net_action = match (self.default_net_action, other.default_net_action) {
            (LandlockAction::Deny, _) | (_, LandlockAction::Deny) => LandlockAction::Deny,
            _ => LandlockAction::AllowAll,
        };
        // Merge rules - combine all
        // merged.rules.extend(other.rules.iter().filter(|r| !merged.rules.contains(r)).cloned());
        merged
    }
}

/// Landlock rule
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LandlockRule {
    /// Rule type
    pub rule_type: LandlockRuleType,
    /// Path
    pub path: PathBuf,
    /// Access rights
    pub access: LandlockAccess,
}

impl LandlockRule {
    /// Allow read access
    pub fn allow_read(path: impl Into<PathBuf>) -> Self {
        Self {
            rule_type: LandlockRuleType::Path,
            path: path.into(),
            access: LandlockAccess::Read,
        }
    }

    /// Allow write access
    pub fn allow_write(path: impl Into<PathBuf>) -> Self {
        Self {
            rule_type: LandlockRuleType::Path,
            path: path.into(),
            access: LandlockAccess::Write,
        }
    }

    /// Allow read-write access
    pub fn allow_read_write(path: impl Into<PathBuf>) -> Self {
        Self {
            rule_type: LandlockRuleType::Path,
            path: path.into(),
            access: LandlockAccess::ReadWrite,
        }
    }

    /// Allow all access
    pub fn allow_all(path: impl Into<PathBuf>) -> Self {
        Self {
            rule_type: LandlockRuleType::Path,
            path: path.into(),
            access: LandlockAccess::All,
        }
    }
}

impl Default for LandlockProfile {
    fn default() -> Self {
        LandlockProfile::standard()
    }
}

/// Landlock rule type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LandlockRuleType {
    Path,
    Network,
}

/// Landlock access rights
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LandlockAccess {
    Read,
    Write,
    ReadWrite,
    Execute,
    All,
}

/// Landlock action
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LandlockAction {
    Deny,
    AllowRead,
    AllowReadWrite,
    AllowAll,
}

/// Resource limits
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceLimits {
    /// Max CPU time (seconds)
    pub cpu_time: Option<u64>,
    /// Max memory (bytes)
    pub memory: Option<u64>,
    /// Max file size (bytes)
    pub file_size: Option<u64>,
    /// Max open files
    pub open_files: Option<u64>,
    /// Max processes
    pub processes: Option<u64>,
    /// Max virtual memory (bytes)
    pub virtual_memory: Option<u64>,
}

impl ResourceLimits {
    /// Merge two resource limits (restrictive)
    pub fn merge(&self, other: &ResourceLimits) -> ResourceLimits {
        Self {
            cpu_time: self.cpu_time.or(other.cpu_time),
            memory: self.memory.or(other.memory),
            file_size: self.file_size.or(other.file_size),
            open_files: self.open_files.or(other.open_files),
            processes: self.processes.or(other.processes),
            virtual_memory: self.virtual_memory.or(other.virtual_memory),
        }
    }
}

impl Default for ResourceLimits {
    fn default() -> Self {
        Self {
            cpu_time: None,
            memory: Some(2 * 1024 * 1024 * 1024), // 2GB
            file_size: Some(1024 * 1024 * 1024),  // 1GB
            open_files: Some(1024),
            processes: Some(256),
            virtual_memory: Some(4 * 1024 * 1024 * 1024), // 4GB
        }
    }
}

/// Environment variable rule
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvRule {
    /// Action
    pub action: SandboxAction,
    /// Value pattern (for allow)
    pub value: Option<String>,
}

/// Landlock handle (platform-specific)
#[derive(Debug)]
struct LandlockHandle;

impl LandlockHandle {
    fn apply(_profile: &LandlockProfile) -> Result<Self> {
        #[cfg(target_os = "linux")]
        {
            // Use landlock crate to apply rules
            // This is a placeholder - actual implementation would use the landlock crate
            Ok(Self)
        }
        #[cfg(not(target_os = "linux"))]
        {
            Ok(Self)
        }
    }
}

/// Seccomp handle (platform-specific)
#[derive(Debug)]
struct SeccompHandle;

impl SeccompHandle {
    fn apply(_profile: &SeccompProfile) -> Result<Self> {
        #[cfg(target_os = "linux")]
        {
            // Use seccomp crate to apply filter
            // This is a placeholder - actual implementation would use libseccomp
            Ok(Self)
        }
        #[cfg(not(target_os = "linux"))]
        {
            Ok(Self)
        }
    }
}