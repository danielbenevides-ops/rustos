//! svlogd implementation

use crate::{LogRotationConfig, RotationInterval};
use std::path::{Path, PathBuf};
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use flate2::write::GzEncoder;
use flate2::Compression;
use anyhow::Result;
use chrono::Local;
use tracing::{info, warn};

/// svlogd-compatible log daemon
pub struct Svlogd {
    log_path: PathBuf,
    config: LogRotationConfig,
    current_file: Option<File>,
}

impl Svlogd {
    pub fn new(log_path: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&log_path)?;
        
        let current_log = log_path.join("current");
        let current_file = File::create(&current_log)?;
        
        Ok(Self {
            log_path,
            config: LogRotationConfig::default(),
            current_file: Some(current_file),
        })
    }

    pub fn with_config(log_path: PathBuf, config: LogRotationConfig) -> Result<Self> {
        std::fs::create_dir_all(&log_path)?;
        
        let current_log = log_path.join("current");
        let current_file = File::create(&current_log)?;
        
        Ok(Self {
            log_path,
            config,
            current_file: Some(current_file),
        })
    }

    pub fn log(&mut self, line: &str) -> Result<()> {
        if let Some(file) = &mut self.current_file {
            let timestamp = Local::now().format("%Y-%m-%d %H:%M:%S%.3f").to_string();
            let log_line = format!("{} {}\n", timestamp, line);
            
            file.write_all(log_line.as_bytes())?;
            file.flush()?;
            
            // Check rotation
            let metadata = file.metadata()?;
            if metadata.len() > self.config.max_size {
                self.rotate().await?;
            }
        }
        Ok(())
    }

    async fn rotate(&mut self) -> Result<()> {
        let current_log = self.log_path.join("current");
        
        self.current_file.as_mut().unwrap().flush()?;
        self.current_file = None;
        
        let timestamp = Local::now().format(&self.config.date_format).to_string();
        let rotated_name = format!("current.{}", timestamp);
        let rotated_path = self.log_path.join(&rotated_name);
        
        std::fs::rename(&current_log, &rotated_path)?;
        
        if self.config.compress {
            let input = File::open(&rotated_path)?;
            let output_path = format!("{}.gz", rotated_path.display());
            let output = File::create(&output_path)?;
            
            let mut encoder = GzEncoder::new(output, Compression::default());
            std::io::copy(&mut BufReader::new(input), &mut encoder)?;
            encoder.finish()?;
            
            std::fs::remove_file(&rotated_path)?;
        }
        
        let new_file = File::create(&current_log)?;
        self.current_file = Some(new_file);
        
        // Cleanup old
        self.cleanup_old().await?;
        
        Ok(())
    }

    async fn cleanup_old(&self) -> Result<()> {
        let mut files: Vec<_> = std::fs::read_dir(&self.log_path)?
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false))
            .filter(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                name.starts_with("current.")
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
}

/// Svlogd configuration
#[derive(Debug, Clone)]
pub struct SvlogdConfig {
    pub log_path: PathBuf,
    pub rotation_config: LogRotationConfig,
    pub prefix: Option<String>,
    pub filter: Option<String>,
}

impl Default for SvlogdConfig {
    fn default() -> Self {
        Self {
            log_path: PathBuf::from("/var/log/runit"),
            rotation_config: LogRotationConfig::default(),
            prefix: None,
            filter: None,
        }
    }
}