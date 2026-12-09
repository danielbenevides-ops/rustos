//! Service definition and management

use std::path::{Path, PathBuf};
use std::collections::HashMap;
use std::time::Duration;
use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};
use uuid::Uuid;
use crate::error::{Error, Result, ConfigError, DependencyError};
use crate::ControlCommand;

/// Service state
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum ServiceState {
    /// Service is down/stopped
    Down = 0,
    /// Service is starting
    Starting = 1,
    /// Service is running
    Running = 2,
    /// Service is stopping
    Stopping = 3,
    /// Service failed to start
    Failed = 4,
    /// Service is paused (STOP signal sent)
    Paused = 5,
    /// Service is being restarted
    Restarting = 6,
    /// Service health check in progress
    HealthChecking = 7,
}

impl fmt::Display for ServiceState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ServiceState::Down => write!(f, "down"),
            ServiceState::Starting => write!(f, "starting"),
            ServiceState::Running => write!(f, "running"),
            ServiceState::Stopping => write!(f, "stopping"),
            ServiceState::Failed => write!(f, "failed"),
            ServiceState::Paused => write!(f, "paused"),
            ServiceState::Restarting => write!(f, "restarting"),
            ServiceState::HealthChecking => write!(f, "health-checking"),
        }
    }
}

impl ServiceState {
    /// Check if the service is in an active state
    pub fn is_active(self) -> bool {
        matches!(self, ServiceState::Starting | ServiceState::Running | ServiceState::HealthChecking)
    }

    /// Check if the service is in a terminal state
    pub fn is_terminal(self) -> bool {
        matches!(self, ServiceState::Down | ServiceState::Failed)
    }

    /// Check if transition to new state is valid
    pub fn can_transition(self, new_state: ServiceState) -> bool {
        use ServiceState::*;
        match (self, new_state) {
            (Down, Starting) | (Down, Failed) => true,
            (Starting, Running) | (Starting, Failed) | (Starting, Down) => true,
            (Running, Stopping) | (Running, Restarting) | (Running, Paused) | (Running, HealthChecking) | (Running, Failed) => true,
            (Stopping, Down) | (Stopping, Failed) => true,
            (Paused, Running) | (Paused, Stopping) => true,
            (Restarting, Starting) | (Restarting, Failed) => true,
            (Failed, Starting) | (Failed, Down) => true,
            (HealthChecking, Running) | (HealthChecking, Failed) | (HealthChecking, Stopping) => true,
            _ => false,
        }
    }
}

use std::fmt;

/// Service type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ServiceType {
    /// Long-running daemon service
    Longrun,
    /// One-shot service (runs once)
    Oneshot,
    /// Bundle of services
    Bundle,
    /// Socket-activated service
    Socket,
    /// Timer-triggered service
    Timer,
    /// Template service (instantiated with @)
    Template,
}

impl fmt::Display for ServiceType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ServiceType::Longrun => write!(f, "longrun"),
            ServiceType::Oneshot => write!(f, "oneshot"),
            ServiceType::Bundle => write!(f, "bundle"),
            ServiceType::Socket => write!(f, "socket"),
            ServiceType::Timer => write!(f, "timer"),
            ServiceType::Template => write!(f, "template"),
        }
    }
}

