//! Log rotation and svlogd for runit services

pub mod rotation;
pub mod svlogd;
pub mod config;

pub use rotation::{LogRotator, RotationInterval};
pub use svlogd::{Svlogd, SvlogdConfig};
pub use config::{LogConfig, LogRotationConfig};

use runit_core::{Error, Result, Service};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{debug, info, warn};
use chrono::{DateTime, Utc};
use flate2::write::GzEncoder;
use flate2::Compression;
use std::io::Write;

/// Main log manager for runit
pub struct LogManager {
    /// Log directory root
    log_root: PathBuf,
    /// Rotation configuration
    rotation_config: LogRotationConfig,
    /// Active log rotators per service
    rotators: Arc<RwLock<std::collections::HashMap<String, LogRotator>>>,
    /// svlogd instances
    svlogd_instances: Arc<RwLock<std::collections::HashMap<String, Svlogd>>>,
}

impl LogManager {
    /// Create a new log manager
    pub fn new(log_root: PathBuf, rotation_config: LogRotationConfig) -> Self {
        Self {
            log_root,
            rotation_config,
            rotators: Arc::new(RwLock::new(std::collections::HashMap::new())),
            svlogd_instances: Arc::new(RwLock::new(std::collections::HashMap::new())),
        }
    }

    /// Initialize logging for a service
    pub async fn init_service_logs(&self, service: &Service) -> Result<PathBuf> {
        let log_path = self.log_root.join(&service.name);
        std::fs::create_dir_all(&log_path)?;

        // Create current log file
        let current_log = log_path.join("current");
        if !current_log.exists() {
            std::fs::File::create(&current_log)?;
        }

        // Initialize rotator
        let rotator = LogRotator::new(log_path.clone(), self.rotation_config.clone());
        self.rotators.write().await.insert(service.name.clone(), rotator);

        // Initialize svlogd if configured
        if service.run.stdout == runit_core::StdioConfig::Journal 
            || service.run.stderr == runit_core::StdioConfig::Journal {
            let svlogd = Svlogd::new(log_path.clone())?;
            self.svlogd_instances.write().await.insert(service.name.clone(), svlogd);
        }

        info!("Initialized logs for service: {} at {:?}", service.name, log_path);
        Ok(log_path)
    }

    /// Rotate logs for a service
    pub async fn rotate_service_logs(&self, service: &str) -> Result<()> {
        let mut rotators = self.rotators.write().await;
        if let Some(rotator) = rotators.get_mut(service) {
            rotator.rotate().await?;
        }
        Ok(())
    }

    /// Clean up logs for a service
    pub async fn cleanup_service_logs(&self, service: &str) -> Result<()> {
        let log_path = self.log_root.join(service);
        if log_path.exists() {
            std::fs::remove_dir_all(&log_path)?;
            info!("Cleaned up logs for service: {}", service);
        }
        
        self.rotators.write().await.remove(service);
        self.svlogd_instances.write().await.remove(service);
        
        Ok(())
    }

    /// Get log path for a service
    pub fn service_log_path(&self, service: &str) -> PathBuf {
        self.log_root.join(service)
    }

    /// Rotate all logs (called by timer)
    pub async fn rotate_all(&self) -> Result<()> {
        let rotators = self.rotators.read().await;
        for (service, rotator) in rotators.iter() {
            if let Err(e) = rotator.rotate().await {
                warn!("Failed to rotate logs for {}: {}", service, e);
            }
        }
        Ok(())
    }
}

/// Log rotation configuration
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct LogRotationConfig {
    /// Rotation interval
    #[serde(default = "default_interval")]
    pub interval: RotationInterval,
    /// Maximum log file size in bytes
    #[serde(default = "default_max_size")]
    pub max_size: u64,
    /// Maximum number of rotated files to keep
    #[serde(default = "default_max_files")]
    pub max_files: u32,
    /// Compress rotated files
    #[serde(default = "default_true")]
    pub compress: bool,
    /// Create missing log files
    #[serde(default = "default_true")]
    pub create: bool,
    /// File permissions (octal)
    #[serde(default = "default_file_mode")]
    pub file_mode: u32,
    /// Directory permissions (octal)
    #[serde(default = "default_dir_mode")]
    pub dir_mode: u32,
    /// Post-rotation script
    #[serde(default)]
    pub post_rotate_script: Option<String>,
    /// Date format for rotated files
    #[serde(default = "default_date_format")]
    pub date_format: String,
}

