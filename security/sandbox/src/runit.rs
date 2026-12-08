//! Runit Integration for Sandbox
//!
//! Provides sandbox configuration for runit services, including
//! landlock, seccomp, and bubblewrap profiles.

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use alloc::format;
use alloc::collections::BTreeMap;
#[cfg(feature = "std")]
use std::path::{Path, PathBuf};
#[cfg(feature = "std")]
use std::process::Command;
#[cfg(feature = "std")]
use std::fs;
use thiserror::Error;

/// Runit sandbox errors
#[derive(Error, Debug)]
pub enum RunitSandboxError {
    #[error("Service not found: {0}")]
    ServiceNotFound(String),
    #[error("Failed to generate sandbox script: {0}")]
    ScriptFailed(String),
    #[error("Sandbox activation failed: {0}")]
    ActivationFailed(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

/// Sandbox types for runit services
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ServiceSandboxType {
    None,
    Landlock,
    Seccomp,
    Bubblewrap,
    Combined,
}

/// Landlock configuration for service
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ServiceLandlockConfig {
    pub enabled: bool,
    pub rules: Vec<super::Rule>,
    pub profile: Option<String>,
}

/// Seccomp configuration for service
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ServiceSeccompConfig {
    pub enabled: bool,
    pub profile: Option<String>,
    pub custom_rules: Vec<super::SeccompRule>,
}

/// Bubblewrap configuration for service
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ServiceBubblewrapConfig {
    pub enabled: bool,
    pub profile: Option<String>,
    pub custom: super::BubblewrapConfig,
}

/// Service sandbox configuration
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ServiceSandboxConfig {
    pub service_name: String,
    pub sandbox_type: ServiceSandboxType,
    pub landlock: ServiceLandlockConfig,
    pub seccomp: ServiceSeccompConfig,
    pub bubblewrap: ServiceBubblewrapConfig,
    pub no_new_privs: bool,
    pub drop_caps: Vec<String>,
    pub keep_caps: Vec<String>,
    pub ambient_caps: Vec<String>,
}

impl ServiceSandboxConfig {
    /// Create new sandbox config for a service
    pub fn new(service_name: &str) -> Self {
        Self {
            service_name: service_name.to_string(),
            sandbox_type: ServiceSandboxType::Combined,
            landlock: ServiceLandlockConfig {
                enabled: true,
                rules: Vec::new(),
                profile: None,
            },
            seccomp: ServiceSeccompConfig {
                enabled: true,
                profile: None,
                custom_rules: Vec::new(),
            },
            bubblewrap: ServiceBubblewrapConfig {
                enabled: true,
                profile: None,
                custom: super::BubblewrapConfig::new(),
            },
            no_new_privs: true,
            drop_caps: Vec::new(),
            keep_caps: Vec::new(),
            ambient_caps: Vec::new(),
        }
    }

    /// Set sandbox type
    pub fn with_type(mut self, sandbox_type: ServiceSandboxType) -> Self {
        self.sandbox_type = sandbox_type;
        self
    }

    /// Enable/disable landlock
    pub fn with_landlock(mut self, enabled: bool, rules: Vec<super::Rule>) -> Self {
        self.landlock.enabled = enabled;
        self.landlock.rules = rules;
        self
    }

    /// Use landlock profile
    pub fn with_landlock_profile(mut self, profile: &str) -> Self {
        self.landlock.profile = Some(profile.to_string());
        self
    }

    /// Enable/disable seccomp
    pub fn with_seccomp(mut self, enabled: bool, profile: Option<&str>) -> Self {
        self.seccomp.enabled = enabled;
        self.seccomp.profile = profile.map(|s| s.to_string());
        self
    }

    /// Add custom seccomp rules
    pub fn with_seccomp_rules(mut self, rules: Vec<super::SeccompRule>) -> Self {
        self.seccomp.custom_rules = rules;
        self
    }

    /// Enable/disable bubblewrap
    pub fn with_bubblewrap(mut self, enabled: bool, profile: Option<&str>) -> Self {
        self.bubblewrap.enabled = enabled;
        self.bubblewrap.profile = profile.map(|s| s.to_string());
        self
    }

    /// Set custom bubblewrap config
    pub fn with_bubblewrap_config(mut self, config: super::BubblewrapConfig) -> Self {
        self.bubblewrap.custom = config;
        self
    }

    /// Set no_new_privs
    pub fn with_no_new_privs(mut self, enabled: bool) -> Self {
        self.no_new_privs = enabled;
        self
    }

    /// Set capabilities to drop
    pub fn with_drop_caps(mut self, caps: Vec<String>) -> Self {
        self.drop_caps = caps;
        self
    }

    /// Set capabilities to keep
    pub fn with_keep_caps(mut self, caps: Vec<String>) -> Self {
        self.keep_caps = caps;
        self
    }

    /// Set ambient capabilities
    pub fn with_ambient_caps(mut self, caps: Vec<String>) -> Self {
        self.ambient_caps = caps;
        self
    }
}

/// Runit service with sandbox configuration
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SandboxedService {
    pub name: String,
    pub description: String,
    pub command: String,
    pub args: Vec<String>,
    pub sandbox: ServiceSandboxConfig,
    pub environment: BTreeMap<String, String>,
    pub working_dir: Option<String>,
    pub user: Option<String>,
    pub group: Option<String>,
}

impl SandboxedService {
    /// Create new sandboxed service
    pub fn new(name: &str, command: &str) -> Self {
        Self {
            name: name.to_string(),
            description: String::new(),
            command: command.to_string(),
            args: Vec::new(),
            sandbox: ServiceSandboxConfig::new(name),
            environment: BTreeMap::new(),
            working_dir: None,
            user: None,
            group: None,
        }
    }

    /// Set description
    pub fn with_description(mut self, desc: &str) -> Self {
        self.description = desc.to_string();
        self
    }

    /// Add argument
    pub fn with_arg(mut self, arg: &str) -> Self {
        self.args.push(arg.to_string());
        self
    }

    /// Set sandbox config
    pub fn with_sandbox(mut self, sandbox: ServiceSandboxConfig) -> Self {
        self.sandbox = sandbox;
        self
    }

    /// Set environment variable
    pub fn with_env(mut self, key: &str, value: &str) -> Self {
        self.environment.insert(key.to_string(), value.to_string());
        self
    }

    /// Set working directory
    pub fn with_working_dir(mut self, dir: &str) -> Self {
        self.working_dir = Some(dir.to_string());
        self
    }

    /// Set user
    pub fn with_user(mut self, user: &str) -> Self {
        self.user = Some(user.to_string());
        self
    }

    /// Set group
    pub fn with_group(mut self, group: &str) -> Self {
        self.group = Some(group.to_string());
        self
    }

    /// Generate run script with sandbox wrapper
    pub fn generate_run_script(&self) -> String {
        let mut script = String::new();
        script.push_str("#!/bin/sh\n");
        script.push_str("# Generated by rustos-sandbox\n");
        script.push_str("# Service: ");
        script.push_str(&self.name);
        script.push_str("\n\n");

        // Environment
        for (key, value) in &self.environment {
            script.push_str(&format!("export {}={}\n", key, value));
        }
        if !self.environment.is_empty() {
            script.push_str("\n");
        }

        // Working directory
        if let Some(dir) = &self.working_dir {
            script.push_str(&format!("cd {}\n\n", dir));
        }

        // User/group
        let mut cmd_prefix = String::new();
        if let Some(user) = &self.user {
            if let Some(group) = &self.group {
                cmd_prefix = format!("exec /usr/bin/chpst -u {}:{} ", user, group);
            } else {
                cmd_prefix = format!("exec /usr/bin/chpst -u {} ", user);
            }
        } else {
            cmd_prefix = "exec ".to_string();
        }

        script.push_str(&cmd_prefix);

        // Build sandbox wrapper command
        let sandbox_cmd = self.build_sandbox_command();
        if !sandbox_cmd.is_empty() {
            script.push_str(&sandbox_cmd);
            script.push_str(" -- ");
        }

        // Actual command
        script.push_str(&self.command);
        for arg in &self.args {
            script.push_str(" ");
            script.push_str(arg);
        }
        script.push_str("\n");

        script
    }

    /// Build sandbox wrapper command
    fn build_sandbox_command(&self) -> String {
        let mut parts = Vec::new();

        // no_new_privs
        if self.sandbox.no_new_privs {
            parts.push("/usr/bin/prctl --no-new-privs".to_string());
        }

        // Capabilities
        if !self.sandbox.drop_caps.is_empty() || !self.sandbox.keep_caps.is_empty() {
            let mut capsh_args = Vec::new();
            capsh_args.push("/usr/bin/capsh".to_string());
            
            if !self.sandbox.keep_caps.is_empty() {
                capsh_args.push("--keep".to_string());
                capsh_args.push(self.sandbox.keep_caps.join(","));
            } else if !self.sandbox.drop_caps.is_empty() {
                capsh_args.push("--drop".to_string());
                capsh_args.push(self.sandbox.drop_caps.join(","));
            } else {
                capsh_args.push("--drop".to_string());
                capsh_args.push("all".to_string());
            }
            
            if !self.sandbox.ambient_caps.is_empty() {
                capsh_args.push("--ambient".to_string());
                capsh_args.push(self.sandbox.ambient_caps.join(","));
            }
            
            parts.push(capsh_args.join(" "));
        }

        // Landlock
        if self.sandbox.landlock.enabled {
            if let Some(profile) = &self.sandbox.landlock.profile {
                parts.push(format!("/usr/bin/landlock-helper --profile {}", profile));
            } else if !self.sandbox.landlock.rules.is_empty() {
                // Generate inline rules
                parts.push("/usr/bin/landlock-helper --rules".to_string());
            }
        }

        // Seccomp
        if self.sandbox.seccomp.enabled {
            if let Some(profile) = &self.sandbox.seccomp.profile {
                parts.push(format!("/usr/bin/seccomp-helper --profile {}", profile));
            } else if !self.sandbox.seccomp.custom_rules.is_empty() {
                parts.push("/usr/bin/seccomp-helper --rules".to_string());
            }
        }

        // Bubblewrap
        if self.sandbox.bubblewrap.enabled {
            if let Some(profile) = &self.sandbox.bubblewrap.profile {
                parts.push(format!("/usr/bin/bwrap --profile {}", profile));
            } else {
                // Build bwrap command from config
                parts.push(self.build_bwrap_command());
            }
        }

        parts.join(" | ")
    }

    /// Build bwrap command from config
    fn build_bwrap_command(&self) -> String {
        let config = &self.sandbox.bubblewrap.custom;
        let mut parts = Vec::new();
        parts.push("/usr/bin/bwrap".to_string());

        // Namespaces
        for ns in &config.namespaces {
            parts.push(format!("--unshare-{}", match ns {
                super::NamespaceType::Mount => "mount",
                super::NamespaceType::Uts => "uts",
                super::NamespaceType::Ipc => "ipc",
                super::NamespaceType::Pid => "pid",
                super::NamespaceType::Net => "net",
                super::NamespaceType::User => "user",
                super::NamespaceType::Cgroup => "cgroup",
                super::NamespaceType::Time => "time",
            }));
        }

        // Mounts
        for (src, dst) in &config.ro_bind {
            parts.push(format!("--ro-bind {} {}", src, dst));
        }
        for (src, dst) in &config.bind {
            parts.push(format!("--bind {} {}", src, dst));
        }
        for (src, dst) in &config.dev_bind {
            parts.push(format!("--dev-bind {} {}", src, dst));
        }
        for target in &config.tmpfs {
            parts.push(format!("--tmpfs {}", target));
        }
        if let Some(proc) = &config.proc {
            parts.push(format!("--proc {}", proc));
        }
        if config.dev {
            parts.push("--dev".to_string());
        }
        if config.dev_fd {
            parts.push("--dev-fd".to_string());
        }
        for (target, link) in &config.symlink {
            parts.push(format!("--symlink {} {}", target, link));
        }
        for (src, dst) in &config.file {
            parts.push(format!("--file {} {}", src, dst));
        }

        // Environment
        for (key, value) in &config.env {
            parts.push(format!("--setenv {} {}", key, value));
        }
        for key in &config.unsetenv {
            parts.push(format!("--unsetenv {}", key));
        }

        // Working directory
        if let Some(dir) = &config.workdir {
            parts.push(format!("--chdir {}", dir));
        }

        // Credentials
        if let Some(uid) = config.uid {
            parts.push(format!("--uid {}", uid));
        }
        if let Some(gid) = config.gid {
            parts.push(format!("--gid {}", gid));
        }
        for gid in &config.groups {
            parts.push(format!("--group {}", gid));
        }

        // Capabilities
        for cap in &config.cap_add {
            parts.push(format!("--cap-add {}", cap));
        }
        for cap in &config.cap_drop {
            parts.push(format!("--cap-drop {}", cap));
        }

        // Other
        if config.no_new_privs {
            parts.push("--no-new-privs".to_string());
        }
        if config.die_with_parent {
            parts.push("--die-with-parent".to_string());
        }
        if config.new_session {
            parts.push("--new-session".to_string());
        }
        if config.clearenv {
            parts.push("--clearenv".to_string());
        }

        parts.join(" ")
    }
}

/// Runit sandbox manager
#[cfg(feature = "std")]
pub struct RunitSandboxManager {
    service_dir: PathBuf,
    services: BTreeMap<String, SandboxedService>,
}

#[cfg(feature = "std")]
impl RunitSandboxManager {
    /// Create new manager
    pub fn new(service_dir: impl AsRef<Path>) -> Self {
        Self {
            service_dir: service_dir.as_ref().to_path_buf(),
            services: BTreeMap::new(),
        }
    }

    /// Register service
    pub fn register(&mut self, service: SandboxedService) {
        self.services.insert(service.name.clone(), service);
    }

    /// Get service
    pub fn get(&self, name: &str) -> Option<&SandboxedService> {
        self.services.get(name)
    }

    /// Install service
    pub fn install_service(&self, name: &str) -> Result<(), RunitSandboxError> {
        let service = self.services.get(name)
            .ok_or_else(|| RunitSandboxError::ServiceNotFound(name.to_string()))?;

        let svc_path = self.service_dir.join(name);
        fs::create_dir_all(&svc_path)?;

        let run_script = service.generate_run_script();
        fs::write(svc_path.join("run"), run_script)?;

        // Make executable
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(svc_path.join("run"))?.permissions();
            perms.set_mode(0o755);
            fs::set_permissions(svc_path.join("run"), perms)?;
        }

        // Create log directory
        let log_path = svc_path.join("log");
        fs::create_dir_all(&log_path)?;
        fs::write(log_path.join("run"), format!("#!/bin/sh\nexec /usr/bin/svlogd -tt /var/log/{}\n", service.name))?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(log_path.join("run"))?.permissions();
            perms.set_mode(0o755);
            fs::set_permissions(log_path.join("run"), perms)?;
        }

        Ok(())
    }