/// Run script configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunScript {
    /// Command to execute
    pub command: String,
    /// Arguments
    #[serde(default)]
    pub args: Vec<String>,
    /// Working directory
    #[serde(default)]
    pub working_dir: Option<PathBuf>,
    /// Environment variables
    #[serde(default)]
    pub env: HashMap<String, String>,
    /// User to run as
    #[serde(default)]
    pub user: Option<String>,
    /// Group to run as
    #[serde(default)]
    pub group: Option<String>,
    /// Supplementary groups
    #[serde(default)]
    pub supplementary_groups: Vec<String>,
    /// Umask
    #[serde(default)]
    pub umask: Option<u32>,
    /// Nice value
    #[serde(default)]
    pub nice: Option<i32>,
    /// CPU affinity
    #[serde(default)]
    pub cpu_affinity: Option<Vec<usize>>,
    /// Resource limits
    #[serde(default)]
    pub limits: ResourceLimits,
    /// Timeout for start
    #[serde(default = "default_start_timeout")]
    pub start_timeout: Duration,
    /// Timeout for stop
    #[serde(default = "default_stop_timeout")]
    pub stop_timeout: Duration,
    /// Restart policy
    #[serde(default)]
    pub restart: RestartPolicy,
    /// Health check configuration
    #[serde(default)]
    pub health_check: Option<HealthCheck>,
    /// Dependencies
    #[serde(default)]
    pub dependencies: Vec<String>,
    /// After dependencies (start after these)
    #[serde(default)]
    pub after: Vec<String>,
    /// Before dependencies (start before these)
    #[serde(default)]
    pub before: Vec<String>,
    /// Required services (hard dependency)
    #[serde(default)]
    pub requires: Vec<String>,
    /// Wanted services (soft dependency)
    #[serde(default)]
    pub wants: Vec<String>,
    /// Conflicting services
    #[serde(default)]
    pub conflicts: Vec<String>,
    /// Condition to check before starting
    #[serde(default)]
    pub condition: Option<Condition>,
    /// Notify type
    #[serde(default)]
    pub notify: NotifyType,
    /// PID file path
    #[serde(default)]
    pub pid_file: Option<PathBuf>,
    /// Whether to run in foreground (no fork)
    #[serde(default)]
    pub foreground: bool,
    /// Whether to reset signal handlers
    #[serde(default = "default_true")]
    pub reset_signals: bool,
    /// Whether to create new session
    #[serde(default = "default_true")]
    pub new_session: bool,
    /// Whether to close file descriptors
    #[serde(default = "default_true")]
    pub close_fds: bool,
    /// File descriptors to preserve
    #[serde(default)]
    pub preserve_fds: Vec<i32>,
    /// Standard input
    #[serde(default)]
    pub stdin: StdioConfig,
    /// Standard output
    #[serde(default)]
    pub stdout: StdioConfig,
    /// Standard error
    #[serde(default)]
    pub stderr: StdioConfig,
}

fn default_start_timeout() -> Duration {
    Duration::from_secs(30)
}

fn default_stop_timeout() -> Duration {
    Duration::from_secs(10)
}

fn default_true() -> bool {
    true
}

impl Default for RunScript {
    fn default() -> Self {
        Self {
            command: String::new(),
            args: Vec::new(),
            working_dir: None,
            env: HashMap::new(),
            user: None,
            group: None,
            supplementary_groups: Vec::new(),
            umask: None,
            nice: None,
            cpu_affinity: None,
            limits: ResourceLimits::default(),
            start_timeout: default_start_timeout(),
            stop_timeout: default_stop_timeout(),
            restart: RestartPolicy::default(),
            health_check: None,
            dependencies: Vec::new(),
            after: Vec::new(),
            before: Vec::new(),
            requires: Vec::new(),
            wants: Vec::new(),
            conflicts: Vec::new(),
            condition: None,
            notify: NotifyType::None,
            pid_file: None,
            foreground: false,
            reset_signals: true,
            new_session: true,
            close_fds: true,
            preserve_fds: Vec::new(),
            stdin: StdioConfig::Null,
            stdout: StdioConfig::Journal,
            stderr: StdioConfig::Journal,
        }
    }
}

/// Finish script configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FinishScript {
    /// Command to execute
    pub command: String,
    /// Arguments
    #[serde(default)]
    pub args: Vec<String>,
    /// Working directory
    #[serde(default)]
    pub working_dir: Option<PathBuf>,
    /// Environment variables
    #[serde(default)]
    pub env: HashMap<String, String>,
    /// Timeout
    #[serde(default = "default_finish_timeout")]
    pub timeout: Duration,
    /// Whether to run on normal exit
    #[serde(default = "default_true")]
    pub on_normal_exit: bool,
    /// Whether to run on signal
    #[serde(default = "default_true")]
    pub on_signal: bool,
    /// Whether to run on timeout
    #[serde(default = "default_true")]
    pub on_timeout: bool,
}

fn default_finish_timeout() -> Duration {
    Duration::from_secs(30)
}

impl Default for FinishScript {
    fn default() -> Self {
        Self {
            command: String::new(),
            args: Vec::new(),
            working_dir: None,
            env: HashMap::new(),
            timeout: default_finish_timeout(),
            on_normal_exit: true,
            on_signal: true,
            on_timeout: true,
        }
    }
}

/// Restart policy
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RestartPolicy {
    /// Never restart
    Never,
    /// Restart on failure (non-zero exit)
    OnFailure,
    /// Restart on abnormal exit (signal)
    OnAbnormal,
    /// Always restart
    Always,
    /// Restart on failure or signal
    OnFailureOrSignal,
}

