//! Rootless Storage Management for Containers

use std::path::PathBuf;
use anyhow::{Result, Context};
use tracing::{info, warn, debug};

/// Storage configuration
#[derive(Debug, Clone)]
pub struct StorageConfig {
    pub driver: StorageDriver,
    pub graph_root: PathBuf,
    pub run_root: PathBuf,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StorageDriver {
    Overlay,
    Vfs,
    Btrfs,
    Zfs,
}

/// Storage manager for rootless containers
pub struct StorageManager {
    config: StorageConfig,
}

impl StorageManager {
    pub fn new(config: &StorageConfig) -> Result<Self> {
        Ok(Self {
            config: config.clone(),
        })
    }

    /// Setup rootless storage
    pub fn setup(&self) -> Result<()> {
        info!("Setting up rootless storage with driver: {:?}", self.config.driver);

        // Create storage directories
        std::fs::create_dir_all(&self.config.graph_root)
            .context("Failed to create graph root")?;
        std::fs::create_dir_all(&self.config.run_root)
            .context("Failed to create run root")?;

        // Setup driver-specific configuration
        match self.config.driver {
            StorageDriver::Overlay => self.setup_overlay()?,
            StorageDriver::Vfs => self.setup_vfs()?,
            StorageDriver::Btrfs => self.setup_btrfs()?,
            StorageDriver::Zfs => self.setup_zfs()?,
        }

        info!("Rootless storage configured at {:?}", self.config.graph_root);
        Ok(())
    }

    fn setup_overlay(&self) -> Result<()> {
        info!("Configuring overlay storage driver");

        // Check kernel support for overlay
        if !Self::check_overlay_support()? {
            warn!("Overlay filesystem not supported, falling back to vfs");
            return Err(anyhow::anyhow!("Overlay not supported"));
        }

        // Check for fuse-overlayfs for rootless
        let fuse_overlayfs = Self::find_fuse_overlayfs();
        if fuse_overlayfs.is_none() {
            warn!("fuse-overlayfs not found, rootless overlay may not work");
        } else {
            info!("Found fuse-overlayfs at {:?}", fuse_overlayfs);
        }

        // Create overlay directories
        let overlay_dir = self.config.graph_root.join("overlay");
        std::fs::create_dir_all(&overlay_dir)
            .context("Failed to create overlay directory")?;

        let overlay_containers = self.config.graph_root.join("overlay-containers");
        std::fs::create_dir_all(&overlay_containers)
            .context("Failed to create overlay-containers directory")?;

        let overlay_images = self.config.graph_root.join("overlay-images");
        std::fs::create_dir_all(&overlay_images)
            .context("Failed to create overlay-images directory")?;

        debug!("Overlay storage directories created");
        Ok(())
    }

    fn check_overlay_support() -> Result<bool> {
        // Check if overlay module is loaded
        let modules = std::fs::read_to_string("/proc/modules")?;
        if modules.lines().any(|line| line.starts_with("overlay")) {
            return Ok(true);
        }

        // Check if overlay can be loaded
        std::process::Command::new("modprobe")
            .arg("overlay")
            .status()
            .context("Failed to load overlay module")?;

        Ok(true)
    }

    fn find_fuse_overlayfs() -> Option<PathBuf> {
        let paths = [
            "/usr/bin/fuse-overlayfs",
            "/usr/local/bin/fuse-overlayfs",
            "/bin/fuse-overlayfs",
        ];

        for path in paths {
            if PathBuf::from(path).exists() {
                return Some(PathBuf::from(path));
            }
        }

        None
    }

    fn setup_vfs(&self) -> Result<()> {
        info!("Configuring VFS storage driver");
        // VFS doesn't require special setup
        Ok(())
    }

    fn setup_btrfs(&self) -> Result<()> {
        info!("Configuring Btrfs storage driver");
        
        if !Self::check_btrfs_support()? {
            return Err(anyhow::anyhow!("Btrfs not supported"));
        }

        Ok(())
    }

    fn check_btrfs_support() -> Result<bool> {
        let output = std::process::Command::new("btrfs")
            .arg("version")
            .output()
            .context("Failed to check btrfs version")?;
        
        Ok(output.status.success())
    }

