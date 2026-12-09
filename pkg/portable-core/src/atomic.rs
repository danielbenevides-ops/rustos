//! Atomic updates with A/B partitions and rollback support.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};
use crate::{Error, Result, Hash, HashAlgorithm};

/// Atomic update manager
#[derive(Debug, Clone)]
pub struct AtomicUpdate {
    /// Update ID
    pub id: String,
    /// Target package name
    pub package: String,
    /// New version
    pub new_version: String,
    /// Current version
    pub current_version: String,
    /// Partition layout
    pub layout: PartitionLayout,
    /// Active partition
    pub active_partition: PartitionId,
    /// Staging partition
    pub staging_partition: PartitionId,
    /// Update state
    pub state: UpdateState,
    /// Start time
    pub started: DateTime<Utc>,
    /// Completion time
    pub completed: Option<DateTime<Utc>>,
    /// Error message (if failed)
    pub error: Option<String>,
    /// Rollback manager
    pub rollback: RollbackManager,
}

impl AtomicUpdate {
    pub fn new(package: String, new_version: String, current_version: String, layout: PartitionLayout) -> Self {
        let active = layout.active_partition();
        let staging = layout.staging_partition();
        
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            package,
            new_version,
            current_version,
            layout,
            active_partition: active,
            staging_partition: staging,
            state: UpdateState::Pending,
            started: Utc::now(),
            completed: None,
            error: None,
            rollback: RollbackManager::new(),
        }
    }

    /// Prepare update (download, verify, stage)
    pub async fn prepare(&mut self, package_data: &[u8]) -> Result<()> {
        self.state = UpdateState::Preparing;
        
        // Verify package hash
        let hash = Hash::compute(package_data, HashAlgorithm::Blake3);
        
        // Write to staging partition
        let staging_path = self.layout.partition_path(self.staging_partition);
        self.write_partition(staging_path.clone(), package_data).await?;
        
        // Verify written data
        let written = std::fs::read(&staging_path)?;
        let written_hash = Hash::compute(&written, HashAlgorithm::Blake3);
        if written_hash != hash {
            return Err(Error::checksum_mismatch(hash.to_hex(), written_hash.to_hex()));
        }
        
        // Record rollback point
        self.rollback.record_point(RollbackPoint::PreSwitch {
            active_partition: self.active_partition,
            staging_partition: self.staging_partition,
            package_hash: hash,
        });
        
        self.state = UpdateState::Prepared;
        Ok(())
    }

    /// Switch to new partition (atomic)
    pub async fn switch(&mut self) -> Result<()> {
        self.state = UpdateState::Switching;
        
        // Atomic switch: update bootloader/symlink
        self.layout.set_active_partition(self.staging_partition).await?;
        
        // Record rollback point
        self.rollback.record_point(RollbackPoint::PostSwitch {
            old_active: self.active_partition,
            new_active: self.staging_partition,
        });
        
        // Update state
        self.active_partition = self.staging_partition;
        self.staging_partition = self.layout.other_partition(self.active_partition);
        
        self.state = UpdateState::Switched;
        Ok(())
    }

    /// Verify new partition works
    pub async fn verify(&mut self) -> Result<bool> {
        self.state = UpdateState::Verifying;
        
        // Run health checks on new partition
        let healthy = self.health_check().await?;
        
        if healthy {
            self.state = UpdateState::Verified;
            self.rollback.record_point(RollbackPoint::Verified);
        } else {
            self.state = UpdateState::VerificationFailed;
        }
        
        Ok(healthy)
    }

    /// Commit update (make permanent)
    pub async fn commit(&mut self) -> Result<()> {
        self.state = UpdateState::Committing;
        
        // Clean up old partition (optional)
        // Update bootloader config permanently
        self.layout.commit_partition(self.active_partition).await?;
        
        self.state = UpdateState::Committed;
        self.completed = Some(Utc::now());
        self.rollback.record_point(RollbackPoint::Committed);
        
        Ok(())
    }

    /// Rollback to previous version
    pub async fn rollback(&mut self) -> Result<()> {
        self.state = UpdateState::RollingBack;
        
        self.rollback.rollback(&self.layout).await?;
        
        // Swap partitions back
        std::mem::swap(&mut self.active_partition, &mut self.staging_partition);
        self.layout.set_active_partition(self.active_partition).await?;
        
        self.state = UpdateState::RolledBack;
        self.completed = Some(Utc::now());
        Ok(())
    }

    /// Health check for active partition
    async fn health_check(&self) -> Result<bool> {
        // Check partition is readable
        let active_path = self.layout.partition_path(self.active_partition);
        if !active_path.exists() {
            return Ok(false);
        }
        
        // Could run package-specific health checks here
        // e.g., verify executable runs, check config files, etc.
        
        Ok(true)
    }

    async fn write_partition(&self, path: PathBuf, data: &[u8]) -> Result<()> {
        // Write atomically using temp file + rename
        let temp_path = path.with_extension("tmp");
        std::fs::write(&temp_path, data)?;
        std::fs::rename(temp_path, path)?;
        Ok(())
    }
}

