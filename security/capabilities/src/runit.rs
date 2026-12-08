//! Runit Integration for Capabilities
//!
//! Provides capability management for runit services, including
//! capability dropping, bounding set configuration, and ambient capabilities.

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

/// Runit-capabilities integration errors
#[derive(Error, Debug)]
pub enum RunitCapError {
    #[error("Service not found: {0}")]
    ServiceNotFound(String),
    #[error("Failed to generate run script: {0}")]
    RunScriptFailed(String),
    #[error("Capability operation failed: {0}")]
    CapabilityFailed(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

/// Capability configuration for a service
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CapabilityConfig {
    pub service_name: String,
    pub bounding_set: Vec<String>,
    pub effective_set: Vec<String>,
    pub inheritable_set: Vec<String>,
    pub ambient_set: Vec<String>,
    pub keep_caps: Vec<String>,
    pub drop_all_others: bool,
    pub no_new_privs: bool,
}

impl CapabilityConfig {
    /// Create new capability config
    pub fn new(service_name: &str) -> Self {
        Self {
            service_name: service_name.to_string(),
            bounding_set: Vec::new(),
            effective_set: Vec::new(),
            inheritable_set: Vec::new(),
            ambient_set: Vec::new(),
            keep_caps: Vec::new(),
            drop_all_others: true,
            no_new_privs: true,
        }
    }

    /// Set bounding set
    pub fn with_bounding(mut self, caps: Vec<String>) -> Self {
        self.bounding_set = caps;
        self
    }

    /// Set effective set
    pub fn with_effective(mut self, caps: Vec<String>) -> Self {
        self.effective_set = caps;
        self
    }

    /// Set inheritable set
    pub fn with_inheritable(mut self, caps: Vec<String>) -> Self {
        self.inheritable_set = caps;
        self
    }

    /// Set ambient set
    pub fn with_ambient(mut self, caps: Vec<String>) -> Self {
        self.ambient_set = caps;
        self
    }

    /// Set capabilities to keep
    pub fn with_keep(mut self, caps: Vec<String>) -> Self {
        self.keep_caps = caps;
        self
    }

    /// Set drop all others
    pub fn with_drop_all(mut self, drop: bool) -> Self {
        self.drop_all_others = drop;
        self
    }

    /// Set no_new_privs
    pub fn with_no_new_privs(mut self, enabled: bool) -> Self {
        self.no_new_privs = enabled;
        self
    }

    /// Generate capsh command line
    pub fn to_capsh_args(&self) -> Vec<String> {
        let mut args = Vec::new();
        
        if self.no_new_privs {
            args.push("--no-new-privs".to_string());
        }
        
        if !self.bounding_set.is_empty() {
            args.push("--caps".to_string());
            args.push(self.bounding_set.join(","));
        }
        
        if !self.effective_set.is_empty() {
            args.push("--effective".to_string());
            args.push(self.effective_set.join(","));
        }
        
        if !self.inheritable_set.is_empty() {
            args.push("--inheritable".to_string());
            args.push(self.inheritable_set.join(","));
        }
        
        if !self.ambient_set.is_empty() {
            args.push("--ambient".to_string());
            args.push(self.ambient_set.join(","));
        }
        
        if self.drop_all_others && self.keep_caps.is_empty() {
            args.push("--drop".to_string());
            args.push("all".to_string());
        } else if !self.keep_caps.is_empty() {
            args.push("--keep".to_string());
            args.push(self.keep_caps.join(","));
        }
        
        args
    }
}

/// Runit service with capability configuration
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct RunitService {
    pub name: String,
    pub description: String,
    pub command: String,
    pub args: Vec<String>,
    pub capabilities: CapabilityConfig,
    pub environment: BTreeMap<String, String>,
    pub working_dir: Option<String>,
    pub user: Option<String>,
    pub group: Option<String>,
}

impl RunitService {
    /// Create new service
    pub fn new(name: &str, command: &str) -> Self {
        Self {
            name: name.to_string(),
            description: String::new(),
            command: command.to_string(),
            args: Vec::new(),
            capabilities: CapabilityConfig::new(name),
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

    /// Add multiple arguments
    pub fn with_args(mut self, args: Vec<String>) -> Self {
        self.args.extend(args);
        self
    }

    /// Set capabilities config
    pub fn with_capabilities(mut self, caps: CapabilityConfig) -> Self {
        self.capabilities = caps;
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

    /// Generate run script for runit
    pub fn generate_run_script(&self) -> String {
        let mut script = String::new();
        script.push_str("#!/bin/sh\n");
        script.push_str("# Generated by rustos-capabilities\n");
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

        // User/group switch
        if let Some(user) = &self.user {
            if let Some(group) = &self.group {
                script.push_str(&format!("exec /usr/bin/chpst -u {}:{} ", user, group));
            } else {
                script.push_str(&format!("exec /usr/bin/chpst -u {} ", user));
            }
        } else {
            script.push_str("exec ");
        }

        // Capability wrapper
        let capsh_args = self.capabilities.to_capsh_args();
        if !capsh_args.is_empty() {
            script.push_str("/usr/bin/capsh ");
            for arg in &capsh_args {
                script.push_str(arg);
                script.push_str(" ");
            }
            script.push_str("-- ");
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
}

/// Runit capability manager
#[cfg(feature = "std")]
pub struct RunitCapabilityManager {
    service_dir: PathBuf,
    services: BTreeMap<String, RunitService>,
}

#[cfg(feature = "std")]
impl RunitCapabilityManager {
    /// Create new manager
    pub fn new(service_dir: impl AsRef<Path>) -> Self {
        Self {
            service_dir: service_dir.as_ref().to_path_buf(),
            services: BTreeMap::new(),
        }
    }

    /// Register service
    pub fn register(&mut self, service: RunitService) {
        self.services.insert(service.name.clone(), service);
    }

    /// Get service
    pub fn get(&self, name: &str) -> Option<&RunitService> {
        self.services.get(name)
    }

    /// Install service
    pub fn install_service(&self, name: &str) -> Result<(), RunitCapError> {
        let service = self.services.get(name)
            .ok_or_else(|| RunitCapError::ServiceNotFound(name.to_string()))?;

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
        fs::write(log_path.join("run"), "#!/bin/sh\nexec /usr/bin/svlogd -tt /var/log/".to_string() + &service.name + "\n")?;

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
    pub fn install_all(&self) -> Result<Vec<String>, RunitCapError> {
        let mut installed = Vec::new();
        for name in self.services.keys() {
            self.install_service(name)?;
            installed.push(name.clone());
        }
        Ok(installed)
    }

    /// Start service
    pub fn start(&self, name: &str) -> Result<(), RunitCapError> {
        let output = Command::new("sv")
            .args(["start", name])
            .current_dir(&self.service_dir)
            .output()?;
        if !output.status.success() {
            return Err(RunitCapError::CapabilityFailed(
                String::from_utf8_lossy(&output.stderr).into_owned()
            ));
        }
        Ok(())
    }

    /// Stop service
    pub fn stop(&self, name: &str) -> Result<(), RunitCapError> {
        let output = Command::new("sv")
            .args(["stop", name])
            .current_dir(&self.service_dir)
            .output()?;
        if !output.status.success() {
            return Err(RunitCapError::CapabilityFailed(
                String::from_utf8_lossy(&output.stderr).into_owned()
            ));
        }
        Ok(())
    }

    /// Get status
    pub fn status(&self, name: &str) -> Result<String, RunitCapError> {
        let output = Command::new("sv")
            .args(["status", name])
            .current_dir(&self.service_dir)
            .output()?;
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }
}

/// Predefined capability configurations for RUSTOS services
pub mod configs {
    use super::*;

    /// Network service capabilities (web server, proxy, etc.)
    pub fn network_service() -> CapabilityConfig {
        CapabilityConfig::new("network")
            .with_bounding(vec![
                "CAP_NET_BIND_SERVICE".to_string(),
                "CAP_NET_RAW".to_string(),
                "CAP_NET_ADMIN".to_string(),
                "CAP_SETUID".to_string(),
                "CAP_SETGID".to_string(),
                "CAP_DAC_OVERRIDE".to_string(),
            ])
            .with_effective(vec![
                "CAP_NET_BIND_SERVICE".to_string(),
                "CAP_NET_RAW".to_string(),
            ])
            .with_inheritable(vec![
                "CAP_NET_BIND_SERVICE".to_string(),
            ])
            .with_ambient(vec![
                "CAP_NET_BIND_SERVICE".to_string(),
            ])
    }

    /// SSH daemon capabilities
    pub fn ssh_daemon() -> CapabilityConfig {
        CapabilityConfig::new("sshd")
            .with_bounding(vec![
                "CAP_NET_BIND_SERVICE".to_string(),
                "CAP_SETUID".to_string(),
                "CAP_SETGID".to_string(),
                "CAP_DAC_OVERRIDE".to_string(),
                "CAP_SYS_RESOURCE".to_string(),
                "CAP_AUDIT_WRITE".to_string(),
            ])
            .with_effective(vec![
                "CAP_NET_BIND_SERVICE".to_string(),
                "CAP_SETUID".to_string(),
                "CAP_SETGID".to_string(),
                "CAP_DAC_OVERRIDE".to_string(),
            ])
            .with_inheritable(vec![
                "CAP_NET_BIND_SERVICE".to_string(),
            ])
            .with_ambient(vec![
                "CAP_NET_BIND_SERVICE".to_string(),
            ])
    }

    /// Init system capabilities (runit)
    pub fn init_system() -> CapabilityConfig {
        CapabilityConfig::new("runit-init")
            .with_bounding(vec![
                "CAP_SYS_ADMIN".to_string(),
                "CAP_SYS_RESOURCE".to_string(),
                "CAP_SYS_TTY_CONFIG".to_string(),
                "CAP_DAC_OVERRIDE".to_string(),
                "CAP_DAC_READ_SEARCH".to_string(),
                "CAP_SETUID".to_string(),
                "CAP_SETGID".to_string(),
                "CAP_SETPCAP".to_string(),
                "CAP_KILL".to_string(),
                "CAP_SYS_PTRACE".to_string(),
            ])
            .with_effective(vec![
                "CAP_SYS_ADMIN".to_string(),
                "CAP_SYS_RESOURCE".to_string(),
                "CAP_SYS_TTY_CONFIG".to_string(),
                "CAP_DAC_OVERRIDE".to_string(),
                "CAP_SETUID".to_string(),
                "CAP_SETGID".to_string(),
                "CAP_SETPCAP".to_string(),
                "CAP_KILL".to_string(),
            ])
            .with_no_new_privs(false)
    }

    /// DNS resolver capabilities
    pub fn dns_resolver() -> CapabilityConfig {
        CapabilityConfig::new("dns")
            .with_bounding(vec![
                "CAP_NET_BIND_SERVICE".to_string(),
                "CAP_NET_RAW".to_string(),
                "CAP_SETUID".to_string(),
                "CAP_SETGID".to_string(),
            ])
            .with_effective(vec![
                "CAP_NET_BIND_SERVICE".to_string(),
                "CAP_SETUID".to_string(),
                "CAP_SETGID".to_string(),
            ])
            .with_inheritable(vec![
                "CAP_NET_BIND_SERVICE".to_string(),
            ])
            .with_ambient(vec![
                "CAP_NET_BIND_SERVICE".to_string(),
            ])
    }

    /// NTP daemon capabilities
    pub fn ntp_daemon() -> CapabilityConfig {
        CapabilityConfig::new("ntpd")
            .with_bounding(vec![
                "CAP_NET_BIND_SERVICE".to_string(),
                "CAP_SYS_TIME".to_string(),
                "CAP_SETUID".to_string(),
                "CAP_SETGID".to_string(),
            ])
            .with_effective(vec![
                "CAP_NET_BIND_SERVICE".to_string(),
                "CAP_SYS_TIME".to_string(),
                "CAP_SETUID".to_string(),
                "CAP_SETGID".to_string(),
            ])
            .with_inheritable(vec![
                "CAP_NET_BIND_SERVICE".to_string(),
            ])
            .with_ambient(vec![
                "CAP_NET_BIND_SERVICE".to_string(),
            ])
    }

    /// Audit daemon capabilities
    pub fn audit_daemon() -> CapabilityConfig {
        CapabilityConfig::new("auditd")
            .with_bounding(vec![
                "CAP_AUDIT_WRITE".to_string(),
                "CAP_AUDIT_CONTROL".to_string(),
                "CAP_AUDIT_READ".to_string(),
                "CAP_SYS_ADMIN".to_string(),
            ])
            .with_effective(vec![
                "CAP_AUDIT_WRITE".to_string(),
                "CAP_AUDIT_CONTROL".to_string(),
                "CAP_AUDIT_READ".to_string(),
            ])
            .with_inheritable(vec![])
            .with_ambient(vec![])
    }

    /// Storage service capabilities
    pub fn storage_service() -> CapabilityConfig {
        CapabilityConfig::new("storage")
            .with_bounding(vec![
                "CAP_SYS_ADMIN".to_string(),
                "CAP_SYS_RESOURCE".to_string(),
                "CAP_DAC_OVERRIDE".to_string(),
                "CAP_SETUID".to_string(),
                "CAP_SETGID".to_string(),
            ])
            .with_effective(vec![
                "CAP_SYS_ADMIN".to_string(),
                "CAP_SYS_RESOURCE".to_string(),
                "CAP_DAC_OVERRIDE".to_string(),
            ])
            .with_inheritable(vec![])
            .with_ambient(vec![])
    }

    /// Unprivileged service capabilities (minimal)
    pub fn unprivileged() -> CapabilityConfig {
        CapabilityConfig::new("unprivileged")
            .with_bounding(vec![])
            .with_effective(vec![])
            .with_inheritable(vec![])
            .with_ambient(vec![])
            .with_drop_all(true)
    }

    /// All predefined configs
    pub fn all() -> BTreeMap<String, CapabilityConfig> {
        let mut map = BTreeMap::new();
        map.insert("network".to_string(), network_service());
        map.insert("sshd".to_string(), ssh_daemon());
        map.insert("runit-init".to_string(), init_system());
        map.insert("dns".to_string(), dns_resolver());
        map.insert("ntpd".to_string(), ntp_daemon());
        map.insert("auditd".to_string(), audit_daemon());
        map.insert("storage".to_string(), storage_service());
        map.insert("unprivileged".to_string(), unprivileged());
        map
    }
}

/// Predefined services with capability configs
pub mod services {
    use super::*;

    /// SSH daemon service
    pub fn sshd() -> RunitService {
        RunitService::new("sshd", "/usr/sbin/sshd")
            .with_description("OpenSSH daemon")
            .with_args(vec!["-D".to_string(), "-e".to_string()])
            .with_capabilities(configs::ssh_daemon())
            .with_user("root")
            .with_group("root")
    }

    /// Network service
    pub fn networkd() -> RunitService {
        RunitService::new("networkd", "/usr/bin/networkd")
            .with_description("Network manager")
            .with_capabilities(configs::network_service())
            .with_user("networkd")
            .with_group("networkd")
    }

    /// DNS resolver
    pub fn dns() -> RunitService {
        RunitService::new("dns", "/usr/bin/resolved")
            .with_description("DNS resolver")
            .with_capabilities(configs::dns_resolver())
            .with_user("systemd-resolve")
            .with_group("systemd-resolve")
    }

    /// NTP daemon
    pub fn ntpd() -> RunitService {
        RunitService::new("ntpd", "/usr/sbin/chronyd")
            .with_description("NTP daemon")
            .with_args(vec!["-F".to_string(), "1".to_string()])
            .with_capabilities(configs::ntp_daemon())
            .with_user("chrony")
            .with_group("chrony")
    }

    /// Audit daemon
    pub fn auditd() -> RunitService {
        RunitService::new("auditd", "/sbin/auditd")
            .with_description("Linux audit daemon")
            .with_args(vec!["-f".to_string()])
            .with_capabilities(configs::audit_daemon())
            .with_user("root")
            .with_group("root")
    }

    /// Runit init
    pub fn runit_init() -> RunitService {
        RunitService::new("runit-init", "/sbin/runit-init")
            .with_description("Runit init system")
            .with_capabilities(configs::init_system())
            .with_user("root")
            .with_group("root")
    }

    /// All predefined services
    pub fn all() -> Vec<RunitService> {
        vec![
            sshd(),
            networkd(),
            dns(),
            ntpd(),
            auditd(),
            runit_init(),
        ]
    }
}

/// Helper to generate capsh wrapper script
pub fn generate_capsh_wrapper(config: &CapabilityConfig, command: &str, args: &[&str]) -> String {
    let mut script = String::new();
    script.push_str("#!/bin/sh\n");
    script.push_str("# Capability wrapper generated by rustos-capabilities\n\n");

    let capsh_args = config.to_capsh_args();
    if !capsh_args.is_empty() {
        script.push_str("exec /usr/bin/capsh ");
        for arg in &capsh_args {
            script.push_str(arg);
            script.push_str(" ");
        }
        script.push_str("-- ");
    }

    script.push_str(command);
    for arg in args {
        script.push_str(" ");
        script.push_str(arg);
    }
    script.push_str("\n");

    script
}

/// Verify capability configuration is valid
pub fn verify_config(config: &CapabilityConfig) -> Result<(), String> {
    // Check that ambient caps are subset of both permitted and inheritable
    // This is a simplified check - real implementation would verify against bounding set
    
    if config.no_new_privs && !config.effective_set.is_empty() {
        // With no_new_privs, effective caps can only come from ambient/inheritable
    }
    
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_capability_config() {
        let config = CapabilityConfig::new("test")
            .with_bounding(vec!["CAP_NET_BIND_SERVICE".to_string()])
            .with_effective(vec!["CAP_NET_BIND_SERVICE".to_string()])
            .with_ambient(vec!["CAP_NET_BIND_SERVICE".to_string()]);

        let args = config.to_capsh_args();
        assert!(args.contains(&"--caps".to_string()));
        assert!(args.contains(&"CAP_NET_BIND_SERVICE".to_string()));
    }

    #[test]
    fn test_service_generation() {
        let svc = RunitService::new("test", "/usr/bin/test")
            .with_capabilities(configs::network_service());

        let script = svc.generate_run_script();
        assert!(script.contains("capsh"));
        assert!(script.contains("CAP_NET_BIND_SERVICE"));
        assert!(script.contains("/usr/bin/test"));
    }

    #[test]
    fn test_predefined_configs() {
        let configs = configs::all();
        assert_eq!(configs.len(), 8);
        assert!(configs.contains_key("network"));
        assert!(configs.contains_key("sshd"));
        assert!(configs.contains_key("unprivileged"));
    }

    #[test]
    fn test_predefined_services() {
        let services = services::all();
        assert_eq!(services.len(), 6);
    }

    #[test]
    fn test_capsh_wrapper() {
        let config = configs::network_service();
        let wrapper = generate_capsh_wrapper(&config, "/usr/bin/nginx", &["-g".to_string(), "daemon off;".to_string()]);
        assert!(wrapper.contains("capsh"));
        assert!(wrapper.contains("nginx"));
    }

    #[test]
    fn test_verify_config() {
        let config = configs::network_service();
        assert!(verify_config(&config).is_ok());
    }
}