    /// Install all services
    pub fn install_all(&self) -> Result<Vec<String>, RunitSandboxError> {
        let mut installed = Vec::new();
        for name in self.services.keys() {
            self.install_service(name)?;
            installed.push(name.clone());
        }
        Ok(installed)
    }
}

/// Predefined sandboxed services
pub mod services {
    use super::*;

    /// SSH daemon with sandbox
    pub fn sshd() -> SandboxedService {
        SandboxedService::new("sshd", "/usr/sbin/sshd")
            .with_description("OpenSSH daemon")
            .with_args(vec!["-D".to_string(), "-e".to_string()])
            .with_sandbox(
                ServiceSandboxConfig::new("sshd")
                    .with_type(ServiceSandboxType::Combined)
                    .with_landlock(true, super::super::profiles::web_server().rules)
                    .with_seccomp(true, Some("network_server"))
                    .with_bubblewrap(true, Some("network"))
                    .with_no_new_privs(true)
                    .with_keep_caps(vec![
                        "CAP_NET_BIND_SERVICE".to_string(),
                        "CAP_SETUID".to_string(),
                        "CAP_SETGID".to_string(),
                        "CAP_DAC_OVERRIDE".to_string(),
                    ])
            )
            .with_user("root")
            .with_group("root")
    }

