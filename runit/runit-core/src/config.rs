//! Configuration management for runit

use std::path::{Path, PathBuf};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use serde::{Deserialize, Serialize};
use tracing::{debug, info, warn};
use crate::{Error, Result, Service, ServiceType};
use notify::{Watcher, RecursiveMode, Event, EventKind};

/// Main configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// Service directory
    #[serde(default = "default_service_dir")]
    pub service_dir: PathBuf,
    /// Log directory
    #[serde(default = "default_log_dir")]
    pub log_dir: PathBuf,
    /// Control socket path
    #[serde(default = "default_control_socket")]
    pub control_socket: PathBuf,
    /// Notification socket path
    #[serde(default = "default_notify_socket")]
    pub notify_socket: PathBuf,
    /// PID file path
    #[serde(default = "default_pid_file")]
    pub pid_file: PathBuf,
    /// Default start timeout
    #[serde(default = "default_start_timeout")]
    pub default_start_timeout: Duration,
    /// Default stop timeout
    #[serde(default = "default_stop_timeout")]
    pub default_stop_timeout: Duration,
    /// Default restart policy
    #[serde(default)]
    pub default_restart_policy: String,
    /// Parallel startup
    #[serde(default = "default_true")]
    pub parallel_startup: bool,
    /// Maximum parallel jobs
    #[serde(default = "default_max_parallel")]
    pub max_parallel: usize,
    /// Enable cgroups v2
    #[serde(default = "default_true")]
    pub cgroups_v2: bool,
    /// Cgroups root
    #[serde(default = "default_cgroups_root")]
    pub cgroups_root: PathBuf,
    /// Enable health checks
    #[serde(default = "default_true")]
    pub health_checks: bool,
    /// Default health check interval
    #[serde(default = "default_health_interval")]
    pub default_health_interval: Duration,
    /// Enable log rotation
    #[serde(default = "default_true")]
    pub log_rotation: bool,
    /// Log rotation config
    #[serde(default)]
    pub log_rotation_config: LogRotationConfig,
    /// Enable Prometheus metrics
    #[serde(default)]
    pub prometheus: PrometheusConfig,
    /// User service directories
    #[serde(default)]
    pub user_service_dirs: Vec<PathBuf>,
    /// Service templates directory
    #[serde(default = "default_templates_dir")]
    pub templates_dir: PathBuf,
    /// Socket activation directory
    #[serde(default = "default_socket_dir")]
    pub socket_dir: PathBuf,
    /// Timer directory
    #[serde(default = "default_timer_dir")]
    pub timer_dir: PathBuf,
}

fn default_service_dir() -> PathBuf {
    PathBuf::from("/etc/runit/sv")
}

fn default_log_dir() -> PathBuf {
    PathBuf::from("/var/log/runit")
}

fn default_control_socket() -> PathBuf {
    PathBuf::from("/run/runit/control")
}

fn default_notify_socket() -> PathBuf {
    PathBuf::from("/run/runit/notify")
}

