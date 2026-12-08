//! Landlock Rules Definitions
//!
//! Provides type-safe rule definitions for Landlock filesystem and network access control.

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use alloc::format;
use bitflags::bitflags;
use serde::{Serialize, Deserialize};

/// Landlock rule types
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Rule {
    /// Filesystem access rule
    Filesystem(FsRule),
    /// Network access rule
    Network(NetRule),
}

/// Filesystem access rule
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FsRule {
    /// Path to restrict (must be absolute)
    pub path: String,
    /// Access rights to grant
    pub access: FsAccess,
    /// Allow directory traversal
    pub allow_dir_traversal: bool,
}

impl FsRule {
    /// Create a new filesystem rule
    pub fn new(path: impl Into<String>, access: FsAccess) -> Self {
        Self {
            path: path.into(),
            access,
            allow_dir_traversal: false,
        }
    }

    /// Allow directory traversal
    pub fn with_traversal(mut self, enabled: bool) -> Self {
        self.allow_dir_traversal = enabled;
        self
    }

    /// Convert to Landlock ABI structure
    pub fn to_abi(&self) -> LandlockPathBeneathAttr {
        LandlockPathBeneathAttr {
            allowed_access: self.access.bits(),
            // parent_fd will be set by caller
            parent_fd: 0,
        }
    }
}

/// Filesystem access rights
bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub struct FsAccess: u64 {
        const EXECUTE         = 1 << 0;
        const WRITE_FILE      = 1 << 1;
        const READ_FILE       = 1 << 2;
        const READ_DIR        = 1 << 3;
        const REMOVE_DIR      = 1 << 4;
        const REMOVE_FILE     = 1 << 5;
        const MAKE_CHAR       = 1 << 6;
        const MAKE_DIR        = 1 << 7;
        const MAKE_REG        = 1 << 8;
        const MAKE_SOCK       = 1 << 9;
        const MAKE_FIFO       = 1 << 10;
        const MAKE_BLOCK      = 1 << 11;
        const MAKE_SYM        = 1 << 12;
        const RENAME_TO       = 1 << 13;
        const RENAME_FROM     = 1 << 14;
        const IOCTL_DEV       = 1 << 15;
        const TRUNCATE        = 1 << 16;
        const CREATE_FILE     = 1 << 17;
        const CREATE_DIR      = 1 << 18;
        const APPEND          = 1 << 19;
    }
}

impl FsAccess {
    /// Read-only access
    pub const READ: Self = Self::READ_FILE.union(Self::READ_DIR);

    /// Write access
    pub const WRITE: Self = Self::WRITE_FILE.union(Self::TRUNCATE);

    /// All file operations
    pub const ALL_FILE: Self = Self::READ_FILE
        .union(Self::WRITE_FILE)
        .union(Self::TRUNCATE)
        .union(Self::APPEND)
        .union(Self::CREATE_FILE)
        .union(Self::REMOVE_FILE)
        .union(Self::RENAME_TO)
        .union(Self::RENAME_FROM);

    /// All directory operations
    pub const ALL_DIR: Self = Self::READ_DIR
        .union(Self::MAKE_DIR)
        .union(Self::REMOVE_DIR)
        .union(Self::CREATE_DIR)
        .union(Self::RENAME_TO)
        .union(Self::RENAME_FROM);

    /// All operations
    pub fn all() -> Self {
        Self::from_bits_truncate(u64::MAX)
    }
}

/// Network access rule
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetRule {
    /// Port number (0 = any port)
    pub port: u16,
    /// Access rights to grant
    pub access: NetAccess,
}

impl NetRule {
    /// Create a new network rule
    pub fn new(port: u16, access: NetAccess) -> Self {
        Self { port, access }
    }

    /// Convert to Landlock ABI structure
    pub fn to_abi(&self) -> LandlockNetPortAttr {
        LandlockNetPortAttr {
            allowed_access: self.access.bits(),
            port: self.port,
        }
    }
}

/// Network access rights
bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub struct NetAccess: u64 {
        const TCP_BIND    = 1 << 0;
        const TCP_CONNECT = 1 << 1;
        const UDP_BIND    = 1 << 2;
    }
}

impl NetAccess {
    /// All TCP operations
    pub const TCP: Self = Self::TCP_BIND.union(Self::TCP_CONNECT);

    /// All operations
    pub fn all() -> Self {
        Self::from_bits_truncate(u64::MAX)
    }
}

/// Rule builder for fluent API
pub struct RuleBuilder {
    rules: Vec<Rule>,
}

impl RuleBuilder {
    pub fn new() -> Self {
        Self { rules: Vec::new() }
    }

    /// Add filesystem rule
    pub fn fs_rule(mut self, path: impl Into<String>, access: FsAccess) -> Self {
        self.rules.push(Rule::Filesystem(FsRule::new(path, access)));
        self
    }

