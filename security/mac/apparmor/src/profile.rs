//! AppArmor Profile Management
//!
//! Provides tools for creating, compiling, and managing AppArmor profiles
//! specifically tailored for RUSTOS services.

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use alloc::format;
use alloc::collections::BTreeMap;
use alloc::collections::BTreeSet;
#[cfg(feature = "std")]
use std::path::{Path, PathBuf};
#[cfg(feature = "std")]
use std::fs;
use thiserror::Error;

/// Profile compilation errors
#[derive(Error, Debug)]
pub enum ProfileError {
    #[error("AppArmor parser not found: {0}")]
    ParserNotFound(String),
    #[error("Profile source not found: {0}")]
    SourceNotFound(String),
    #[error("Compilation failed: {0}")]
    CompilationFailed(String),
    #[error("Installation failed: {0}")]
    InstallationFailed(String),
    #[error("Invalid profile syntax: {0}")]
    InvalidSyntax(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

/// AppArmor profile representation
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Profile {
    pub name: String,
    pub mode: ProfileMode,
    pub version: String,
    pub description: String,
    pub includes: Vec<String>,
    pub variables: BTreeMap<String, String>,
    pub rules: Vec<Rule>,
    pub hats: BTreeMap<String, Profile>,
}

/// Profile enforcement mode
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ProfileMode {
    Enforce,
    Complain,
    Unconfined,
    Audit,
}

/// Rule types in AppArmor profiles
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Rule {
    /// Path rule: `/path/** rw,`
    Path {
        path: String,
        permissions: Vec<Permission>,
        modifiers: Vec<Modifier>,
    },
    /// Capability rule: `capability sys_admin,`
    Capability {
        capabilities: Vec<String>,
    },
    /// Network rule: `network inet stream,`
    Network {
        family: NetworkFamily,
        sock_type: SockType,
        protocol: Option<String>,
    },
    /// Mount rule: `mount fstype=ext4 -> /mnt/data,`
    Mount {
        fstype: Option<String>,
        target: Option<String>,
        options: Vec<String>,
    },
    /// Ptrace rule: `ptrace trace,`
    Ptrace {
        permissions: Vec<PtracePerm>,
    },
    /// Signal rule: `signal (send, receive) peer=label,`
    Signal {
        permissions: Vec<SignalPerm>,
        peer: Option<String>,
    },
    /// D-Bus rule: `dbus (send, receive) bus=system,`
    Dbus {
        permissions: Vec<DbusPerm>,
        bus: Option<String>,
        peer: Option<String>,
    },
    /// File rule (generic)
    File {
        path: String,
        permissions: Vec<FilePerm>,
    },
    /// Deny rule
    Deny {
        rule: Box<Rule>,
    },
    /// Audit rule
    Audit {
        rule: Box<Rule>,
    },
    /// Include another profile
    Include {
        profile: String,
    },
    /// Variable definition
    Variable {
        name: String,
        value: String,
    },
    /// Comment
    Comment(String),
    /// Raw rule text
    Raw(String),
}

/// File permissions
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum FilePerm {
    Read,
    Write,
    Append,
    Execute,
    Lock,
    Link,
    Create,
    Delete,
    DeleteSelf,
    Mkdir,
    Rmdir,
    Getattr,
    Setattr,
    Readlink,
    Open,
    All,
}

impl FilePerm {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Read => "r",
            Self::Write => "w",
            Self::Append => "a",
            Self::Execute => "x",
            Self::Lock => "l",
            Self::Link => "k",
            Self::Create => "c",
            Self::Delete => "d",
            Self::DeleteSelf => "D",
            Self::Mkdir => "m",
            Self::Rmdir => "r",
            Self::Getattr => "g",
            Self::Setattr => "s",
            Self::Readlink => "R",
            Self::Open => "o",
            Self::All => "*",
        }
    }
}