    /// Network service with sandbox
    pub fn networkd() -> SandboxedService {
        SandboxedService::new("networkd", "/usr/bin/networkd")
            .with_description("Network manager")
            .with_sandbox(
                ServiceSandboxConfig::new("networkd")
                    .with_type(ServiceSandboxType::Combined)
                    .with_landlock(true, super::super::profiles::minimal_fs().rules)
                    .with_seccomp(true, Some("network_server"))
                    .with_bubblewrap(true, Some("network"))
                    .with_no_new_privs(true)
                    .with_keep_caps(vec![
                        "CAP_NET_ADMIN".to_string(),
                        "CAP_NET_RAW".to_string(),
                        "CAP_NET_BIND_SERVICE".to_string(),
                        "CAP_SYS_ADMIN".to_string(),
                    ])
            )
            .with_user("networkd")
            .with_group("networkd")
    }

    /// DNS resolver with sandbox
    pub fn dns() -> SandboxedService {
        SandboxedService::new("dns", "/usr/bin/resolved")
            .with_description("DNS resolver")
            .with_sandbox(
                ServiceSandboxConfig::new("dns")
                    .with_type(ServiceSandboxType::Combined)
                    .with_landlock(true, super::super::profiles::minimal_fs().rules)
                    .with_seccomp(true, Some("network_client"))
                    .with_bubblewrap(true, Some("network"))
                    .with_no_new_privs(true)
                    .with_keep_caps(vec![
                        "CAP_NET_BIND_SERVICE".to_string(),
                        "CAP_NET_RAW".to_string(),
                    ])
            )
            .with_user("systemd-resolve")
            .with_group("systemd-resolve")
    }