impl Default for RestartPolicy {
    fn default() -> Self {
        RestartPolicy::OnFailure
    }
}

impl RestartPolicy {
    /// Check if service should be restarted given exit code
    pub fn should_restart(self, exit_code: Option<i32>, signal: Option<i32>) -> bool {
        match self {
            RestartPolicy::Never => false,
            RestartPolicy::OnFailure => exit_code.map(|c| c != 0).unwrap_or(false),
            RestartPolicy::OnAbnormal => signal.is_some(),
            RestartPolicy::Always => true,
            RestartPolicy::OnFailureOrSignal => {
                exit_code.map(|c| c != 0).unwrap_or(false) || signal.is_some()
            }
        }
    }
}

/// Health check configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthCheck {
    /// Command to execute for health check
    pub command: String,
    /// Arguments
    #[serde(default)]
    pub args: Vec<String>,
    /// Interval between checks
    #[serde(default = "default_health_interval")]
    pub interval: Duration,
    /// Timeout for health check
    #[serde(default = "default_health_timeout")]
    pub timeout: Duration,
    /// Number of consecutive failures before restart
    #[serde(default = "default_health_retries")]
    pub retries: u32,
    /// Start period before first check
    #[serde(default = "default_health_start_period")]
    pub start_period: Duration,
    /// Whether to restart on failure
    #[serde(default = "default_true")]
    pub restart_on_failure: bool,
}

fn default_health_interval() -> Duration {
    Duration::from_secs(30)
}

fn default_health_timeout() -> Duration {
    Duration::from_secs(10)
}

fn default_health_retries() -> u32 {
    3
}

fn default_health_start_period() -> Duration {
    Duration::from_secs(0)
}

impl Default for HealthCheck {
    fn default() -> Self {
        Self {
            command: String::new(),
            args: Vec::new(),
            interval: default_health_interval(),
            timeout: default_health_timeout(),
            retries: default_health_retries(),
            start_period: default_health_start_period(),
            restart_on_failure: true,
        }
    }
}

/// Condition to check before starting
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Condition {
    /// Check if path exists
    PathExists { path: PathBuf },
    /// Check if path does not exist
    PathNotExists { path: PathBuf },
    /// Check if file is executable
    Executable { path: PathBuf },
    /// Check if user exists
    UserExists { user: String },
    /// Check if group exists
    GroupExists { group: String },
    /// Check if service is active
    ServiceActive { service: String },
    /// Check if service is inactive
    ServiceInactive { service: String },
    /// Check kernel version
    KernelVersion { min_version: String },
    /// Check if running in container
    InContainer,
    /// Check if not running in container
    NotInContainer,
    /// Check architecture
    Architecture { arch: String },
    /// Check if capability available
    Capability { cap: String },
    /// Custom script
    Script { command: String, args: Vec<String> },
    /// Always true
    True,
    /// Always false
    False,
}

/// Notify type for service readiness
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NotifyType {
    /// No notification
    None,
    /// Service sends READY=1 via sd_notify
    Systemd,
    /// Service writes to notification socket
    Socket,
    /// Service creates a file
    File { path: PathBuf },
    /// Service executes a command
    Exec { command: String },
}

impl Default for NotifyType {
    fn default() -> Self {
        NotifyType::None
    }
}

/// Standard I/O configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum StdioConfig {
    /// Inherit from parent
    Inherit,
    /// Null device
    Null,
    /// Journal/log
    Journal,
    /// File
    File { path: PathBuf, append: bool },
    /// Pipe
    Pipe,
    /// Socket
    Socket { path: PathBuf },
}

impl Default for StdioConfig {
    fn default() -> Self {
        StdioConfig::Journal
    }
}