/// Permission modifiers
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Modifier {
    /// `Px` - execute with profile transition
    Px,
    /// `Px` - execute with profile transition (clean environment)
    PxClean,
    /// `Cx` - execute with child profile transition
    Cx,
    /// `Cx` - execute with child profile transition (clean environment)
    CxClean,
    /// `Ux` - execute unconfined
    Ux,
    /// `Ux` - execute unconfined (clean environment)
    UxClean,
    /// `ix` - inherit profile
    Ix,
    /// `ix` - inherit profile (clean environment)
    IxClean,
    /// `px` - execute with profile transition (legacy)
    PxLegacy,
    /// `cx` - execute with child profile transition (legacy)
    CxLegacy,
    /// `ux` - execute unconfined (legacy)
    UxLegacy,
}

impl Modifier {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Px => "Px",
            Self::PxClean => "Px",
            Self::Cx => "Cx",
            Self::CxClean => "Cx",
            Self::Ux => "Ux",
            Self::UxClean => "Ux",
            Self::Ix => "ix",
            Self::IxClean => "ix",
            Self::PxLegacy => "px",
            Self::CxLegacy => "cx",
            Self::UxLegacy => "ux",
        }
    }
}

/// Network family
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum NetworkFamily {
    Inet,
    Inet6,
    Unix,
    Packet,
    Netlink,
}

/// Socket type
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SockType {
    Stream,
    Dgram,
    Raw,
    Seqpacket,
    Rdma,
}

/// Ptrace permissions
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PtracePerm {
    Trace,
    Read,
    Write,
    Attach,
    Detach,
}

/// Signal permissions
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SignalPerm {
    Send,
    Receive,
}

/// D-Bus permissions
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DbusPerm {
    Send,
    Receive,
    Acquire,
}

/// Permission type (generic)
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Permission {
    File(FilePerm),
    Capability(String),
    Network(NetworkFamily, SockType),
    Mount,
    Ptrace(PtracePerm),
    Signal(SignalPerm),
    Dbus(DbusPerm),
}

impl Profile {
    /// Create a new profile
    pub fn new(name: &str, mode: ProfileMode) -> Self {
        Self {
            name: name.to_string(),
            mode,
            version: "1.0".to_string(),
            description: String::new(),
            includes: Vec::new(),
            variables: BTreeMap::new(),
            rules: Vec::new(),
            hats: BTreeMap::new(),
        }
    }

    /// Set description
    pub fn with_description(mut self, desc: &str) -> Self {
        self.description = desc.to_string();
        self
    }

    /// Set version
    pub fn with_version(mut self, version: &str) -> Self {
        self.version = version.to_string();
        self
    }

    /// Add include
    pub fn with_include(mut self, include: &str) -> Self {
        self.includes.push(include.to_string());
        self
    }

    /// Add variable
    pub fn with_variable(mut self, name: &str, value: &str) -> Self {
        self.variables.insert(name.to_string(), value.to_string());
        self
    }

    /// Add rule
    pub fn with_rule(mut self, rule: Rule) -> Self {
        self.rules.push(rule);
        self
    }

    /// Add path rule
    pub fn allow_path(mut self, path: &str, perms: Vec<FilePerm>) -> Self {
        self.rules.push(Rule::Path {
            path: path.to_string(),
            permissions: perms,
            modifiers: Vec::new(),
        });
        self
    }

    /// Add capability rule
    pub fn allow_capability(mut self, caps: Vec<String>) -> Self {
        self.rules.push(Rule::Capability { capabilities: caps });
        self
    }

    /// Add network rule
    pub fn allow_network(mut self, family: NetworkFamily, sock_type: SockType) -> Self {
        self.rules.push(Rule::Network {
            family,
            sock_type,
            protocol: None,
        });
        self
    }

    /// Add hat (sub-profile)
    pub fn with_hat(mut self, name: &str, hat: Profile) -> Self {
        self.hats.insert(name.to_string(), hat);
        self
    }