fn default_pid_file() -> PathBuf {
    PathBuf::from("/run/runit/runit.pid")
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

fn default_max_parallel() -> usize {
    num_cpus::get()
}

fn default_cgroups_root() -> PathBuf {
    PathBuf::from("/sys/fs/cgroup")
}

fn default_health_interval() -> Duration {
    Duration::from_secs(30)
}

fn default_templates_dir() -> PathBuf {
    PathBuf::from("/etc/runit/templates")
}

fn default_socket_dir() -> PathBuf {
    PathBuf::from("/run/runit/sockets")
}

fn default_timer_dir() -> PathBuf {
    PathBuf::from("/run/runit/timers")
}

impl Default for Config {
    fn default() -> Self {
        Self {
            service_dir: default_service_dir(),
            log_dir: default_log_dir(),
            control_socket: default_control_socket(),
            notify_socket: default_notify_socket(),
            pid_file: default_pid_file(),
            default_start_timeout: default_start_timeout(),
            default_stop_timeout: default_stop_timeout(),
            default_restart_policy: "on-failure".to_string(),
            parallel_startup: true,
            max_parallel: default_max_parallel(),
            cgroups_v2: true,
            cgroups_root: default_cgroups_root(),
            health_checks: true,
            default_health_interval: default_health_interval(),
            log_rotation: true,
            log_rotation_config: LogRotationConfig::default(),
            prometheus: PrometheusConfig::default(),
            user_service_dirs: vec![
                dirs::home_dir().map(|h| h.join(".config/runit/sv")).unwrap_or_default(),
                PathBuf::from("/etc/runit/user"),
            ],
            templates_dir: default_templates_dir(),
            socket_dir: default_socket_dir(),
            timer_dir: default_timer_dir(),
        }
    }
}

/// Log rotation configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogRotationConfig {
    /// Rotation interval
    #[serde(default = "default_rotation_interval")]
    pub interval: RotationInterval,
    /// Maximum log file size
    #[serde(default = "default_max_size")]
    pub max_size: u64,
    /// Maximum number of rotated files
    #[serde(default = "default_max_files")]
    pub max_files: u32,
    /// Compress rotated files
    #[serde(default = "default_true")]
    pub compress: bool,
    /// Create missing log files
    #[serde(default = "default_true")]
    pub create: bool,
    /// File permissions
    #[serde(default = "default_file_mode")]
    pub file_mode: u32,
    /// Directory permissions
    #[serde(default = "default_dir_mode")]
    pub dir_mode: u32,
    /// Post-rotation script
    #[serde(default)]
    pub post_rotate_script: Option<String>,
    /// Date format for rotated files
    #[serde(default = "default_date_format")]
    pub date_format: String,
}

fn default_rotation_interval() -> RotationInterval {
    RotationInterval::Daily
}

fn default_max_size() -> u64 {
    100 * 1024 * 1024 // 100MB
}

fn default_max_files() -> u32 {
    10
}

fn default_file_mode() -> u32 {
    0o644
}

fn default_dir_mode() -> u32 {
    0o755
}

fn default_date_format() -> String {
    "%Y-%m-%d".to_string()
}

impl Default for LogRotationConfig {
    fn default() -> Self {
        Self {
            interval: default_rotation_interval(),
            max_size: default_max_size(),
            max_files: default_max_files(),
            compress: true,
            create: true,
            file_mode: default_file_mode(),
            dir_mode: default_dir_mode(),
            post_rotate_script: None,
            date_format: default_date_format(),
        }
    }
}

/// Rotation interval
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RotationInterval {
    Hourly,
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

/// Prometheus configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrometheusConfig {
    /// Enable metrics endpoint
    #[serde(default)]
    pub enabled: bool,
    /// Listen address
    #[serde(default = "default_prometheus_addr")]
    pub address: String,
    /// Metrics path
    #[serde(default = "default_prometheus_path")]
    pub path: String,
    /// Enable process metrics
    #[serde(default = "default_true")]
    pub process_metrics: bool,
    /// Enable service metrics
    #[serde(default = "default_true")]
    pub service_metrics: bool,
    /// Enable cgroup metrics
    #[serde(default = "default_true")]
    pub cgroup_metrics: bool,
}

fn default_prometheus_addr() -> String {
    "127.0.0.1:9090".to_string()
}

fn default_prometheus_path() -> String {
    "/metrics".to_string()
}

impl Default for PrometheusConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            address: default_prometheus_addr(),
            path: default_prometheus_path(),
            process_metrics: true,
            service_metrics: true,
            cgroup_metrics: true,
        }
    }
}

/// Service directory representation
#[derive(Debug, Clone)]
pub struct ServiceDir {
    /// Path to service directory
    pub path: PathBuf,
    /// Services in this directory
    pub services: HashMap<String, Service>,
    /// Enabled services (symlinks)
    pub enabled: Vec<String>,
}