/// Resource limits
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ResourceLimits {
    /// CPU quota (microseconds per period)
    pub cpu_quota: Option<u64>,
    /// CPU period (microseconds)
    pub cpu_period: Option<u64>,
    /// Memory limit (bytes)
    pub memory_limit: Option<u64>,
    /// Memory swap limit (bytes)
    pub memory_swap_limit: Option<u64>,
    /// Maximum number of processes
    pub max_processes: Option<u64>,
    /// Maximum number of open files
    pub max_open_files: Option<u64>,
    /// Maximum locked memory (bytes)
    pub max_locked_memory: Option<u64>,
    /// Maximum address space (bytes)
    pub max_address_space: Option<u64>,
    /// Maximum core dump size (bytes)
    pub max_core_size: Option<u64>,
    /// Maximum file size (bytes)
    pub max_file_size: Option<u64>,
    /// Maximum data segment (bytes)
    pub max_data: Option<u64>,
    /// Maximum stack size (bytes)
    pub max_stack: Option<u64>,
    /// Maximum resident set size (bytes)
    pub max_rss: Option<u64>,
    /// I/O weight (10-1000)
    pub io_weight: Option<u16>,
    /// I/O read bandwidth (bytes/sec)
    pub io_read_bps: Option<u64>,
    /// I/O write bandwidth (bytes/sec)
    pub io_write_bps: Option<u64>,
    /// I/O read IOPS
    pub io_read_iops: Option<u64>,
    /// I/O write IOPS
    pub io_write_iops: Option<u64>,
}

/// Service metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceMetadata {
    /// Service name
    pub name: String,
    /// Service description
    #[serde(default)]
    pub description: String,
    /// Service version
    #[serde(default)]
    pub version: String,
    /// Service author
    #[serde(default)]
    pub author: String,
    /// Service license
    #[serde(default)]
    pub license: String,
    /// Service homepage
    #[serde(default)]
    pub homepage: String,
    /// Documentation URL
    #[serde(default)]
    pub documentation: String,
    /// Tags
    #[serde(default)]
    pub tags: Vec<String>,
    /// Keywords
    #[serde(default)]
    pub keywords: Vec<String>,
    /// Creation timestamp
    #[serde(default = "Utc::now")]
    pub created_at: DateTime<Utc>,
    /// Last modified timestamp
    #[serde(default = "Utc::now")]
    pub updated_at: DateTime<Utc>,
}

/// Complete service definition
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Service {
    /// Unique identifier
    #[serde(default = "Uuid::new_v4")]
    pub id: Uuid,
    /// Service name
    pub name: String,
    /// Service type
    #[serde(default = "default_service_type")]
    pub service_type: ServiceType,
    /// Service metadata
    #[serde(default)]
    pub metadata: ServiceMetadata,
    /// Run script
    #[serde(default)]
    pub run: RunScript,
    /// Finish script
    #[serde(default)]
    pub finish: FinishScript,
    /// Service directory path
    #[serde(skip)]
    pub path: Option<PathBuf>,
    /// Whether service is enabled
    #[serde(default)]
    pub enabled: bool,
    /// Whether service is static (always enabled)
    #[serde(default)]
    pub static_service: bool,
    /// Template name (for instantiated services)
    #[serde(default)]
    pub template: Option<String>,
    /// Instance name (for template instances)
    #[serde(default)]
    pub instance: Option<String>,
    /// Drop-in configuration files
    #[serde(default)]
    pub drop_ins: Vec<PathBuf>,
    /// Service aliases
    #[serde(default)]
    pub aliases: Vec<String>,
    /// Documentation files
    #[serde(default)]
    pub docs: Vec<PathBuf>,
}

fn default_service_type() -> ServiceType {
    ServiceType::Longrun
}

