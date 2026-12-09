//! Rollback management for atomic updates.

use std::collections::VecDeque;
use std::path::PathBuf;
use portable_core::{Error, Result, Hash, HashAlgorithm, PartitionId};
use tokio::fs;
use serde::{Deserialize, Serialize};
use crate::PartitionLayout;

/// Rollback strategy
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RollbackStrategy {
    /// Automatic rollback on verification failure
    Automatic,
    /// Manual rollback only
    Manual,
    /// Rollback on any error
    OnError,
    /// Never rollback
    Never,
}

/// Rollback point in update process
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RollbackPoint {
    /// Before switching partitions
    PreSwitch {
        active_partition: PartitionId,
        staging_partition: PartitionId,
        package_hash: Hash,
    },
    /// After switching partitions
    PostSwitch {
        old_active: PartitionId,
        new_active: PartitionId,
    },
    /// After verification
    Verified,
    /// After commit
    Committed,
}

/// Rollback manager
pub struct RollbackManager {
    points: VecDeque<RollbackPoint>,
    max_points: usize,
    strategy: RollbackStrategy,
    rollback_log: PathBuf,
}

impl RollbackManager {
    pub fn new() -> Self {
        Self {
            points: VecDeque::new(),
            max_points: 10,
            strategy: RollbackStrategy::Automatic,
            rollback_log: PathBuf::from("/var/log/portable-rollback.log"),
        }
    }

    pub fn with_max_points(mut self, max: usize) -> Self {
        self.max_points = max;
        self
    }

    pub fn with_strategy(mut self, strategy: RollbackStrategy) -> Self {
        self.strategy = strategy;
        self
    }

    pub fn with_log_path(mut self, path: PathBuf) -> Self {
        self.rollback_log = path;
        self
    }

    /// Record a rollback point
    pub fn record_point(&mut self, point: RollbackPoint) {
        self.points.push_back(point);
        if self.points.len() > self.max_points {
            self.points.pop_front();
        }
    }

    /// Check if rollback is possible
    pub fn can_rollback(&self) -> bool {
        self.points.iter().any(|p| matches!(p, RollbackPoint::PreSwitch { .. }))
    }

    /// Get latest rollback point
    pub fn latest_point(&self) -> Option<&RollbackPoint> {
        self.points.back()
    }

    /// Get all rollback points
    pub fn points(&self) -> Vec<&RollbackPoint> {
        self.points.iter().collect()
    }

    /// Perform rollback to last PreSwitch point
    pub async fn rollback(&self, layout: &PartitionLayout) -> Result<()> {
        // Find the last PreSwitch point
        for point in self.points.iter().rev() {
            if let RollbackPoint::PreSwitch { active_partition, .. } = point {
                // Switch back to the previous active partition
                layout.set_active_partition(*active_partition).await?;
                return Ok(());
            }
        }

        Err(Error::Rollback("No rollback point available".into()))
    }

    /// Perform rollback to specific partition
    pub async fn rollback_to(&self, layout: &PartitionLayout, partition: PartitionId) -> Result<()> {
        layout.set_active_partition(partition).await?;
        Ok(())
    }

    /// Check if should auto-rollback based on strategy
    pub fn should_auto_rollback(&self, update_state: &crate::UpdateState) -> bool {
        match self.strategy {
            RollbackStrategy::Automatic => matches!(update_state, crate::UpdateState::VerificationFailed),
            RollbackStrategy::OnError => matches!(update_state, crate::UpdateState::Failed),
            RollbackStrategy::Manual => false,
            RollbackStrategy::Never => false,
        }
    }

    /// Log rollback event
    pub async fn log_rollback(&self, reason: &str, from_partition: PartitionId, to_partition: PartitionId) -> Result<()> {
        let timestamp = chrono::Utc::now();
        let log_entry = format!(
            "[{}] Rollback: {} -> {} - {}",
            timestamp.format("%Y-%m-%d %H:%M:%S"),
            from_partition.as_str(),
            to_partition.as_str(),
            reason
        );
        
        // Append to log file
        fs::write(&self.rollback_log, format!("{}\n", log_entry)).await?;
        Ok(())
    }

    /// Clear rollback points
    pub fn clear(&mut self) {
        self.points.clear();
    }

    /// Save rollback state to disk
    pub async fn save_state(&self, path: &PathBuf) -> Result<()> {
        let state = RollbackState {
            points: self.points.iter().cloned().collect(),
            max_points: self.max_points,
            strategy: self.strategy,
        };
        
        let data = serde_json::to_vec_pretty(&state)?;
        fs::write(path, data).await?;
        Ok(())
    }

