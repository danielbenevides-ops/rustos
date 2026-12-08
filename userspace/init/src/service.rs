//! Service definition and management

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use tracing::{info, warn, error};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Service {
    pub name: String,
    pub description: String,
    pub service_type: ServiceType,
    pub command: String,
    pub args: Vec<String>,
    pub environment: HashMap<String, String>,
    pub working_directory: Option<PathBuf>,
    pub user: Option<String>,
    pub group: Option<String>,
    pub dependencies: Vec<String>,
    pub runlevels: Vec<String>,
    pub priority: i32,
    pub restart: RestartPolicy,
    pub restart_delay: Duration,
    pub timeout_start: Duration,
    pub timeout_stop: Duration,
    pub stdin: StdioType,
    pub stdout: StdioType,
    pub stderr: StdioType,
    pub capabilities: Vec<String>,
    pub no_new_privileges: bool,
    pub private_tmp: bool,
    pub protect_system: bool,
    pub protect_home: bool,
    pub read_write_paths: Vec<PathBuf>,
    pub read_only_paths: Vec<PathBuf>,
    pub inaccessible_paths: Vec<PathBuf>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ServiceType {
    Simple,
    Forking,
    Oneshot,
    Dbus,
    Notify,
    Idle,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RestartPolicy {
    No,
    Always,
    OnFailure,
    OnAbnormal,
    OnWatchdog,
    OnAbort,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum StdioType {
    Inherit,
    Null,
    Journal,
    Syslog,
    Socket,
    File,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceState {
    pub pid: Option<u32>,
    pub status: ServiceStatus,
    pub start_time: Option<std::time::SystemTime>,
    pub restart_count: u32,
    pub last_restart: Option<std::time::SystemTime>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ServiceStatus {
    Inactive,
    Activating,
    Active,
    Deactivating,
    Failed,
    Reloading,
}

impl Service {
    pub fn load(path: &Path) -> Result<Self> {
        let content = std::fs::read_to_string(path)
            .with_context(|| format!("Failed to read service file: {}", path.display()))?;
        
        let mut service: Service = toml::from_str(&content)
            .with_context(|| format!("Failed to parse service file: {}", path.display()))?;
        
        // Set defaults
        if service.service_type == ServiceType::Simple {
            // Default
        }
        if service.restart == RestartPolicy::No {
            // Default
        }
        if service.restart_delay.is_zero() {
            service.restart_delay = Duration::from_secs(5);
        }
        if service.timeout_start.is_zero() {
            service.timeout_start = Duration::from_secs(90);
        }
        if service.timeout_stop.is_zero() {
            service.timeout_stop = Duration::from_secs(90);
        }
        
        Ok(service)
    }
    
    pub fn save(&self, path: &Path) -> Result<()> {
        let content = toml::to_string_pretty(self)?;
        std::fs::write(path, content)?;
        Ok(())
    }
    
    pub fn create_simple(name: &str, command: &str) -> Self {
        Self {
            name: name.to_string(),
            description: String::new(),
            service_type: ServiceType::Simple,
            command: command.to_string(),
            args: Vec::new(),
            environment: HashMap::new(),
            working_directory: None,
            user: None,
            group: None,
            dependencies: Vec::new(),
            runlevels: vec!["default".to_string()],
            priority: 50,
            restart: RestartPolicy::No,
            restart_delay: Duration::from_secs(5),
            timeout_start: Duration::from_secs(90),
            timeout_stop: Duration::from_secs(90),
            stdin: StdioType::Null,
            stdout: StdioType::Journal,
            stderr: StdioType::Journal,
            capabilities: Vec::new(),
            no_new_privileges: true,
            private_tmp: true,
            protect_system: true,
            protect_home: true,
            read_write_paths: Vec::new(),
            read_only_paths: Vec::new(),
            inaccessible_paths: Vec::new(),
        }
    }
    
    pub fn to_command(&self) -> Command {
        let mut cmd = Command::new(&self.command);
        cmd.args(&self.args);
        
        if let Some(dir) = &self.working_directory {
            cmd.current_dir(dir);
        }
        
        for (k, v) in &self.environment {
            cmd.env(k, v);
        }
        
        // Set stdio
        cmd.stdin(self.stdio_type_to_stdio(self.stdin));
        cmd.stdout(self.stdio_type_to_stdio(self.stdout));
        cmd.stderr(self.stdio_type_to_stdio(self.stderr));
        
        cmd
    }
    
    fn stdio_type_to_stdio(&self, stdio_type: StdioType) -> Stdio {
        match stdio_type {
            StdioType::Inherit => Stdio::inherit(),
            StdioType::Null => Stdio::null(),
            StdioType::Journal => Stdio::piped(), // Would connect to journald
            StdioType::Syslog => Stdio::piped(),  // Would connect to syslog
            StdioType::Socket => Stdio::piped(),  // Socket activation
            StdioType::File => Stdio::piped(),    // Would open log file
        }
    }
}

impl Default for ServiceState {
    fn default() -> Self {
        Self {
            pid: None,
            status: ServiceStatus::Inactive,
            start_time: None,
            restart_count: 0,
            last_restart: None,
        }
    }
}