impl ServiceDir {
    /// Create a new service directory
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            services: HashMap::new(),
            enabled: Vec::new(),
        }
    }

    /// Scan directory for services
    pub fn scan(&mut self) -> Result<()> {
        self.services.clear();
        self.enabled.clear();

        for entry in std::fs::read_dir(&self.path)? {
            let entry = entry?;
            let path = entry.path();
            
            if path.is_dir() {
                if let Ok(service) = Service::load_from_dir(&path) {
                    let name = service.name.clone();
                    if service.validate().is_ok() {
                        self.services.insert(name.clone(), service);
                    }
                }
            }
        }

        // Check enabled services
        let enabled_dir = self.path.join("enabled");
        if enabled_dir.exists() {
            for entry in std::fs::read_dir(&enabled_dir)? {
                let entry = entry?;
                let path = entry.path();
                if path.is_symlink() {
                    if let Ok(target) = std::fs::read_link(&path) {
                        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                            self.enabled.push(name.to_string());
                        }
                    }
                }
            }
        }

        Ok(())
    }

    /// Get service by name
    pub fn get(&self, name: &str) -> Option<&Service> {
        self.services.get(name)
    }

    /// Check if service is enabled
    pub fn is_enabled(&self, name: &str) -> bool {
        self.enabled.contains(&name.to_string())
    }

    /// Enable a service
    pub fn enable(&mut self, name: &str) -> Result<()> {
        if !self.services.contains_key(name) {
            return Err(Error::ServiceNotFound(name.to_string()));
        }
        
        let enabled_dir = self.path.join("enabled");
        std::fs::create_dir_all(&enabled_dir)?;
        
        let service_path = self.path.join(name);
        let link_path = enabled_dir.join(name);
        
        #[cfg(unix)]
        {
            if !link_path.exists() {
                std::os::unix::fs::symlink(&service_path, &link_path)?;
            }
        }
        
        if !self.enabled.contains(&name.to_string()) {
            self.enabled.push(name.to_string());
        }
        
        Ok(())
    }

    /// Disable a service
    pub fn disable(&mut self, name: &str) -> Result<()> {
        let enabled_dir = self.path.join("enabled");
        let link_path = enabled_dir.join(name);
        
        if link_path.exists() {
            std::fs::remove_file(&link_path)?;
        }
        
        self.enabled.retain(|n| n != name);
        Ok(())
    }
}

/// Log directory representation
#[derive(Debug, Clone)]
pub struct LogDir {
    /// Path to log directory
    pub path: PathBuf,
    /// Service log subdirectories
    pub services: HashMap<String, PathBuf>,
}

impl LogDir {
    /// Create a new log directory
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            services: HashMap::new(),
        }
    }

    /// Get log path for service
    pub fn service_log_path(&self, service: &str) -> PathBuf {
        self.path.join(service)
    }

    /// Ensure log directory exists for service
    pub fn ensure_service_log(&mut self, service: &str) -> Result<PathBuf> {
        let log_path = self.service_log_path(service);
        std::fs::create_dir_all(&log_path)?;
        self.services.insert(service.to_string(), log_path.clone());
        Ok(log_path)
    }

    /// Rotate logs for service
    pub fn rotate_service_logs(&self, service: &str, config: &LogRotationConfig) -> Result<()> {
        let log_path = self.service_log_path(service);
        if !log_path.exists() {
            return Ok(());
        }

        // Find current log file
        let current_log = log_path.join("current");
        if !current_log.exists() {
            return Ok(());
        }

        // Check size
        let metadata = std::fs::metadata(&current_log)?;
        if metadata.len() < config.max_size {
            return Ok(());
        }

        // Rotate
        let timestamp = chrono::Local::now().format(&config.date_format).to_string();
        let rotated_name = format!("current.{}", timestamp);
        let rotated_path = log_path.join(&rotated_name);
        
        std::fs::rename(&current_log, &rotated_path)?;

        // Compress if enabled
        if config.compress {
            // Use gzip
            let mut input = std::fs::File::open(&rotated_path)?;
            let output = std::fs::File::create(format!("{}.gz", rotated_path.display()))?;
            let mut encoder = flate2::write::GzEncoder::new(output, flate2::Compression::default());
            std::io::copy(&mut input, &mut encoder)?;
            encoder.finish()?;
            std::fs::remove_file(&rotated_path)?;
        }

        // Create new current file
        std::fs::File::create(&current_log)?;

        // Clean old files
        self.cleanup_old_logs(&log_path, config.max_files)?;

        Ok(())
    }

    fn cleanup_old_logs(&self, log_path: &Path, max_files: u32) -> Result<()> {
        let mut files: Vec<_> = std::fs::read_dir(log_path)?
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false))
            .collect();
        
        files.sort_by_key(|e| e.metadata().ok().and_then(|m| m.modified().ok()));
        
        while files.len() > max_files as usize {
            if let Some(oldest) = files.first() {
                std::fs::remove_file(oldest.path())?;
                files.remove(0);
            } else {
                break;
            }
        }
        Ok(())
    }
}