    /// Generate profile source
    pub fn to_source(&self) -> String {
        let mut src = String::new();

        // Header comment
        if !self.description.is_empty() {
            src.push_str(&format!("# {}\n", self.description));
            src.push_str(&format!("# Version: {}\n\n", self.version));
        }

        // Profile declaration
        let mode_str = match self.mode {
            ProfileMode::Enforce => "enforce",
            ProfileMode::Complain => "complain",
            ProfileMode::Unconfined => "unconfined",
            ProfileMode::Audit => "audit",
        };
        src.push_str(&format!("profile {} {} {{\n", self.name, mode_str));

        // Includes
        for inc in &self.includes {
            src.push_str(&format!("  #include <{}>\n", inc));
        }
        if !self.includes.is_empty() {
            src.push_str("\n");
        }

        // Variables
        for (name, value) in &self.variables {
            src.push_str(&format!("  @{}={}\n", name, value));
        }
        if !self.variables.is_empty() {
            src.push_str("\n");
        }

        // Rules
        for rule in &self.rules {
            src.push_str("  ");
            src.push_str(&rule.to_string());
            src.push_str(",\n");
        }

        // Hats
        for (hat_name, hat_profile) in &self.hats {
            src.push_str("\n");
            src.push_str(&format!("  ^{} {{\n", hat_name));
            for rule in &hat_profile.rules {
                src.push_str("    ");
                src.push_str(&rule.to_string());
                src.push_str(",\n");
            }
            src.push_str("  }\n");
        }

        src.push_str("}\n");
        src
    }

    /// Write profile to file
    #[cfg(feature = "std")]
    pub fn write_to_file(&self, path: &Path) -> Result<(), ProfileError> {
        fs::write(path, self.to_source())?;
        Ok(())
    }
}

impl Rule {
    fn format_permissions(perms: &[FilePerm]) -> String {
        perms.iter()
            .map(|p| p.as_str())
            .collect::<Vec<_>>()
            .join("")
    }

    fn format_modifiers(mods: &[Modifier]) -> String {
        if mods.is_empty() {
            String::new()
        } else {
            format!(" {}", mods.iter().map(|m| m.as_str()).collect::<Vec<_>>().join(" "))
        }
    }
}

impl fmt::Display for Rule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Rule::Path { path, permissions, modifiers } => {
                let perms = Self::format_permissions(permissions);
                let mods = Self::format_modifiers(modifiers);
                write!(f, "{} {}{}", path, perms, mods)
            }
            Rule::Capability { capabilities } => {
                write!(f, "capability {}", capabilities.join(","))
            }
            Rule::Network { family, sock_type, protocol } => {
                let fam = match family {
                    NetworkFamily::Inet => "inet",
                    NetworkFamily::Inet6 => "inet6",
                    NetworkFamily::Unix => "unix",
                    NetworkFamily::Packet => "packet",
                    NetworkFamily::Netlink => "netlink",
                };
                let typ = match sock_type {
                    SockType::Stream => "stream",
                    SockType::Dgram => "dgram",
                    SockType::Raw => "raw",
                    SockType::Seqpacket => "seqpacket",
                    SockType::Rdma => "rdma",
                };
                if let Some(proto) = protocol {
                    write!(f, "network {} {} {}", fam, typ, proto)
                } else {
                    write!(f, "network {} {}", fam, typ)
                }
            }
            Rule::Mount { fstype, target, options } => {
                let mut parts = Vec::new();
                if let Some(fs) = fstype {
                    parts.push(format!("fstype={}", fs));
                }
                if let Some(tgt) = target {
                    parts.push(format!("-> {}", tgt));
                }
                if !options.is_empty() {
                    parts.push(format!("options={}", options.join(",")));
                }
                write!(f, "mount {}", parts.join(" "))
            }
            Rule::Ptrace { permissions } => {
                let perms: Vec<&str> = permissions.iter().map(|p| match p {
                    PtracePerm::Trace => "trace",
                    PtracePerm::Read => "read",
                    PtracePerm::Write => "write",
                    PtracePerm::Attach => "attach",
                    PtracePerm::Detach => "detach",
                }).collect();
                write!(f, "ptrace {}", perms.join(","))
            }
            Rule::Signal { permissions, peer } => {
                let perms: Vec<&str> = permissions.iter().map(|p| match p {
                    SignalPerm::Send => "send",
                    SignalPerm::Receive => "receive",
                }).collect();
                if let Some(p) = peer {
                    write!(f, "signal ({}) peer={}", perms.join(","), p)
                } else {
                    write!(f, "signal ({})", perms.join(","))
                }
            }
            Rule::Dbus { permissions, bus, peer } => {
                let perms: Vec<&str> = permissions.iter().map(|p| match p {
                    DbusPerm::Send => "send",
                    DbusPerm::Receive => "receive",
                    DbusPerm::Acquire => "acquire",
                }).collect();
                let mut parts = vec![format!("({})", perms.join(","))];
                if let Some(b) = bus {
                    parts.push(format!("bus={}", b));
                }
                if let Some(p) = peer {
                    parts.push(format!("peer={}", p));
                }
                write!(f, "dbus {}", parts.join(" "))
            }
            Rule::File { path, permissions } => {
                let perms = Self::format_permissions(permissions);
                write!(f, "{} {}", path, perms)
            }
            Rule::Deny { rule } => {
                write!(f, "deny {}", rule)
            }
            Rule::Audit { rule } => {
                write!(f, "audit {}", rule)
            }
            Rule::Include { profile } => {
                write!(f, "#include <{}>", profile)
            }
            Rule::Variable { name, value } => {
                write!(f, "@{}={}", name, value)
            }
            Rule::Comment(text) => {
                write!(f, "# {}", text)
            }
            Rule::Raw(text) => {
                write!(f, "{}", text)
            }
        }
    }
}