impl Service {
    /// Create a new service
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            service_type: ServiceType::Longrun,
            metadata: ServiceMetadata::default(),
            run: RunScript::default(),
            finish: FinishScript::default(),
            path: None,
            enabled: false,
            static_service: false,
            template: None,
            instance: None,
            drop_ins: Vec::new(),
            aliases: Vec::new(),
            docs: Vec::new(),
        }
    }

    /// Load service from directory
    pub fn load_from_dir(path: &Path) -> Result<Self> {
        let name = path.file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| Error::InvalidServiceName("Invalid path".to_string()))?
            .to_string();

        let mut service = Self::new(name);
        service.path = Some(path.to_path_buf());

        // Load run script
        let run_path = path.join("run");
        if run_path.exists() {
            service.run = RunScript::load_from_file(&run_path)?;
        }

        // Load finish script
        let finish_path = path.join("finish");
        if finish_path.exists() {
            service.finish = FinishScript::load_from_file(&finish_path)?;
        }

        // Load conf
        let conf_path = path.join("conf");
        if conf_path.exists() {
            service.load_conf(&conf_path)?;
        }

        // Load metadata
        let meta_path = path.join("metadata.toml");
        if meta_path.exists() {
            service.metadata = ServiceMetadata::load_from_file(&meta_path)?;
        }

        // Load drop-ins
        let drop_in_dir = path.join("conf.d");
        if drop_in_dir.exists() {
            for entry in std::fs::read_dir(drop_in_dir)? {
                let entry = entry?;
                if entry.path().extension().map_or(false, |e| e == "toml") {
                    service.drop_ins.push(entry.path());
                }
            }
            service.drop_ins.sort();
        }

        Ok(service)
    }

    /// Load configuration from conf file
    fn load_conf(&mut self, path: &Path) -> Result<()> {
        let content = std::fs::read_to_string(path)?;
        let conf: ServiceConf = toml::from_str(&content)?;
        
        if let Some(desc) = conf.description {
            self.metadata.description = desc;
        }
        if let Some(version) = conf.version {
            self.metadata.version = version;
        }
        if let Some(author) = conf.author {
            self.metadata.author = author;
        }
        if let Some(license) = conf.license {
            self.metadata.license = license;
        }
        if let Some(homepage) = conf.homepage {
            self.metadata.homepage = homepage;
        }
        if let Some(doc) = conf.documentation {
            self.metadata.documentation = doc;
        }
        if let Some(tags) = conf.tags {
            self.metadata.tags = tags;
        }
        if let Some(keywords) = conf.keywords {
            self.metadata.keywords = keywords;
        }
        if let Some(enabled) = conf.enabled {
            self.enabled = enabled;
        }
        if let Some(static_svc) = conf.static_service {
            self.static_service = static_svc;
        }
        if let Some(aliases) = conf.aliases {
            self.aliases = aliases;
        }

        // Merge run script config
        if let Some(run_conf) = conf.run {
            self.merge_run_config(run_conf);
        }

        // Merge finish script config
        if let Some(finish_conf) = conf.finish {
            self.merge_finish_config(finish_conf);
        }

        Ok(())
    }

    fn merge_run_config(&mut self, conf: RunConf) {
        if let Some(cmd) = conf.command {
            self.run.command = cmd;
        }
        if let Some(args) = conf.args {
            self.run.args = args;
        }
        if let Some(dir) = conf.working_dir {
            self.run.working_dir = Some(dir);
        }
        if let Some(env) = conf.env {
            self.run.env.extend(env);
        }
        if let Some(user) = conf.user {
            self.run.user = Some(user);
        }
        if let Some(group) = conf.group {
            self.run.group = Some(group);
        }
        if let Some(groups) = conf.supplementary_groups {
            self.run.supplementary_groups = groups;
        }
        if let Some(umask) = conf.umask {
            self.run.umask = Some(umask);
        }
        if let Some(nice) = conf.nice {
            self.run.nice = Some(nice);
        }
        if let Some(affinity) = conf.cpu_affinity {
            self.run.cpu_affinity = Some(affinity);
        }
        if let Some(limits) = conf.limits {
            self.run.limits = limits;
        }
        if let Some(timeout) = conf.start_timeout {
            self.run.start_timeout = timeout;
        }
        if let Some(timeout) = conf.stop_timeout {
            self.run.stop_timeout = timeout;
        }
        if let Some(restart) = conf.restart {
            self.run.restart = restart;
        }
        if let Some(health) = conf.health_check {
            self.run.health_check = Some(health);
        }
        if let Some(deps) = conf.dependencies {
            self.run.dependencies = deps;
        }
        if let Some(after) = conf.after {
            self.run.after = after;
        }
        if let Some(before) = conf.before {
            self.run.before = before;
        }
        if let Some(requires) = conf.requires {
            self.run.requires = requires;
        }
        if let Some(wants) = conf.wants {
            self.run.wants = wants;
        }
        if let Some(conflicts) = conf.conflicts {
            self.run.conflicts = conflicts;
        }
        if let Some(condition) = conf.condition {
            self.run.condition = Some(condition);
        }
        if let Some(notify) = conf.notify {
            self.run.notify = notify;
        }
        if let Some(pid_file) = conf.pid_file {
            self.run.pid_file = Some(pid_file);
        }
        if let Some(foreground) = conf.foreground {
            self.run.foreground = foreground;
        }
        if let Some(reset) = conf.reset_signals {
            self.run.reset_signals = reset;
        }
        if let Some(session) = conf.new_session {
            self.run.new_session = session;
        }
        if let Some(close) = conf.close_fds {
            self.run.close_fds = close;
        }
        if let Some(fds) = conf.preserve_fds {
            self.run.preserve_fds = fds;
        }
        if let Some(stdin) = conf.stdin {
            self.run.stdin = stdin;
        }
        if let Some(stdout) = conf.stdout {
            self.run.stdout = stdout;
        }
        if let Some(stderr) = conf.stderr {
            self.run.stderr = stderr;
        }
    }

    fn merge_finish_config(&mut self, conf: FinishConf) {
        if let Some(cmd) = conf.command {
            self.finish.command = cmd;
        }
        if let Some(args) = conf.args {
            self.finish.args = args;
        }
        if let Some(dir) = conf.working_dir {
            self.finish.working_dir = Some(dir);
        }
        if let Some(env) = conf.env {
            self.finish.env.extend(env);
        }
        if let Some(timeout) = conf.timeout {
            self.finish.timeout = timeout;
        }
        if let Some(on_normal) = conf.on_normal_exit {
            self.finish.on_normal_exit = on_normal;
        }
        if let Some(on_signal) = conf.on_signal {
            self.finish.on_signal = on_signal;
        }
        if let Some(on_timeout) = conf.on_timeout {
            self.finish.on_timeout = on_timeout;
        }
    }

    /// Save service to directory
    pub fn save_to_dir(&self, path: &Path) -> Result<()> {
        std::fs::create_dir_all(path)?;

        // Save run script
        if !self.run.command.is_empty() {
            self.run.save_to_file(&path.join("run"))?;
        }

        // Save finish script
        if !self.finish.command.is_empty() {
            self.finish.save_to_file(&path.join("finish"))?;
        }

        // Save conf
        let conf = self.to_conf();
        let conf_toml = toml::to_string_pretty(&conf)?;
        std::fs::write(path.join("conf"), conf_toml)?;

        // Save metadata
        let meta_toml = toml::to_string_pretty(&self.metadata)?;
        std::fs::write(path.join("metadata.toml"), meta_toml)?;

        Ok(())
    }

    fn to_conf(&self) -> ServiceConf {
        ServiceConf {
            description: if self.metadata.description.is_empty() { None } else { Some(self.metadata.description.clone()) },
            version: if self.metadata.version.is_empty() { None } else { Some(self.metadata.version.clone()) },
            author: if self.metadata.author.is_empty() { None } else { Some(self.metadata.author.clone()) },
            license: if self.metadata.license.is_empty() { None } else { Some(self.metadata.license.clone()) },
            homepage: if self.metadata.homepage.is_empty() { None } else { Some(self.metadata.homepage.clone()) },
            documentation: if self.metadata.documentation.is_empty() { None } else { Some(self.metadata.documentation.clone()) },
            tags: if self.metadata.tags.is_empty() { None } else { Some(self.metadata.tags.clone()) },
            keywords: if self.metadata.keywords.is_empty() { None } else { Some(self.metadata.keywords.clone()) },
            enabled: Some(self.enabled),
            static_service: Some(self.static_service),
            aliases: if self.aliases.is_empty() { None } else { Some(self.aliases.clone()) },
            run: Some(self.run.to_conf()),
            finish: Some(self.finish.to_conf()),
        }
    }

    /// Get all dependencies
    pub fn all_dependencies(&self) -> Vec<String> {
        let mut deps = Vec::new();
        deps.extend(self.run.dependencies.clone());
        deps.extend(self.run.after.clone());
        deps.extend(self.run.requires.clone());
        deps.extend(self.run.wants.clone());
        deps.sort();
        deps.dedup();
        deps
    }

    /// Check if service is a template
    pub fn is_template(&self) -> bool {
        self.service_type == ServiceType::Template || self.name.ends_with('@')
    }

    /// Get template name
    pub fn template_name(&self) -> Option<String> {
        if self.name.ends_with('@') {
            Some(self.name.trim_end_matches('@').to_string())
        } else {
            self.template.clone()
        }
    }

    /// Validate service configuration
    pub fn validate(&self) -> Result<()> {
        // Validate name
        if self.name.is_empty() {
            return Err(Error::InvalidServiceName("Service name cannot be empty".to_string()));
        }
        if self.name.len() > crate::MAX_SERVICE_NAME_LEN {
            return Err(Error::InvalidServiceName(format!("Service name too long (max {} chars)", crate::MAX_SERVICE_NAME_LEN)));
        }
        if self.name.contains('/') || self.name.contains('\\') || self.name.contains(':') {
            return Err(Error::InvalidServiceName("Service name cannot contain /, \\, or :".to_string()));
        }

        // Validate run script
        if self.service_type == ServiceType::Longrun && self.run.command.is_empty() {
            return Err(Error::Config(ConfigError::MissingField("run.command".to_string())));
        }

        // Validate dependencies
        for dep in &self.run.dependencies {
            if dep == &self.name {
                return Err(Error::Dependency(DependencyError::Circular(format!("Service depends on itself: {}", dep))));
            }
        }

        Ok(())
    }
}

