//! Atomic update management.

use std::path::PathBuf;
use portable_core::{Error, Result, Package, PackageMetadata, Hash, HashAlgorithm};
use tokio::fs;
use serde::{Deserialize, Serialize};
use crate::{PartitionLayout, PartitionId, RollbackManager, RollbackPoint, RollbackStrategy, Bootloader};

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

/// Update configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateConfig {
    pub verify_after_switch: bool,
    pub auto_commit: bool,
    pub rollback_strategy: RollbackStrategy,
    pub health_check_timeout: u64,
    pub max_rollback_points: usize,
}

impl Default for UpdateConfig {
    fn default() -> Self {
        Self {
            verify_after_switch: true,
            auto_commit: false,
            rollback_strategy: RollbackStrategy::Automatic,
            health_check_timeout: 60,
            max_rollback_points: 10,
        }
    }
}

/// Atomic update manager
pub struct UpdateManager {
    layout: PartitionLayout,
    config: UpdateConfig,
    rollback: RollbackManager,
    bootloader: Option<Bootloader>,
}

impl UpdateManager {
    pub fn new(layout: PartitionLayout) -> Self {
        let rollback = RollbackManager::new()
            .with_max_points(10)
            .with_strategy(RollbackStrategy::Automatic);
        
        Self {
            layout,
            config: UpdateConfig::default(),
            rollback,
            bootloader: None,
        }
    }

    pub fn with_config(mut self, config: UpdateConfig) -> Self {
        self.config = config;
        self.rollback = self.rollback.with_strategy(config.rollback_strategy);
        self
    }

    pub fn with_bootloader(mut self, bootloader: Bootloader) -> Self {
        self.bootloader = Some(bootloader);
        self
    }

    /// Prepare update (download, verify, stage to inactive partition)
    pub async fn prepare_update(&mut self, package: &Package) -> Result<AtomicUpdate> {
        let staging = self.layout.staging_partition();
        let staging_path = self.layout.partition_path(staging);
        
        // Clean staging partition
        if staging_path.exists() {
            fs::remove_dir_all(&staging_path).await?;
        }
        fs::create_dir_all(&staging_path).await?;

        // Write package to staging partition
        let package_path = staging_path.join("package.portable");
        fs::write(&package_path, &package.data).await?;

        // Write metadata
        let meta_path = staging_path.join("metadata.json");
        let meta_json = serde_json::to_vec_pretty(&package.metadata)?;
        fs::write(&meta_path, meta_json).await?;

        // Verify written data
        let written_data = fs::read(&package_path).await?;
        let hash = Hash::compute(&written_data, HashAlgorithm::Blake3);
        if hash != package.metadata.hash {
            return Err(Error::checksum_mismatch(
                package.metadata.hash.to_hex(),
                hash.to_hex(),
            ));
        }

        // Record rollback point
        let active = self.layout.active_partition();
        self.rollback.record_point(RollbackPoint::PreSwitch {
            active_partition: active,
            staging_partition: staging,
            package_hash: package.metadata.hash.clone(),
        });

        Ok(AtomicUpdate {
            id: uuid::Uuid::new_v4().to_string(),
            package_name: package.metadata.name.clone(),
            new_version: package.metadata.version.to_string(),
            current_version: String::new(), // Would be read from active partition
            layout: self.layout.clone(),
            active_partition: active,
            staging_partition: staging,
            state: UpdateState::Prepared,
            started: chrono::Utc::now(),
            completed: None,
            error: None,
            rollback: self.rollback.clone(),
        })
    }

    /// Switch to new partition
    pub async fn switch(&self, update: &mut AtomicUpdate) -> Result<()> {
        update.state = UpdateState::Switching;
        
        // Atomic switch
        self.layout.set_active_partition(update.staging_partition).await?;
        
        // Update bootloader if available
        if let Some(bootloader) = &self.bootloader {
            bootloader.update_for_partition(update.staging_partition, &self.layout).await?;
        }

        // Record rollback point
        self.rollback.record_point(RollbackPoint::PostSwitch {
            old_active: update.active_partition,
            new_active: update.staging_partition,
        });

        // Update state
        update.active_partition = update.staging_partition;
        update.staging_partition = self.layout.other_partition(update.active_partition);
        update.state = UpdateState::Switched;

        Ok(())
    }

    /// Verify new partition
    pub async fn verify(&self, update: &mut AtomicUpdate) -> Result<bool> {
        update.state = UpdateState::Verifying;
        
        let healthy = self.health_check(&update).await?;
        
        if healthy {
            update.state = UpdateState::Verified;
            self.rollback.record_point(RollbackPoint::Verified);
        } else {
            update.state = UpdateState::VerificationFailed;
        }
        
        Ok(healthy)
    }

    /// Health check for new partition
    async fn health_check(&self, update: &AtomicUpdate) -> Result<bool> {
        let active_path = self.layout.partition_path(update.active_partition);
        
        if !active_path.exists() {
            return Ok(false);
        }

        // Verify package exists and is valid
        let package_path = active_path.join("package.portable");
        let meta_path = active_path.join("metadata.json");
        
        if !package_path.exists() || !meta_path.exists() {
            return Ok(false);
        }

        let meta_json = fs::read_to_string(&meta_path).await?;
        let metadata: PackageMetadata = serde_json::from_str(&meta_json)?;
        
        let package_data = fs::read(&package_path).await?;
        let hash = Hash::compute(&package_data, HashAlgorithm::Blake3);
        
        if hash != metadata.hash {
            return Ok(false);
        }

        // Could run additional health checks here:
        // - Check if executables run
        // - Check config files
        // - Run package-specific health checks
        
        Ok(true)
    }