/// Profile builder for fluent construction
pub struct ProfileBuilder {
    profile: Profile,
}

impl ProfileBuilder {
    pub fn new(name: &str, mode: ProfileMode) -> Self {
        Self {
            profile: Profile::new(name, mode),
        }
    }

    pub fn description(mut self, desc: &str) -> Self {
        self.profile.description = desc.to_string();
        self
    }

    pub fn version(mut self, version: &str) -> Self {
        self.profile.version = version.to_string();
        self
    }

    pub fn include(mut self, inc: &str) -> Self {
        self.profile.includes.push(inc.to_string());
        self
    }

    pub fn variable(mut self, name: &str, value: &str) -> Self {
        self.profile.variables.insert(name.to_string(), value.to_string());
        self
    }

    pub fn allow_path(mut self, path: &str, perms: Vec<FilePerm>) -> Self {
        self.profile.rules.push(Rule::Path {
            path: path.to_string(),
            permissions: perms,
            modifiers: Vec::new(),
        });
        self
    }

    pub fn allow_path_with_modifiers(mut self, path: &str, perms: Vec<FilePerm>, mods: Vec<Modifier>) -> Self {
        self.profile.rules.push(Rule::Path {
            path: path.to_string(),
            permissions: perms,
            modifiers: mods,
        });
        self
    }

    pub fn allow_capability(mut self, caps: Vec<String>) -> Self {
        self.profile.rules.push(Rule::Capability { capabilities: caps });
        self
    }

    pub fn allow_network(mut self, family: NetworkFamily, sock_type: SockType) -> Self {
        self.profile.rules.push(Rule::Network {
            family,
            sock_type,
            protocol: None,
        });
        self
    }

    pub fn deny(mut self, rule: Rule) -> Self {
        self.profile.rules.push(Rule::Deny { rule: Box::new(rule) });
        self
    }

    pub fn audit(mut self, rule: Rule) -> Self {
        self.profile.rules.push(Rule::Audit { rule: Box::new(rule) });
        self
    }

    pub fn hat(mut self, name: &str, hat: Profile) -> Self {
        self.profile.hats.insert(name.to_string(), hat);
        self
    }

    pub fn build(self) -> Profile {
        self.profile
    }
}