impl Default for ServiceMetadata {
    fn default() -> Self {
        Self {
            name: String::new(),
            description: String::new(),
            version: String::new(),
            author: String::new(),
            license: String::new(),
            homepage: String::new(),
            documentation: String::new(),
            tags: Vec::new(),
            keywords: Vec::new(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        }
    }
}

impl ServiceMetadata {
    fn load_from_file(path: &Path) -> Result<Self> {
        let content = std::fs::read_to_string(path)?;
        Ok(toml::from_str(&content)?)
    }
}

impl RunScript {
    fn load_from_file(path: &Path) -> Result<Self> {
        let content = std::fs::read_to_string(path)?;
        // Parse simple shell script format
        let mut script = RunScript::default();
        script.command = content.lines()
            .find(|l| !l.trim().is_empty() && !l.trim().starts_with('#'))
            .unwrap_or("")
            .to_string();
        Ok(script)
    }

    fn save_to_file(&self, path: &Path) -> Result<()> {
        let mut content = String::new();
        content.push_str("#!/bin/sh\n");
        content.push_str(&self.command);
        if !self.args.is_empty() {
            content.push(' ');
            content.push_str(&shell_escape(&self.args.join(" ")));
        }
        content.push('\n');
        std::fs::write(path, content)?;
        // Make executable
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = std::fs::metadata(path)?.permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(path, perms)?;
        }
        Ok(())
    }

