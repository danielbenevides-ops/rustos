//! Partition management for A/B updates.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::fs;
use portable_core::{Error, Result, Hash, HashAlgorithm};
use tokio::fs;
use serde::{Deserialize, Serialize};
use crate::{PartitionId, BootloaderType};

/// Partition layout for A/B updates
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartitionLayout {
    /// Base path for partitions
    pub base_path: PathBuf,
    /// Partition A path
    pub partition_a: PathBuf,
    /// Partition B path
    pub partition_b: PathBuf,
    /// Recovery partition path (optional)
    pub recovery: Option<PathBuf>,
    /// Active partition marker (symlink or file)
    pub active_marker: PathBuf,
    /// Bootloader config path
    pub bootloader_config: Option<PathBuf>,
    /// Bootloader type
    pub bootloader: BootloaderType,
    /// Partition scheme
    pub scheme: crate::PartitionScheme,
}

impl PartitionLayout {
    pub fn new(base_path: PathBuf, bootloader: BootloaderType) -> Self {
        Self {
            partition_a: base_path.join("partition_a"),
            partition_b: base_path.join("partition_b"),
            recovery: None,
            active_marker: base_path.join("active"),
            bootloader_config: None,
            bootloader,
            base_path,
            scheme: crate::PartitionScheme::AB,
        }
    }

    pub fn with_recovery(mut self, recovery: PathBuf) -> Self {
        self.recovery = Some(recovery);
        self.scheme = crate::PartitionScheme::ABRecovery;
        self
    }

    pub fn with_bootloader_config(mut self, config: PathBuf) -> Self {
        self.bootloader_config = Some(config);
        self
    }

    pub fn with_scheme(mut self, scheme: crate::PartitionScheme) -> Self {
        self.scheme = scheme;
        self
    }

    /// Get currently active partition
    pub fn active_partition(&self) -> PartitionId {
        if self.active_marker.exists() {
            if let Ok(target) = fs::read_link(&self.active_marker) {
                if target.ends_with("partition_a") || target.file_name().and_then(|s| s.to_str()) == Some("partition_a") {
                    return PartitionId::A;
                } else if target.ends_with("partition_b") || target.file_name().and_then(|s| s.to_str()) == Some("partition_b") {
                    return PartitionId::B;
                }
            }
        }
        
        // Check for active file
        if let Ok(content) = fs::read_to_string(&self.active_marker) {
            match content.trim() {
                "A" => return PartitionId::A,
                "B" => return PartitionId::B,
                _ => {}
            }
        }

        // Default to A
        PartitionId::A
    }

    /// Get staging (inactive) partition
    pub fn staging_partition(&self) -> PartitionId {
        self.active_partition().other()
    }

    /// Get other partition
    pub fn other_partition(&self, partition: PartitionId) -> PartitionId {
        partition.other()
    }

    /// Get partition path
    pub fn partition_path(&self, partition: PartitionId) -> PathBuf {
        match partition {
            PartitionId::A => self.partition_a.clone(),
            PartitionId::B => self.partition_b.clone(),
            PartitionId::Recovery => self.recovery.clone().unwrap_or(self.partition_a.clone()),
        }
    }

    /// Set active partition atomically
    pub async fn set_active_partition(&self, partition: PartitionId) -> Result<()> {
        let target = self.partition_path(partition);
        
        // Ensure target exists
        if !target.exists() {
            return Err(Error::NotFound(format!("Partition not found: {}", target.display())));
        }

        // Atomic symlink update
        let temp_marker = self.active_marker.with_extension("tmp");
        
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            symlink(&target, &temp_marker)?;
            fs::rename(&temp_marker, &self.active_marker)?;
        }
        
        #[cfg(windows)]
        {
            // On Windows, write to file
            fs::write(&temp_marker, partition.as_str()).await?;
            fs::rename(&temp_marker, &self.active_marker)?;
        }

        // Update bootloader if configured
        if let Some(config) = &self.bootloader_config {
            self.update_bootloader(config, partition).await?;
        }