/// Update state
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UpdateState {
    Pending,
    Preparing,
    Prepared,
    Switching,
    Switched,
    Verifying,
    Verified,
    VerificationFailed,
    Committing,
    Committed,
    RollingBack,
    RolledBack,
    Failed,
}

/// Partition identifier
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PartitionId {
    A,
    B,
    Recovery,
}

impl PartitionId {
    pub fn other(&self) -> Self {
        match self {
            PartitionId::A => PartitionId::B,
            PartitionId::B => PartitionId::A,
            PartitionId::Recovery => PartitionId::A,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            PartitionId::A => "A",
            PartitionId::B => "B",
            PartitionId::Recovery => "recovery",
        }
    }
}

/// Partition layout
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
        }
    }

    pub fn with_recovery(mut self, recovery: PathBuf) -> Self {
        self.recovery = Some(recovery);
        self
    }

    pub fn with_bootloader_config(mut self, config: PathBuf) -> Self {
        self.bootloader_config = Some(config);
        self
    }

    pub fn active_partition(&self) -> PartitionId {
        // Read active marker
        if self.active_marker.exists() {
            if let Ok(target) = std::fs::read_link(&self.active_marker) {
                if target.ends_with("partition_a") {
                    return PartitionId::A;
                } else if target.ends_with("partition_b") {
                    return PartitionId::B;
                }
            }
        }
        // Default to A
        PartitionId::A
    }

    pub fn staging_partition(&self) -> PartitionId {
        self.active_partition().other()
    }

    pub fn other_partition(&self, partition: PartitionId) -> PartitionId {
        partition.other()
    }

    pub fn partition_path(&self, partition: PartitionId) -> PathBuf {
        match partition {
            PartitionId::A => self.partition_a.clone(),
            PartitionId::B => self.partition_b.clone(),
            PartitionId::Recovery => self.recovery.clone().unwrap_or(self.partition_a.clone()),
        }
    }

    pub async fn set_active_partition(&self, partition: PartitionId) -> Result<()> {
        let target = self.partition_path(partition);
        
        // Atomic symlink update
        let temp_marker = self.active_marker.with_extension("tmp");
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&target, &temp_marker)?;
        }
        #[cfg(not(unix))]
        {
            // On Windows, copy the marker file instead
            std::fs::copy(&target, &temp_marker)?;
        }
        std::fs::rename(&temp_marker, &self.active_marker)?;
        
        // Update bootloader if needed
        if let Some(config) = &self.bootloader_config {
            self.update_bootloader(config, partition).await?;
        }
        
        Ok(())
    }

    pub async fn commit_partition(&self, partition: PartitionId) -> Result<()> {
        // Make the switch permanent in bootloader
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
            BootloaderType::Custom => Ok(()), // User handles
        }
    }

    async fn update_grub(&self, config: &PathBuf, partition: PartitionId) -> Result<()> {
        // Update GRUB config to boot from partition
        // This is simplified - real implementation would parse/update grub.cfg
        Ok(())
    }

    async fn update_systemd_boot(&self, config: &PathBuf, partition: PartitionId) -> Result<()> {
        // Update systemd-boot loader entry
        Ok(())
    }

    async fn update_uefi(&self, config: &PathBuf, partition: PartitionId) -> Result<()> {
        // Update UEFI boot variables
        Ok(())
    }
}