    fn shell_escape(s: &str) -> String {
        if s.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | '/' | ':' | '@')) {
            s.to_string()
        } else {
            format!("'{}'", s.replace('\'', "'\\''"))
        }
    }

    fn to_conf(&self) -> RunConf {
        RunConf {
            command: Some(self.command.clone()),
            args: if self.args.is_empty() { None } else { Some(self.args.clone()) },
            working_dir: self.working_dir.clone(),
            env: if self.env.is_empty() { None } else { Some(self.env.clone()) },
            user: self.user.clone(),
            group: self.group.clone(),
            supplementary_groups: if self.supplementary_groups.is_empty() { None } else { Some(self.supplementary_groups.clone()) },
            umask: self.umask,
            nice: self.nice,
            cpu_affinity: self.cpu_affinity.clone(),
            limits: Some(self.limits.clone()),
            start_timeout: Some(self.start_timeout),
            stop_timeout: Some(self.stop_timeout),
            restart: Some(self.restart),
            health_check: self.health_check.clone(),
            dependencies: if self.dependencies.is_empty() { None } else { Some(self.dependencies.clone()) },
            after: if self.after.is_empty() { None } else { Some(self.after.clone()) },
            before: if self.before.is_empty() { None } else { Some(self.before.clone()) },
            requires: if self.requires.is_empty() { None } else { Some(self.requires.clone()) },
            wants: if self.wants.is_empty() { None } else { Some(self.wants.clone()) },
            conflicts: if self.conflicts.is_empty() { None } else { Some(self.conflicts.clone()) },
            condition: self.run.condition.clone(),
            notify: Some(self.notify),
            pid_file: self.pid_file.clone(),
            foreground: Some(self.foreground),
            reset_signals: Some(self.reset_signals),
            new_session: Some(self.new_session),
            close_fds: Some(self.close_fds),
            preserve_fds: if self.preserve_fds.is_empty() { None } else { Some(self.preserve_fds.clone()) },
            stdin: Some(self.stdin.clone()),
            stdout: Some(self.stdout.clone()),
            stderr: Some(self.stderr.clone()),
        }
    }
}

impl FinishScript {
    fn load_from_file(path: &Path) -> Result<Self> {
        let content = std::fs::read_to_string(path)?;
        let mut script = FinishScript::default();
        script.command = content.lines()
            .find(|l| !l.trim().is_empty() && !l.trim().starts_with('#'))
            .unwrap_or("")
            .to_string();
        Ok(script)
    }