        Ok(())
    }

    /// Commit partition (make permanent in bootloader)
    pub async fn commit_partition(&self, partition: PartitionId) -> Result<()> {
        if let Some(config) = &self.bootloader_config {
            self.update_bootloader(config, partition).await?;
        }
        Ok(())
    }

    async fn update_bootloader(&self, config: &PathBuf, partition: PartitionId) -> Result<()> {
        match self.bootloader {
            BootloaderType::Grub => self.update_grub(config, partition).await,
            BootloaderType::SystemdBoot => self.update_systemd_boot(config, partition).await,
            BootloaderType::Uefi => self.update_uefi(config, partition).await,
            BootloaderType::Custom => Ok(()),
        }
    }

    async fn update_grub(&self, config: &PathBuf, partition: PartitionId) -> Result<()> {
        // Update GRUB config to boot from partition
        let partition_path = self.partition_path(partition);
        let grub_env = partition_path.join("boot/grub/grubenv");
        
        if grub_env.exists() {
            // Use grub-editenv to set saved_entry
            let output = tokio::process::Command::new("grub-editenv")
                .args([grub_env.to_str().unwrap(), "set", "saved_entry=0"])
                .output()
                .await
                .map_err(|e| Error::Internal(format!("Failed to update GRUB: {}", e)))?;
            
            if !output.status.success() {
                return Err(Error::Internal(format!("GRUB update failed: {}", String::from_utf8_lossy(&output.stderr))));
            }
        }
        
        Ok(())
    }

    async fn update_systemd_boot(&self, config: &PathBuf, partition: PartitionId) -> Result<()> {
        // Update systemd-boot loader entry
        let partition_path = self.partition_path(partition);
        let loader_entry = partition_path.join("boot/loader/entries/linux.conf");
        
        if loader_entry.exists() {
            // Read and update entry
            let content = fs::read_to_string(&loader_entry).await?;
            let updated = content.replace(
                "options ",
                &format!("options root={} ", partition_path.display())
            );
            fs::write(&loader_entry, updated).await?;
        }
        
        Ok(())
    }

    async fn update_uefi(&self, config: &PathBuf, partition: PartitionId) -> Result<()> {
        // Update UEFI boot variables using efibootmgr
        let partition_path = self.partition_path(partition);
        
        let output = tokio::process::Command::new("efibootmgr")
            .args(["-n", "0001"]) // Set next boot to entry 1
            .output()
            .await
            .map_err(|e| Error::Internal(format!("Failed to run efibootmgr: {}", e)))?;
        
        if !output.status.success() {
            return Err(Error::Internal(format!("efibootmgr failed: {}", String::from_utf8_lossy(&output.stderr))));
        }
        
        Ok(())
    }

    /// Initialize partitions
    pub async fn initialize(&self) -> Result<()> {
        fs::create_dir_all(&self.partition_a).await?;
        fs::create_dir_all(&self.partition_b).await?;
        
        if let Some(recovery) = &self.recovery {
            fs::create_dir_all(recovery).await?;
        }

        // Set default active partition to A
        if !self.active_marker.exists() {
            self.set_active_partition(PartitionId::A).await?;
        }

        Ok(())
    }

    /// Get partition info
    pub fn get_partition_info(&self, partition: PartitionId) -> Result<PartitionInfo> {
        let path = self.partition_path(partition);
        
        if !path.exists() {
            return Err(Error::NotFound(format!("Partition not found: {}", path.display())));
        }

        let metadata = fs::metadata(&path)?;
        let active = partition == self.active_partition();

        Ok(PartitionInfo {
            id: partition,
            path: path.clone(),
            size: self.get_partition_size(&path)?,
            used: self.get_partition_used(&path)?,
            free: self.get_partition_free(&path)?,
            filesystem: self.get_filesystem(&path)?,
            label: None,
            uuid: None,
            active,
            bootable: true,
        })
    }

    fn get_partition_size(&self, path: &Path) -> Result<u64> {
        #[cfg(unix)]
        {
            use nix::sys::statvfs::statvfs;
            let stat = statvfs(path)?;
            Ok(stat.blocks() * stat.fragment_size())
        }
        #[cfg(not(unix))]
        {
            Ok(0)
        }
    }

    fn get_partition_used(&self, path: &Path) -> Result<u64> {
        #[cfg(unix)]
        {
            use nix::sys::statvfs::statvfs;
            let stat = statvfs(path)?;
            Ok((stat.blocks() - stat.blocks_free()) * stat.fragment_size())
        }
        #[cfg(not(unix))]
        {
            Ok(0)
        }
    }

    fn get_partition_free(&self, path: &Path) -> Result<u64> {
        #[cfg(unix)]
        {
            use nix::sys::statvfs::statvfs;
            let stat = statvfs(path)?;
            Ok(stat.blocks_free() * stat.fragment_size())
        }
        #[cfg(not(unix))]
        {
            Ok(0)
        }
    }

    fn get_filesystem(&self, path: &Path) -> Result<String> {
        #[cfg(unix)]
        {
            use nix::sys::statvfs::statvfs;
            let stat = statvfs(path)?;
            // This is a simplification - real implementation would read /proc/mounts
            Ok("ext4".to_string())
        }
        #[cfg(not(unix))]
        {
            Ok("unknown".to_string())
        }
    }
}