    /// NTP daemon with sandbox
    pub fn ntpd() -> SandboxedService {
        SandboxedService::new("ntpd", "/usr/sbin/chronyd")
            .with_description("NTP daemon")
            .with_args(vec!["-F".to_string(), "1".to_string()])
            .with_sandbox(
                ServiceSandboxConfig::new("ntpd")
                    .with_type(ServiceSandboxType::Combined)
                    .with_landlock(true, super::super::profiles::minimal_fs().rules)
                    .with_seccomp(true, Some("network_client"))
                    .with_bubblewrap(true, Some("network"))
                    .with_no_new_privs(true)
                    .with_keep_caps(vec![
                        "CAP_NET_BIND_SERVICE".to_string(),
                        "CAP_SYS_TIME".to_string(),
                    ])
            )
            .with_user("chrony")
            .with_group("chrony")
    }

    /// Audit daemon with sandbox
    pub fn auditd() -> SandboxedService {
        SandboxedService::new("auditd", "/sbin/auditd")
            .with_description("Linux audit daemon")
            .with_args(vec!["-f".to_string()])
            .with_sandbox(
                ServiceSandboxConfig::new("auditd")
                    .with_type(ServiceSandboxType::Combined)
                    .with_landlock(true, super::super::profiles::minimal_fs().rules)
                    .with_seccomp(true, Some("audit_daemon"))
                    .with_bubblewrap(true, Some("full"))
                    .with_no_new_privs(false)
                    .with_keep_caps(vec![
                        "CAP_AUDIT_WRITE".to_string(),
                        "CAP_AUDIT_CONTROL".to_string(),
                        "CAP_AUDIT_READ".to_string(),
                        "CAP_SYS_ADMIN".to_string(),
                    ])
            )
            .with_user("root")
            .with_group("root")
    }