    fn save_to_file(&self, path: &Path) -> Result<()> {
        let mut content = String::new();
        content.push_str("#!/bin/sh\n");
        content.push_str(&self.command);
        if !self.args.is_empty() {
            content.push(' ');
            content.push_str(&shell_escape(&self.args.join(" ")));
        }
        content.push('\n');
        std::fs::write(path, content)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = std::fs::metadata(path)?.permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(path, perms)?;
        }
        Ok(())
    }

    fn to_conf(&self) -> FinishConf {
        FinishConf {
            command: Some(self.command.clone()),
            args: if self.args.is_empty() { None } else { Some(self.args.clone()) },
            working_dir: self.working_dir.clone(),
            env: if self.env.is_empty() { None } else { Some(self.env.clone()) },
            timeout: Some(self.timeout),
            on_normal_exit: Some(self.on_normal_exit),
            on_signal: Some(self.on_signal),
            on_timeout: Some(self.on_timeout),
        }
    }
}

/// Configuration structures for TOML serialization
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct ServiceConf {
    description: Option<String>,
    version: Option<String>,
    author: Option<String>,
    license: Option<String>,
    homepage: Option<String>,
    documentation: Option<String>,
    tags: Option<Vec<String>>,
    keywords: Option<Vec<String>>,
    enabled: Option<bool>,
    static_service: Option<bool>,
    aliases: Option<Vec<String>>,
    run: Option<RunConf>,
    finish: Option<FinishConf>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct RunConf {
    command: Option<String>,
    args: Option<Vec<String>>,
    working_dir: Option<PathBuf>,
    env: Option<HashMap<String, String>>,
    user: Option<String>,
    group: Option<String>,
    supplementary_groups: Option<Vec<String>>,
    umask: Option<u32>,
    nice: Option<i32>,
    cpu_affinity: Option<Vec<usize>>,
    limits: Option<ResourceLimits>,
    start_timeout: Option<Duration>,
    stop_timeout: Option<Duration>,
    restart: Option<RestartPolicy>,
    health_check: Option<HealthCheck>,
    dependencies: Option<Vec<String>>,
    after: Option<Vec<String>>,
    before: Option<Vec<String>>,
    requires: Option<Vec<String>>,
    wants: Option<Vec<String>>,
    conflicts: Option<Vec<String>>,
    condition: Option<Condition>,
    notify: Option<NotifyType>,
    pid_file: Option<PathBuf>,
    foreground: Option<bool>,
    reset_signals: Option<bool>,
    new_session: Option<bool>,
    close_fds: Option<bool>,
    preserve_fds: Option<Vec<i32>>,
    stdin: Option<StdioConfig>,
    stdout: Option<StdioConfig>,
    stderr: Option<StdioConfig>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct FinishConf {
    command: Option<String>,
    args: Option<Vec<String>>,
    working_dir: Option<PathBuf>,
    env: Option<HashMap<String, String>>,
    timeout: Option<Duration>,
    on_normal_exit: Option<bool>,
    on_signal: Option<bool>,
    on_timeout: Option<bool>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn test_service_state_transitions() {
        assert!(ServiceState::Down.can_transition(ServiceState::Starting));
        assert!(ServiceState::Starting.can_transition(ServiceState::Running));
        assert!(ServiceState::Running.can_transition(ServiceState::Stopping));
        assert!(ServiceState::Stopping.can_transition(ServiceState::Down));
        assert!(!ServiceState::Down.can_transition(ServiceState::Running));
        assert!(!ServiceState::Running.can_transition(ServiceState::Starting));
    }

    #[test]
    fn test_restart_policy() {
        assert!(!RestartPolicy::Never.should_restart(Some(1), None));
        assert!(RestartPolicy::OnFailure.should_restart(Some(1), None));
        assert!(!RestartPolicy::OnFailure.should_restart(Some(0), None));
        assert!(RestartPolicy::OnAbnormal.should_restart(None, Some(9)));
        assert!(!RestartPolicy::OnAbnormal.should_restart(Some(1), None));
        assert!(RestartPolicy::Always.should_restart(Some(0), None));
        assert!(RestartPolicy::OnFailureOrSignal.should_restart(Some(1), None));
        assert!(RestartPolicy::OnFailureOrSignal.should_restart(None, Some(9)));
    }

    #[test]
    fn test_service_validation() {
        let mut svc = Service::new("test");
        svc.run.command = "echo hello".to_string();
        assert!(svc.validate().is_ok());

        let mut svc = Service::new("");
        svc.run.command = "echo hello".to_string();
        assert!(svc.validate().is_err());

        let mut svc = Service::new("test");
        assert!(svc.validate().is_err()); // no command for longrun
    }
}