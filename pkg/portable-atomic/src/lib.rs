//! Atomic updates with A/B partitions and rollback support.

pub mod partition;
pub mod bootloader;
pub mod rollback;
pub mod update;

pub use partition::{PartitionLayout, PartitionId, PartitionInfo, PartitionManager};
pub use bootloader::{Bootloader, BootloaderType, BootEntry, BootloaderConfig};
pub use rollback::{RollbackManager, RollbackPoint, RollbackStrategy};
pub use update::{AtomicUpdate, UpdateManager, UpdateState, UpdateConfig};

use portable_core::{Error, Result, Package, PackageMetadata, Hash, HashAlgorithm};
use std::path::PathBuf;

/// Atomic update format handler
pub struct AtomicFormat;

impl AtomicFormat {
    /// Prepare atomic update
    pub async fn prepare_update(
        layout: &PartitionLayout,
        package: &Package,
    ) -> Result<AtomicUpdate> {
        let manager = UpdateManager::new(layout.clone());
        manager.prepare_update(package).await
    }

    /// Switch to new partition
    pub async fn switch_partition(layout: &PartitionLayout, target: PartitionId) -> Result<()> {
        layout.set_active_partition(target).await
    }

    /// Rollback to previous partition
    pub async fn rollback(layout: &PartitionLayout) -> Result<()> {
        let manager = RollbackManager::new();
        manager.rollback(layout).await
    }

    /// Verify active partition
    pub async fn verify_partition(layout: &PartitionLayout) -> Result<bool> {
        let active = layout.active_partition();
        let path = layout.partition_path(active);
        Ok(path.exists())
    }
}

/// Create partition layout
pub fn create_partition_layout(
    base_path: PathBuf,
    bootloader: BootloaderType,
) -> PartitionLayout {
    PartitionLayout::new(base_path, bootloader)
}

/// Atomic update result
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AtomicUpdateResult {
    pub success: bool,
    pub previous_partition: PartitionId,
    pub new_partition: PartitionId,
    pub rollback_available: bool,
    pub error: Option<String>,
}

/// Partition scheme
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PartitionScheme {
    AB,
    ABRecovery,
    Single,
}

impl Default for PartitionScheme {
    fn default() -> Self {
        PartitionScheme::AB
    }
}