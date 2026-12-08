//! Log rotation implementation

use crate::{LogRotationConfig, RotationInterval};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::time::interval;
use tracing::{debug, info, warn};
use flate2::write::GzEncoder;
use flate2::Compression;
use std::io::Write;
use chrono::Local;

/// Log rotator for a service
pub struct LogRotator {
    log_path: PathBuf,
    config: LogRotationConfig,
    timer_handle: Option<tokio::task::JoinHandle<()>>,
}

impl LogRotator {
    pub fn new(log_path: PathBuf, config: LogRotationConfig) -> Self {
        Self {
            log_path,
            config,
            timer_handle: None,
        }
    }

    pub async fn rotate(&mut self) -> Result<(), std::io::Error> {
        let current_log = self.log_path.join("current");
        if !current_log.exists() {
            return Ok(());
        }

        let metadata = std::fs::metadata(&current_log)?;
        if metadata.len() < self.config.max_size {
            return Ok(());
        }

        let timestamp = Local::now().format(&self.config.date_format).to_string();
        let rotated_name = format!("current.{}", timestamp);
        let rotated_path = self.log_path.join(&rotated_name);

        std::fs::rename(&current_log, &rotated_path)?;

        if self.config.compress {
            self.compress_file(&rotated_path).await?;
        }

        std::fs::File::create(&current_log)?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = std::fs::metadata(&current_log)?.permissions();
            perms.set_mode(self.config.file_mode);
            std::fs::set_permissions(&current_log, perms)?;
        }

        self.cleanup_old_files().await?;

        if let Some(script) = &self.config.post_rotate_script {
            self.run_post_rotate_script(script).await?;
        }

        info!("Rotated log for {:?}", self.log_path);
        Ok(())
    }

    async fn compress_file(&self, path: &Path) -> Result<(), std::io::Error> {
        let input = std::fs::File::open(path)?;
        let output_path = format!("{}.gz", path.display());
        let output = std::fs::File::create(&output_path)?;
        
        let mut encoder = GzEncoder::new(output, Compression::default());
        std::io::copy(&mut std::io::BufReader::new(input), &mut encoder)?;
        encoder.finish()?;
        
        std::fs::remove_file(path)?;
        Ok(())
    }

    async fn cleanup_old_files(&self) -> Result<(), std::io::Error> {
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

    async fn run_post_rotate_script(&self, script: &str) -> Result<(), std::io::Error> {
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

    pub fn start_timer(&mut self) {
        let config = self.config.clone();
        let log_path = self.log_path.clone();
        
        let handle = tokio::spawn(async move {
            let mut interval = interval(config.interval.duration().to_std().unwrap());
            
            loop {
                interval.tick().await;
                
                let current_log = log_path.join("current");
                if current_log.exists() {
                    let metadata = match std::fs::metadata(&current_log) {
                        Ok(m) => m,
                        Err(_) => continue,
                    };
                    
                    if metadata.len() >= config.max_size {
                        // Rotate
                        let timestamp = Local::now().format(&config.date_format).to_string();
                        let rotated_name = format!("current.{}", timestamp);
                        let rotated_path = log_path.join(&rotated_name);
                        
                        if std::fs::rename(&current_log, &rotated_path).is_ok() {
                            if config.compress {
                                let _ = Self::compress_file_static(&rotated_path, config.compress).await;
                            }
                            
                            let _ = std::fs::File::create(&current_log);
                            
                            #[cfg(unix)]
                            {
                                use std::os::unix::fs::PermissionsExt;
                                if let Ok(mut perms) = std::fs::metadata(&current_log).map(|m| m.permissions()) {
                                    perms.set_mode(config.file_mode);
                                    let _ = std::fs::set_permissions(&current_log, perms);
                                }
                            }
                        }
                    }
                }
            }
        });
        
        self.timer_handle = Some(handle);
    }

    async fn compress_file_static(path: &Path, compress: bool) -> Result<(), std::io::Error> {
        if !compress {
            return Ok(());
        }
        let input = std::fs::File::open(path)?;
        let output_path = format!("{}.gz", path.display());
        let output = std::fs::File::create(&output_path)?;
        
        let mut encoder = GzEncoder::new(output, Compression::default());
        std::io::copy(&mut std::io::BufReader::new(input), &mut encoder)?;
        encoder.finish()?;
        
        std::fs::remove_file(path)?;
        Ok(())
    }
}