/// RUSTOS base profile
pub fn rustos_base_profile() -> Profile {
    ProfileBuilder::new("rustos_base", ProfileMode::Enforce)
        .description("Base RUSTOS profile")
        .version("1.0.0")
        .include("tunables/global")
        .variable("RUSTOS_ROOT", "/")
        .variable("RUSTOS_RUN", "/run/rustos")
        .variable("RUSTOS_LOG", "/var/log/rustos")
        .variable("RUSTOS_TMP", "/tmp/rustos")
        .allow_capability(vec![
            "CAP_DAC_OVERRIDE".to_string(),
            "CAP_SETUID".to_string(),
            "CAP_SETGID".to_string(),
            "CAP_SYS_RESOURCE".to_string(),
        ])
        .allow_path("/usr/bin/**", vec![FilePerm::Read, FilePerm::Execute])
        .allow_path("/usr/sbin/**", vec![FilePerm::Read, FilePerm::Execute])
        .allow_path("/lib/**", vec![FilePerm::Read])
        .allow_path("/usr/lib/**", vec![FilePerm::Read])
        .allow_path("/etc/rustos/**", vec![FilePerm::Read])
        .allow_path("@{RUSTOS_RUN}/**", vec![FilePerm::Read, FilePerm::Write, FilePerm::Create])
        .allow_path("@{RUSTOS_LOG}/**", vec![FilePerm::Read, FilePerm::Write, FilePerm::Create, FilePerm::Append])
        .allow_path("@{RUSTOS_TMP}/**", vec![FilePerm::Read, FilePerm::Write, FilePerm::Create])
        .allow_network(NetworkFamily::Inet, SockType::Stream)
        .allow_network(NetworkFamily::Inet, SockType::Dgram)
        .allow_network(NetworkFamily::Unix, SockType::Stream)
        .allow_network(NetworkFamily::Unix, SockType::Dgram)
        .allow_path("/dev/null", vec![FilePerm::Read, FilePerm::Write])
        .allow_path("/dev/zero", vec![FilePerm::Read, FilePerm::Write])
        .allow_path("/dev/random", vec![FilePerm::Read])
        .allow_path("/dev/urandom", vec![FilePerm::Read])
        .allow_path("/dev/tty", vec![FilePerm::Read, FilePerm::Write])
        .build()
}

/// Runit profile
pub fn runit_profile() -> Profile {
    ProfileBuilder::new("runit", ProfileMode::Enforce)
        .description("Runit service supervisor")
        .version("1.0.0")
        .include("tunables/global")
        .include("<rustos_base>")
        .allow_capability(vec![
            "CAP_DAC_OVERRIDE".to_string(),
            "CAP_SYS_ADMIN".to_string(),
            "CAP_SYS_RESOURCE".to_string(),
            "CAP_SYS_TTY_CONFIG".to_string(),
        ])
        .allow_path("/sbin/runit-init", vec![FilePerm::Read, FilePerm::Execute])
        .allow_path("/usr/bin/runsvdir", vec![FilePerm::Read, FilePerm::Execute])
        .allow_path("/usr/bin/runsv", vec![FilePerm::Read, FilePerm::Execute])
        .allow_path("/usr/bin/sv", vec![FilePerm::Read, FilePerm::Execute])
        .allow_path("/usr/bin/svlogd", vec![FilePerm::Read, FilePerm::Execute])
        .allow_path("/etc/service/**", vec![FilePerm::Read])
        .allow_path("/etc/runit/**", vec![FilePerm::Read])
        .allow_path("/run/runit/**", vec![FilePerm::Read, FilePerm::Write, FilePerm::Create])
        .allow_path("/var/log/runit/**", vec![FilePerm::Read, FilePerm::Write, FilePerm::Create, FilePerm::Append])
        .allow_path("/var/service/**", vec![FilePerm::Read, FilePerm::Write, FilePerm::Create])
        .build()
}

/// SSH daemon profile
pub fn sshd_profile() -> Profile {
    ProfileBuilder::new("rustos_sshd", ProfileMode::Enforce)
        .description("OpenSSH daemon")
        .version("1.0.0")
        .include("tunables/global")
        .include("<rustos_base>")
        .allow_capability(vec![
            "CAP_NET_BIND_SERVICE".to_string(),
            "CAP_SETUID".to_string(),
            "CAP_SETGID".to_string(),
            "CAP_DAC_OVERRIDE".to_string(),
        ])
        .allow_path("/usr/sbin/sshd", vec![FilePerm::Read, FilePerm::Execute])
        .allow_path("/etc/ssh/**", vec![FilePerm::Read])
        .allow_path("/var/run/sshd/**", vec![FilePerm::Read, FilePerm::Write, FilePerm::Create])
        .allow_path("/var/log/sshd/**", vec![FilePerm::Read, FilePerm::Write, FilePerm::Create, FilePerm::Append])
        .allow_network(NetworkFamily::Inet, SockType::Stream)
        .allow_network(NetworkFamily::Inet6, SockType::Stream)
        .build()
}

/// All predefined profiles
pub fn all_profiles() -> Vec<Profile> {
    vec![
        rustos_base_profile(),
        runit_profile(),
        sshd_profile(),
    ]
}