fn default_interval() -> RotationInterval {
    RotationInterval::Daily
}

fn default_max_size() -> u64 {
    100 * 1024 * 1024 // 100MB
}

fn default_max_files() -> u32 {
    10
}

fn default_true() -> bool {
    true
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
            interval: default_interval(),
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RotationInterval {
    Hourly,
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

impl RotationInterval {
    /// Get the duration for this interval
    pub fn duration(&self) -> chrono::Duration {
        match self {
            RotationInterval::Hourly => chrono::Duration::hours(1),
            RotationInterval::Daily => chrono::Duration::days(1),
            RotationInterval::Weekly => chrono::Duration::weeks(1),
            RotationInterval::Monthly => chrono::Duration::days(30),
            RotationInterval::Yearly => chrono::Duration::days(365),
        }
    }
}

/// Log rotator for a single service
pub struct LogRotator {
    /// Log directory path
    log_path: PathBuf,
    /// Rotation configuration
    config: LogRotationConfig,
}

impl LogRotator {
    /// Create a new log rotator
    pub fn new(log_path: PathBuf, config: LogRotationConfig) -> Self {
        Self { log_path, config }
    }

    /// Rotate the current log file
    pub async fn rotate(&mut self) -> Result<()> {
        let current_log = self.log_path.join("current");
        if !current_log.exists() {
            return Ok(());
        }

        // Check size
        let metadata = std::fs::metadata(&current_log)?;
        if metadata.len() < self.config.max_size {
            return Ok(());
        }

        // Generate rotated filename
        let timestamp = chrono::Local::now().format(&self.config.date_format).to_string();
        let rotated_name = format!("current.{}", timestamp);
        let rotated_path = self.log_path.join(&rotated_name);

        // Rotate
        std::fs::rename(&current_log, &rotated_path)?;

        // Compress if enabled
        if self.config.compress {
            self.compress_file(&rotated_path).await?;
        }

        // Create new current file
        std::fs::File::create(&current_log)?;

        // Set permissions
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = std::fs::metadata(&current_log)?.permissions();
            perms.set_mode(self.config.file_mode);
            std::fs::set_permissions(&current_log, perms)?;
        }

        // Clean old files
        self.cleanup_old_files().await?;

        // Run post-rotate script if configured
        if let Some(script) = &self.config.post_rotate_script {
            self.run_post_rotate_script(script).await?;
        }

        info!("Rotated log for {:?}", self.log_path);
        Ok(())
    }

    async fn compress_file(&self, path: &Path) -> Result<()> {
        let input = std::fs::File::open(path)?;
        let output_path = format!("{}.gz", path.display());
        let output = std::fs::File::create(&output_path)?;
        
        let mut encoder = GzEncoder::new(output, Compression::default());
        std::io::copy(&mut std::io::BufReader::new(input), &mut encoder)?;
        encoder.finish()?;
        
        std::fs::remove_file(path)?;
        Ok(())
    }

    async fn cleanup_old_files(&self) -> Result<()> {
        let mut files: Vec<_> = std::fs::read_dir(&self.log_path)?
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false))
            .filter(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                name.starts_with("current.") && (name.ends_with(".gz") || !name.contains(".gz"))
            })
            .collect();

        files.sort_by_key(|e| e.metadata().ok().and_then(|m| m.modified().ok()));

        while files.len() > self.config.max_files as usize {
            if let Some(oldest) = files.first() {
                std::fs::remove_file(oldest.path())?;
                files.remove(0);
            } else {
                break;
            }
        }
        Ok(())
    }

    async fn run_post_rotate_script(&self, script: &str) -> Result<()> {
        let output = tokio::process::Command::new("sh")
            .arg("-c")
            .arg(script)
            .current_dir(&self.log_path)
            .output()
            .await?;
        
        if !output.status.success() {
            warn!("Post-rotate script failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_log_rotator() {
        let dir = tempdir().unwrap();
        let log_path = dir.path().join("test-service");
        std::fs::create_dir_all(&log_path).unwrap();
        
        let current_log = log_path.join("current");
        std::fs::write(&current_log, "test log line\n").unwrap();

        let config = LogRotationConfig {
            max_size: 10, // Very small to trigger rotation
            ..Default::default()
        };

        let mut rotator = LogRotator::new(log_path, config);
        rotator.rotate().await.unwrap();

        // Check rotated file exists
        let rotated_files: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().starts_with("current."))
            .collect();
        
        assert!(!rotated_files.is_empty());
    }
}