    /// Add filesystem rule with traversal
    pub fn fs_rule_traversal(mut self, path: impl Into<String>, access: FsAccess) -> Self {
        self.rules.push(Rule::Filesystem(FsRule::new(path, access).with_traversal(true)));
        self
    }

    /// Add network rule
    pub fn net_rule(mut self, port: u16, access: NetAccess) -> Self {
        self.rules.push(Rule::Network(NetRule::new(port, access)));
        self
    }

    /// Build rules
    pub fn build(self) -> Vec<Rule> {
        self.rules
    }
}

impl Default for RuleBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// Predefined rule sets
pub mod presets {
    use super::*;

    /// Read-only access to system directories
    pub fn system_readonly() -> Vec<Rule> {
        RuleBuilder::new()
            .fs_rule_traversal("/etc", FsAccess::READ)
            .fs_rule_traversal("/usr", FsAccess::READ.union(FsAccess::EXECUTE))
            .fs_rule_traversal("/lib", FsAccess::READ)
            .fs_rule_traversal("/lib64", FsAccess::READ)
            .build()
    }

    /// Write access to temporary directory
    pub fn temp_write() -> Vec<Rule> {
        RuleBuilder::new()
            .fs_rule_traversal("/tmp", FsAccess::READ.union(FsAccess::WRITE).union(FsAccess::CREATE_FILE).union(FsAccess::CREATE_DIR))
            .fs_rule_traversal("/var/tmp", FsAccess::READ.union(FsAccess::WRITE).union(FsAccess::CREATE_FILE).union(FsAccess::CREATE_DIR))
            .build()
    }

    /// Log file access
    pub fn log_write(path: &str) -> Vec<Rule> {
        RuleBuilder::new()
            .fs_rule_traversal(path, FsAccess::WRITE.union(FsAccess::APPEND).union(FsAccess::CREATE_FILE).union(FsAccess::CREATE_DIR))
            .build()
    }

    /// Network client (outbound only)
    pub fn net_client() -> Vec<Rule> {
        RuleBuilder::new()
            .net_rule(0, NetAccess::TCP_CONNECT.union(NetAccess::UDP_BIND))
            .build()
    }

    /// Network server (inbound on specific ports)
    pub fn net_server(ports: &[u16]) -> Vec<Rule> {
        let mut builder = RuleBuilder::new();
        for &port in ports {
            builder = builder.net_rule(port, NetAccess::TCP_BIND);
        }
        builder.build()
    }

    /// Web server ports
    pub fn web_server_ports() -> Vec<Rule> {
        net_server(&[80, 443])
    }

    /// Database ports
    pub fn database_ports() -> Vec<Rule> {
        net_server(&[3306, 5432, 6379])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fs_access() {
        let read = FsAccess::READ;
        assert!(read.contains(FsAccess::READ_FILE));
        assert!(read.contains(FsAccess::READ_DIR));
        assert!(!read.contains(FsAccess::WRITE_FILE));

        let write = FsAccess::WRITE;
        assert!(write.contains(FsAccess::WRITE_FILE));
        assert!(write.contains(FsAccess::TRUNCATE));

        let all_file = FsAccess::ALL_FILE;
        assert!(all_file.contains(FsAccess::READ_FILE));
        assert!(all_file.contains(FsAccess::WRITE_FILE));
        assert!(all_file.contains(FsAccess::CREATE_FILE));
    }

    #[test]
    fn test_net_access() {
        let tcp = NetAccess::TCP;
        assert!(tcp.contains(NetAccess::TCP_BIND));
        assert!(tcp.contains(NetAccess::TCP_CONNECT));
        assert!(!tcp.contains(NetAccess::UDP_BIND));
    }

    #[test]
    fn test_rule_builder() {
        let rules = RuleBuilder::new()
            .fs_rule("/tmp", FsAccess::READ | FsAccess::WRITE)
            .net_rule(80, NetAccess::TCP_BIND)
            .build();

        assert_eq!(rules.len(), 2);
        match &rules[0] {
            Rule::Filesystem(r) => {
                assert_eq!(r.path, "/tmp");
                assert!(r.access.contains(FsAccess::READ));
                assert!(r.access.contains(FsAccess::WRITE));
            }
            _ => panic!("expected filesystem rule"),
        }
        match &rules[1] {
            Rule::Network(r) => {
                assert_eq!(r.port, 80);
                assert!(r.access.contains(NetAccess::TCP_BIND));
            }
            _ => panic!("expected network rule"),
        }
    }

    #[test]
    fn test_presets() {
        let sys = presets::system_readonly();
        assert!(!sys.is_empty());

        let temp = presets::temp_write();
        assert!(!temp.is_empty());

        let web = presets::web_server_ports();
        assert_eq!(web.len(), 2);

        let db = presets::database_ports();
        assert_eq!(db.len(), 3);
    }
}