    /// Commit update (make permanent)
    pub async fn commit(&self, update: &mut AtomicUpdate) -> Result<()> {
        update.state = UpdateState::Committing;
        
        // Update bootloader permanently
        if let Some(bootloader) = &self.bootloader {
            bootloader.update_for_partition(update.active_partition, &self.layout).await?;
        }
        
        // Mark as committed in layout
        self.layout.commit_partition(update.active_partition).await?;
        
        update.state = UpdateState::Committed;
        update.completed = Some(chrono::Utc::now());
        self.rollback.record_point(RollbackPoint::Committed);
        
        Ok(())
    }

    /// Rollback update
    pub async fn rollback(&self, update: &mut AtomicUpdate) -> Result<()> {
        update.state = UpdateState::RollingBack;
        
        self.rollback.rollback(&self.layout).await?;
        
        // Swap partitions back
        std::mem::swap(&mut update.active_partition, &mut update.staging_partition);
        self.layout.set_active_partition(update.active_partition).await?;
        
        // Update bootloader
        if let Some(bootloader) = &self.bootloader {
            bootloader.update_for_partition(update.active_partition, &self.layout).await?;
        }
        
        update.state = UpdateState::RolledBack;
        update.completed = Some(chrono::Utc::now());
        
        Ok(())
    }

    /// Get rollback manager
    pub fn rollback_manager(&self) -> &RollbackManager {
        &self.rollback
    }

    /// Get layout
    pub fn layout(&self) -> &PartitionLayout {
        &self.layout
    }
}

/// Atomic update instance
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AtomicUpdate {
    pub id: String,
    pub package_name: String,
    pub new_version: String,
    pub current_version: String,
    pub layout: PartitionLayout,
    pub active_partition: PartitionId,
    pub staging_partition: PartitionId,
    pub state: UpdateState,
    pub started: chrono::DateTime<chrono::Utc>,
    pub completed: Option<chrono::DateTime<chrono::Utc>>,
    pub error: Option<String>,
    pub rollback: RollbackManager,
}

impl AtomicUpdate {
    /// Check if update is in progress
    pub fn in_progress(&self) -> bool {
        matches!(self.state, 
            UpdateState::Preparing | UpdateState::Prepared | 
            UpdateState::Switching | UpdateState::Switched |
            UpdateState::Verifying | UpdateState::Verified |
            UpdateState::Committing | UpdateState::RollingBack
        )
    }

    /// Check if update completed successfully
    pub fn is_committed(&self) -> bool {
        matches!(self.state, UpdateState::Committed)
    }

    /// Check if update was rolled back
    pub fn is_rolled_back(&self) -> bool {
        matches!(self.state, UpdateState::RolledBack)
    }

    /// Check if update failed
    pub fn is_failed(&self) -> bool {
        matches!(self.state, UpdateState::Failed | UpdateState::VerificationFailed)
    }

    /// Get duration if completed
    pub fn duration(&self) -> Option<chrono::Duration> {
        self.completed.map(|c| c - self.started)
    }

    /// Can rollback
    pub fn can_rollback(&self) -> bool {
        self.rollback.can_rollback()
    }
}

/// Update orchestrator for managing multiple updates
pub struct UpdateOrchestrator {
    managers: HashMap<String, UpdateManager>,
    default_config: UpdateConfig,
}

impl UpdateOrchestrator {
    pub fn new(default_config: UpdateConfig) -> Self {
        Self {
            managers: HashMap::new(),
            default_config,
        }
    }

    pub fn add_manager(&mut self, name: String, manager: UpdateManager) {
        self.managers.insert(name, manager);
    }

    pub fn get_manager(&self, name: &str) -> Option<&UpdateManager> {
        self.managers.get(name)
    }

    pub fn get_manager_mut(&mut self, name: &str) -> Option<&mut UpdateManager> {
        self.managers.get_mut(name)
    }

    /// Prepare update for package
    pub async fn prepare_update(&mut self, manager_name: &str, package: &Package) -> Result<AtomicUpdate> {
        let manager = self.managers.get_mut(manager_name)
            .ok_or_else(|| Error::NotFound(format!("Update manager not found: {}", manager_name)))?;
        manager.prepare_update(package).await
    }

    /// Switch update
    pub async fn switch(&self, manager_name: &str, update: &mut AtomicUpdate) -> Result<()> {
        let manager = self.managers.get(manager_name)
            .ok_or_else(|| Error::NotFound(format!("Update manager not found: {}", manager_name)))?;
        manager.switch(update).await
    }

    /// Verify update
    pub async fn verify(&self, manager_name: &str, update: &mut AtomicUpdate) -> Result<bool> {
        let manager = self.managers.get(manager_name)
            .ok_or_else(|| Error::NotFound(format!("Update manager not found: {}", manager_name)))?;
        manager.verify(update).await
    }

    /// Commit update
    pub async fn commit(&self, manager_name: &str, update: &mut AtomicUpdate) -> Result<()> {
        let manager = self.managers.get(manager_name)
            .ok_or_else(|| Error::NotFound(format!("Update manager not found: {}", manager_name)))?;
        manager.commit(update).await
    }

    /// Rollback update
    pub async fn rollback(&self, manager_name: &str, update: &mut AtomicUpdate) -> Result<()> {
        let manager = self.managers.get(manager_name)
            .ok_or_else(|| Error::NotFound(format!("Update manager not found: {}", manager_name)))?;
        manager.rollback(update).await
    }

    /// List all updates in progress
    pub fn list_active_updates(&self) -> Vec<String> {
        self.managers.keys().cloned().collect()
    }
}

impl Default for UpdateOrchestrator {
    fn default() -> Self {
        Self::new(UpdateConfig::default())
    }
}

use std::collections::HashMap;
use uuid::Uuid;