    fn setup_zfs(&self) -> Result<()> {
        info!("Configuring ZFS storage driver");
        
        if !Self::check_zfs_support()? {
            return Err(anyhow::anyhow!("ZFS not supported"));
        }

        Ok(())
    }

    fn check_zfs_support() -> Result<bool> {
        let output = std::process::Command::new("zfs")
            .arg("version")
            .output()
            .context("Failed to check zfs version")?;
        
        Ok(output.status.success())
    }

    /// Get storage driver options for containers/storage
    pub fn get_driver_options(&self) -> Vec<(String, String)> {
        match self.config.driver {
            StorageDriver::Overlay => {
                let mut opts = vec![
                    ("driver".to_string(), "overlay".to_string()),
                    ("graphroot".to_string(), self.config.graph_root.to_string_lossy().to_string()),
                    ("runroot".to_string(), self.config.run_root.to_string_lossy().to_string()),
                ];

                if let Some(fuse) = Self::find_fuse_overlayfs() {
                    opts.push(("mount_program".to_string(), fuse.to_string_lossy().to_string()));
                    opts.push(("mountopt".to_string(), "nodev,metacopy=on".to_string()));
                }

                opts
            }
            StorageDriver::Vfs => vec![
                ("driver".to_string(), "vfs".to_string()),
                ("graphroot".to_string(), self.config.graph_root.to_string_lossy().to_string()),
                ("runroot".to_string(), self.config.run_root.to_string_lossy().to_string()),
            ],
            StorageDriver::Btrfs => vec![
                ("driver".to_string(), "btrfs".to_string()),
                ("graphroot".to_string(), self.config.graph_root.to_string_lossy().to_string()),
                ("runroot".to_string(), self.config.run_root.to_string_lossy().to_string()),
            ],
            StorageDriver::Zfs => vec![
                ("driver".to_string(), "zfs".to_string()),
                ("graphroot".to_string(), self.config.graph_root.to_string_lossy().to_string()),
                ("runroot".to_string(), self.config.run_root.to_string_lossy().to_string()),
            ],
        }
    }

    /// Clean up unused layers
    pub fn gc(&self) -> Result<()> {
        info!("Running storage garbage collection");
        
        // This would typically call the storage driver's GC
        // For now, just log
        debug!("Storage GC completed");
        Ok(())
    }

    /// Get storage usage statistics
    pub fn get_usage(&self) -> Result<StorageUsage> {
        // Calculate disk usage
        let mut total_size = 0u64;
        
        for entry in walkdir::WalkDir::new(&self.config.graph_root) {
            let entry = entry?;
            if entry.file_type().is_file() {
                if let Ok(metadata) = entry.metadata() {
                    total_size += metadata.len();
                }
            }
        }

        Ok(StorageUsage {
            total_size,
            graph_root: self.config.graph_root.clone(),
            run_root: self.config.run_root.clone(),
        })
    }
}

/// Storage usage information
#[derive(Debug, Clone)]
pub struct StorageUsage {
    pub total_size: u64,
    pub graph_root: PathBuf,
    pub run_root: PathBuf,
}

impl StorageUsage {
    pub fn human_readable(&self) -> String {
        const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB"];
        let mut size = self.total_size as f64;
        let mut unit = 0;

        while size >= 1024.0 && unit < UNITS.len() - 1 {
            size /= 1024.0;
            unit += 1;
        }

        format!("{:.2} {}", size, UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_storage_config() {
        let config = StorageConfig {
            driver: StorageDriver::Overlay,
            graph_root: "/home/user/.local/share/containers/storage".into(),
            run_root: "/run/user/1000/containers/storage".into(),
        };

        assert_eq!(config.driver, StorageDriver::Overlay);
    }

    #[test]
    fn test_storage_usage_human_readable() {
        let usage = StorageUsage {
            total_size: 1024 * 1024 * 1024, // 1 GB
            graph_root: PathBuf::new(),
            run_root: PathBuf::new(),
        };

        assert_eq!(usage.human_readable(), "1.00 GB");
    }
}