    /// All predefined sandboxed services
    pub fn all() -> Vec<SandboxedService> {
        vec![
            sshd(),
            networkd(),
            dns(),
            ntpd(),
            auditd(),
        ]
    }
}

/// Helper to generate sandbox wrapper script
pub fn generate_sandbox_wrapper(
    service_name: &str,
    sandbox_config: &ServiceSandboxConfig,
    command: &str,
    args: &[&str],
) -> String {
    let mut script = String::new();
    script.push_str("#!/bin/sh\n");
    script.push_str("# Sandbox wrapper for ");
    script.push_str(service_name);
    script.push_str("\n\n");

    // no_new_privs
    if sandbox_config.no_new_privs {
        script.push_str("exec /usr/bin/prctl --no-new-privs\n");
    }

    // Capabilities
    if !sandbox_config.drop_caps.is_empty() || !sandbox_config.keep_caps.is_empty() {
        script.push_str("/usr/bin/capsh ");
        if !sandbox_config.keep_caps.is_empty() {
            script.push_str("--keep ");
            script.push_str(&sandbox_config.keep_caps.join(","));
        } else {
            script.push_str("--drop ");
            script.push_str(&sandbox_config.drop_caps.join(","));
        }
        if !sandbox_config.ambient_caps.is_empty() {
            script.push_str(" --ambient ");
            script.push_str(&sandbox_config.ambient_caps.join(","));
        }
        script.push_str(" -- ");
    }

    // Landlock
    if sandbox_config.landlock.enabled {
        if let Some(profile) = &sandbox_config.landlock.profile {
            script.push_str("/usr/bin/landlock-helper --profile ");
            script.push_str(profile);
            script.push_str(" -- ");
        }
    }

    // Seccomp
    if sandbox_config.seccomp.enabled {
        if let Some(profile) = &sandbox_config.seccomp.profile {
            script.push_str("/usr/bin/seccomp-helper --profile ");
            script.push_str(profile);
            script.push_str(" -- ");
        }
    }

    // Bubblewrap
    if sandbox_config.bubblewrap.enabled {
        if let Some(profile) = &sandbox_config.bubblewrap.profile {
            script.push_str("/usr/bin/bwrap --profile ");
            script.push_str(profile);
            script.push_str(" -- ");
        }
    }

    // Command
    script.push_str(command);
    for arg in args {
        script.push_str(" ");
        script.push_str(arg);
    }
    script.push_str("\n");

    script
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_service_sandbox_config() {
        let config = ServiceSandboxConfig::new("test")
            .with_type(ServiceSandboxType::Combined)
            .with_landlock(true, vec![])
            .with_seccomp(true, Some("minimal"))
            .with_bubblewrap(true, Some("minimal"))
            .with_no_new_privs(true)
            .with_keep_caps(vec!["CAP_NET_BIND_SERVICE".to_string()]);

        assert_eq!(config.sandbox_type, ServiceSandboxType::Combined);
        assert!(config.landlock.enabled);
        assert!(config.seccomp.enabled);
        assert!(config.bubblewrap.enabled);
        assert!(config.no_new_privs);
        assert_eq!(config.keep_caps.len(), 1);
    }

    #[test]
    fn test_sandboxed_service() {
        let service = SandboxedService::new("test", "/usr/bin/test")
            .with_sandbox(ServiceSandboxConfig::new("test"))
            .with_user("testuser")
            .with_group("testgroup");

        let script = service.generate_run_script();
        assert!(script.contains("chpst"));
        assert!(script.contains("testuser"));
        assert!(script.contains("testgroup"));
        assert!(script.contains("/usr/bin/test"));
    }

    #[test]
    fn test_predefined_services() {
        let services = services::all();
        assert_eq!(services.len(), 5);
        
        for svc in &services {
            assert!(!svc.name.is_empty());
            assert!(!svc.command.is_empty());
            assert!(svc.sandbox.sandbox_type != ServiceSandboxType::None);
        }
    }

    #[test]
    fn test_generate_wrapper() {
        let config = ServiceSandboxConfig::new("test")
            .with_no_new_privs(true)
            .with_keep_caps(vec!["CAP_NET_BIND_SERVICE".to_string()]);

        let wrapper = generate_sandbox_wrapper("test", &config, "/usr/bin/test", &["-d"]);
        assert!(wrapper.contains("prctl --no-new-privs"));
        assert!(wrapper.contains("capsh"));
        assert!(wrapper.contains("CAP_NET_BIND_SERVICE"));
        assert!(wrapper.contains("/usr/bin/test"));
        assert!(wrapper.contains("-d"));
    }
}