/// Configuration manager with hot-reload support
pub struct ConfigManager {
    /// Current configuration
    config: Arc<tokio::sync::RwLock<Config>>,
    /// Config file path
    config_path: PathBuf,
    /// File watcher
    watcher: Option<notify::RecommendedWatcher>,
    /// Change notification channel
    change_tx: tokio::sync::broadcast::Sender<ConfigChange>,
}

#[derive(Debug, Clone)]
pub enum ConfigChange {
    Reloaded(Config),
    ServiceAdded(String),
    ServiceRemoved(String),
    ServiceChanged(String),
}

impl ConfigManager {
    /// Create a new config manager
    pub fn new(config_path: PathBuf) -> Result<Self> {
        let config = Self::load_config(&config_path)?;
        let (change_tx, _) = tokio::sync::broadcast::channel(100);
        
        Ok(Self {
            config: Arc::new(tokio::sync::RwLock::new(config)),
            config_path,
            watcher: None,
            change_tx,
        })
    }

    /// Load configuration from file
    fn load_config(path: &Path) -> Result<Config> {
        if path.exists() {
            let content = std::fs::read_to_string(path)?;
            let config: Config = toml::from_str(&content)?;
            Ok(config)
        } else {
            Ok(Config::default())
        }
    }

    /// Get current configuration
    pub async fn get(&self) -> Config {
        self.config.read().await.clone()
    }

    /// Update configuration
    pub async fn update<F>(&self, f: F) -> Result<()>
    where
        F: FnOnce(&mut Config),
    {
        let mut config = self.config.write().await;
        f(&mut config);
        self.save_config(&config).await?;
        self.change_tx.send(ConfigChange::Reloaded(config.clone())).ok();
        Ok(())
    }

    /// Save configuration to file
    async fn save_config(&self, config: &Config) -> Result<()> {
        let content = toml::to_string_pretty(config)?;
        std::fs::write(&self.config_path, content)?;
        Ok(())
    }

    /// Start watching for config changes
    pub async fn start_watching(&mut self) -> Result<()> {
        let config_path = self.config_path.clone();
        let change_tx = self.change_tx.clone();
        
        let mut watcher = notify::recommended_watcher(move |res: std::result::Result<Event, notify::Error>| {
            if let Ok(event) = res {
                if matches!(event.kind, EventKind::Modify(_) | EventKind::Create(_) | EventKind::Remove(_)) {
                    if let Some(path) = event.paths.first() {
                        if path == &config_path {
                            let _ = change_tx.send(ConfigChange::Reloaded(Config::default()));
                        }
                    }
                }
            }
        })?;
        
        watcher.watch(&self.config_path, RecursiveMode::NonRecursive)?;
        self.watcher = Some(watcher);
        Ok(())
    }

    /// Subscribe to config changes
    pub fn subscribe(&self) -> tokio::sync::broadcast::Receiver<ConfigChange> {
        self.change_tx.subscribe()
    }

    /// Reload configuration from disk
    pub async fn reload(&self) -> Result<()> {
        let new_config = Self::load_config(&self.config_path)?;
        *self.config.write().await = new_config.clone();
        self.change_tx.send(ConfigChange::Reloaded(new_config)).ok();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_config_defaults() {
        let config = Config::default();
        assert_eq!(config.service_dir, PathBuf::from("/etc/runit/sv"));
        assert_eq!(config.log_dir, PathBuf::from("/var/log/runit"));
        assert!(config.parallel_startup);
        assert_eq!(config.max_parallel, num_cpus::get());
    }

    #[test]
    fn test_service_dir() {
        let dir = tempdir().unwrap();
        let mut svc_dir = ServiceDir::new(dir.path().to_path_buf());
        
        // Create a test service
        let svc_path = dir.path().join("test");
        std::fs::create_dir_all(&svc_path).unwrap();
        std::fs::write(svc_path.join("run"), "#!/bin/sh\necho hello\n").unwrap();
        
        svc_dir.scan().unwrap();
        assert!(svc_dir.get("test").is_some());
    }

    #[test]
    fn test_log_rotation_config() {
        let config = LogRotationConfig::default();
        assert_eq!(config.interval, RotationInterval::Daily);
        assert_eq!(config.max_size, 100 * 1024 * 1024);
        assert_eq!(config.max_files, 10);
        assert!(config.compress);
    }
}