/// Bootloader type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BootloaderType {
    Grub,
    SystemdBoot,
    Uefi,
    Custom,
}

/// Rollback point
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RollbackPoint {
    PreSwitch {
        active_partition: PartitionId,
        staging_partition: PartitionId,
        package_hash: Hash,
    },
    PostSwitch {
        old_active: PartitionId,
        new_active: PartitionId,
    },
    Verified,
    Committed,
}

/// Rollback manager
#[derive(Debug, Clone)]
pub struct RollbackManager {
    points: Vec<RollbackPoint>,
    max_points: usize,
}

impl RollbackManager {
    pub fn new() -> Self {
        Self {
            points: Vec::new(),
            max_points: 10,
        }
    }

    pub fn with_max_points(mut self, max: usize) -> Self {
        self.max_points = max;
        self
    }

    pub fn record_point(&mut self, point: RollbackPoint) {
        self.points.push(point);
        if self.points.len() > self.max_points {
            self.points.remove(0);
        }
    }

    pub fn can_rollback(&self) -> bool {
        !self.points.is_empty()
    }

    pub fn latest_point(&self) -> Option<&RollbackPoint> {
        self.points.last()
    }

    pub async fn rollback(&self, layout: &PartitionLayout) -> Result<()> {
        // Find the last PreSwitch point
        for point in self.points.iter().rev() {
            if let RollbackPoint::PreSwitch { active_partition, .. } = point {
                layout.set_active_partition(*active_partition).await?;
                return Ok(());
            }
        }
        Err(Error::Rollback("No rollback point available".into()))
    }

    pub fn clear(&mut self) {
        self.points.clear();
    }
}

impl Default for RollbackManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Partition info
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

/// Bootloader abstraction
#[derive(Debug, Clone)]
pub struct Bootloader {
    pub bootloader_type: BootloaderType,
    pub config_path: PathBuf,
    pub esp_path: Option<PathBuf>, // EFI System Partition
}

impl Bootloader {
    pub fn new(bootloader_type: BootloaderType, config_path: PathBuf) -> Self {
        Self {
            bootloader_type,
            config_path,
            esp_path: None,
        }
    }

    pub fn with_esp(mut self, esp_path: PathBuf) -> Self {
        self.esp_path = Some(esp_path);
        self
    }

    pub fn get_boot_entries(&self) -> Result<Vec<BootEntry>> {
        match self.bootloader_type {
            BootloaderType::Grub => self.read_grub_entries(),
            BootloaderType::SystemdBoot => self.read_systemd_boot_entries(),
            BootloaderType::Uefi => self.read_uefi_entries(),
            BootloaderType::Custom => Ok(Vec::new()),
        }
    }

    pub fn set_default_entry(&self, entry_id: &str) -> Result<()> {
        match self.bootloader_type {
            BootloaderType::Grub => self.set_grub_default(entry_id),
            BootloaderType::SystemdBoot => self.set_systemd_boot_default(entry_id),
            BootloaderType::Uefi => self.set_uefi_default(entry_id),
            BootloaderType::Custom => Ok(()),
        }
    }

    fn read_grub_entries(&self) -> Result<Vec<BootEntry>> {
        // Parse grub.cfg
        Ok(Vec::new())
    }

    fn read_systemd_boot_entries(&self) -> Result<Vec<BootEntry>> {
        // Read loader/entries/*.conf
        Ok(Vec::new())
    }

    fn read_uefi_entries(&self) -> Result<Vec<BootEntry>> {
        // Read UEFI boot variables
        Ok(Vec::new())
    }

    fn set_grub_default(&self, _entry_id: &str) -> Result<()> {
        // Update GRUB_DEFAULT in /etc/default/grub
        Ok(())
    }

    fn set_systemd_boot_default(&self, _entry_id: &str) -> Result<()> {
        // Update loader.conf
        Ok(())
    }

    fn set_uefi_default(&self, _entry_id: &str) -> Result<()> {
        // Use efibootmgr
        Ok(())
    }
}

/// Boot entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootEntry {
    pub id: String,
    pub title: String,
    pub partition: PartitionId,
    pub kernel: PathBuf,
    pub initrd: Option<PathBuf>,
    pub cmdline: String,
    pub default: bool,
}