/// Partition information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartitionInfo {
    pub id: PartitionId,
    pub path: PathBuf,
    pub size: u64,
    pub used: u64,
    pub free: u64,
    pub filesystem: String,
    pub label: Option<String>,
    pub uuid: Option<String>,
    pub active: bool,
    pub bootable: bool,
}

/// Partition manager for creating and managing partitions
pub struct PartitionManager {
    layout: PartitionLayout,
}

impl PartitionManager {
    pub fn new(layout: PartitionLayout) -> Self {
        Self { layout }
    }

    pub fn layout(&self) -> &PartitionLayout {
        &self.layout
    }

    /// Create partition image from package
    pub async fn create_partition_image(&self, package: &crate::Package, partition: PartitionId) -> Result<()> {
        let partition_path = self.layout.partition_path(partition);
        
        // Extract package to partition
        // This is simplified - real implementation would handle the package format
        fs::create_dir_all(&partition_path).await?;
        
        // Write package data
        let package_path = partition_path.join("package.portable");
        fs::write(&package_path, &package.data).await?;
        
        // Write metadata
        let meta_path = partition_path.join("metadata.json");
        let meta_json = serde_json::to_vec_pretty(&package.metadata)?;
        fs::write(meta_path, meta_json).await?;

        Ok(())
    }

    /// Verify partition integrity
    pub async fn verify_partition(&self, partition: PartitionId) -> Result<bool> {
        let partition_path = self.layout.partition_path(partition);
        
        if !partition_path.exists() {
            return Ok(false);
        }

        // Check package exists
        let package_path = partition_path.join("package.portable");
        if !package_path.exists() {
            return Ok(false);
        }

        // Verify hash
        let meta_path = partition_path.join("metadata.json");
        if meta_path.exists() {
            let meta_json = fs::read_to_string(&meta_path).await?;
            let metadata: crate::PackageMetadata = serde_json::from_str(&meta_json)?;
            
            let package_data = fs::read(&package_path).await?;
            let hash = Hash::compute(&package_data, HashAlgorithm::Blake3);
            
            if hash != metadata.hash {
                return Ok(false);
            }
        }

        Ok(true)
    }

    /// Get available space in partition
    pub async fn get_available_space(&self, partition: PartitionId) -> Result<u64> {
        let info = self.layout.get_partition_info(partition)?;
        Ok(info.free)
    }

    /// Check if partition has enough space
    pub async fn has_space(&self, partition: PartitionId, required: u64) -> Result<bool> {
        let available = self.get_available_space(partition).await?;
        Ok(available >= required)
    }

    /// Clean partition (remove all data)
    pub async fn clean_partition(&self, partition: PartitionId) -> Result<()> {
        let partition_path = self.layout.partition_path(partition);
        
        if partition_path.exists() {
            fs::remove_dir_all(&partition_path).await?;
            fs::create_dir_all(&partition_path).await?;
        }

        Ok(())
    }
}