    /// Load rollback state from disk
    pub async fn load_state(&mut self, path: &PathBuf) -> Result<()> {
        if !path.exists() {
            return Ok(());
        }
        
        let data = fs::read(path).await?;
        let state: RollbackState = serde_json::from_slice(&data)?;
        
        self.points = state.points.into();
        self.max_points = state.max_points;
        self.strategy = state.strategy;
        
        Ok(())
    }
}

/// Rollback state for persistence
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RollbackState {
    pub points: Vec<RollbackPoint>,
    pub max_points: usize,
    pub strategy: RollbackStrategy,
}

/// Rollback verification
pub struct RollbackVerifier {
    layout: PartitionLayout,
}

impl RollbackVerifier {
    pub fn new(layout: PartitionLayout) -> Self {
        Self { layout }
    }

    /// Verify that rollback will work
    pub async fn verify_rollback(&self) -> Result<RollbackVerification> {
        let active = self.layout.active_partition();
        let staging = self.layout.staging_partition();
        
        let active_path = self.layout.partition_path(active);
        let staging_path = self.layout.partition_path(staging);
        
        let active_exists = active_path.exists();
        let staging_exists = staging_path.exists();
        
        // Verify active partition has valid package
        let active_valid = if active_exists {
            self.verify_partition_package(&active_path).await?
        } else {
            false
        };
        
        // Verify staging partition has valid package
        let staging_valid = if staging_exists {
            self.verify_partition_package(&staging_path).await?
        } else {
            false
        };
        
        Ok(RollbackVerification {
            active_partition: active,
            staging_partition: staging,
            active_exists,
            staging_exists,
            active_valid,
            staging_valid,
            can_rollback: active_exists && active_valid,
        })
    }

    async fn verify_partition_package(&self, partition_path: &PathBuf) -> Result<bool> {
        let package_path = partition_path.join("package.portable");
        let meta_path = partition_path.join("metadata.json");
        
        if !package_path.exists() || !meta_path.exists() {
            return Ok(false);
        }
        
        let meta_json = fs::read_to_string(&meta_path).await?;
        let metadata: crate::PackageMetadata = serde_json::from_str(&meta_json)?;
        
        let package_data = fs::read(&package_path).await?;
        let hash = Hash::compute(&package_data, HashAlgorithm::Blake3);
        
        Ok(hash == metadata.hash)
    }
}

/// Rollback verification result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RollbackVerification {
    pub active_partition: PartitionId,
    pub staging_partition: PartitionId,
    pub active_exists: bool,
    pub staging_exists: bool,
    pub active_valid: bool,
    pub staging_valid: bool,
    pub can_rollback: bool,
}

/// Automatic rollback monitor
pub struct RollbackMonitor {
    manager: RollbackManager,
    layout: PartitionLayout,
    check_interval: std::time::Duration,
    running: bool,
}

impl RollbackMonitor {
    pub fn new(manager: RollbackManager, layout: PartitionLayout) -> Self {
        Self {
            manager,
            layout,
            check_interval: std::time::Duration::from_secs(30),
            running: false,
        }
    }

    pub fn with_interval(mut self, interval: std::time::Duration) -> Self {
        self.check_interval = interval;
        self
    }

    /// Start monitoring for automatic rollback
    pub async fn start(&mut self) -> Result<()> {
        self.running = true;
        
        while self.running {
            tokio::time::sleep(self.check_interval).await;
            
            if !self.running {
                break;
            }
            
            // Check health of active partition
            if let Ok(healthy) = self.check_health().await {
                if !healthy && self.manager.should_auto_rollback(&crate::UpdateState::VerificationFailed) {
                    let _ = self.manager.rollback(&self.layout).await;
                }
            }
        }
        
        Ok(())
    }

    pub fn stop(&mut self) {
        self.running = false;
    }

    async fn check_health(&self) -> Result<bool> {
        let active = self.layout.active_partition();
        let active_path = self.layout.partition_path(active);
        
        if !active_path.exists() {
            return Ok(false);
        }
        
        // Could run more sophisticated health checks here
        // For now, just check if package is valid
        let package_path = active_path.join("package.portable");
        let meta_path = active_path.join("metadata.json");
        
        if !package_path.exists() || !meta_path.exists() {
            return Ok(false);
        }
        
        Ok(true)
    }
}