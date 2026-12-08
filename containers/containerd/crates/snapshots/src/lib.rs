//! Snapshotter management for rustos-containerd
//! Supports overlayfs, zfs, btrfs, native

pub mod overlayfs;
pub mod zfs;
pub mod btrfs;
pub mod native;
pub mod manager;

use std::path::PathBuf;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{info, debug, error};
use anyhow::Result;
use uuid::Uuid;
use rustos_containerd_metadata::MetadataStore;

/// Snapshot kind
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SnapshotKind {
    Active,
    Committed,
    View,
}

/// Snapshot info
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SnapshotInfo {
    pub id: String,
    pub parent: Option<String>,
    pub kind: SnapshotKind,
    pub size: u64,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub labels: HashMap<String, String>,
}

/// Snapshotter trait
#[async_trait::async_trait]
pub trait Snapshotter: Send + Sync {
    async fn create_snapshot(&self, id: &str, parent: Option<&str>, labels: HashMap<String, String>) -> Result<String>;
    async fn create_view(&self, id: &str, parent: &str, labels: HashMap<String, String>) -> Result<String>;
    async fn remove_snapshot(&self, id: &str) -> Result<()>;
    async fn get_snapshot(&self, id: &str) -> Result<Option<SnapshotInfo>>;
    async fn list_snapshots(&self) -> Result<Vec<SnapshotInfo>>;
    async fn mount_snapshot(&self, id: &str, target: &PathBuf) -> Result<()>;
    async fn unmount_snapshot(&self, id: &str) -> Result<()>;
    async fn commit_snapshot(&self, id: &str) -> Result<()>;
    async fn prepare_snapshot(&self, id: &str, parent: &str, labels: HashMap<String, String>) -> Result<String>;
}

/// Snapshotter manager
pub struct SnapshotManager {
    snapshotters: HashMap<String, Arc<dyn Snapshotter>>,
    default: String,
    metadata: Arc<MetadataStore>,
    root: PathBuf,
}

impl SnapshotManager {
    pub async fn new(root: &PathBuf, default_types: &[String]) -> Result<Self> {
        let mut manager = Self {
            snapshotters: HashMap::new(),
            default: "overlayfs".to_string(),
            metadata: Arc::new(MetadataStore::new(root.join("metadata")).await?),
            root: root.clone(),
        };
        
        // Initialize available snapshotters
        if default_types.contains(&"overlayfs".to_string()) || default_types.is_empty() {
            let overlayfs = Arc::new(overlayfs::OverlayFsSnapshotter::new(root.join("overlayfs")).await?);
            manager.snapshotters.insert("overlayfs".to_string(), overlayfs);
        }
        
        if default_types.contains(&"zfs".to_string()) {
            if let Ok(zfs) = zfs::ZfsSnapshotter::new(root.join("zfs")).await {
                manager.snapshotters.insert("zfs".to_string(), Arc::new(zfs));
            }
        }
        
        if default_types.contains(&"btrfs".to_string()) {
            if let Ok(btrfs) = btrfs::BtrfsSnapshotter::new(root.join("btrfs")).await {
                manager.snapshotters.insert("btrfs".to_string(), Arc::new(btrfs));
            }
        }
        
        if default_types.contains(&"native".to_string()) {
            let native = Arc::new(native::NativeSnapshotter::new(root.join("native")).await?);
            manager.snapshotters.insert("native".to_string(), native);
        }
        
        // Set default to first available
        if let Some(first) = default_types.first() {
            if manager.snapshotters.contains_key(first) {
                manager.default = first.clone();
            }
        }
        
        info!("Initialized snapshot manager with: {:?}", manager.snapshotters.keys().collect::<Vec<_>>());
        Ok(manager)
    }
    
    pub fn get(&self, name: &str) -> Option<Arc<dyn Snapshotter>> {
        self.snapshotters.get(name).cloned()
    }
    
    pub fn default(&self) -> Arc<dyn Snapshotter> {
        self.snapshotters.get(&self.default).cloned()
            .unwrap_or_else(|| self.snapshotters.values().next().cloned().unwrap())
    }
    
    pub fn list(&self) -> Vec<String> {
        self.snapshotters.keys().cloned().collect()
    }
}

// OverlayFS snapshotter
mod overlayfs {
    use super::*;
    use nix::mount::{mount, MsFlags};
    use std::os::unix::fs::symlink;
    use tokio::fs;
    
    pub struct OverlayFsSnapshotter {
        root: PathBuf,
        snapshots: Arc<RwLock<HashMap<String, SnapshotInfo>>>,
    }
    
    impl OverlayFsSnapshotter {
        pub async fn new(root: PathBuf) -> Result<Self> {
            fs::create_dir_all(&root).await?;
            fs::create_dir_all(root.join("upper")).await?;
            fs::create_dir_all(root.join("work")).await?;
            fs::create_dir_all(root.join("merged")).await?;
            
            Ok(Self {
                root,
                snapshots: Arc::new(RwLock::new(HashMap::new())),
            })
        }
        
        fn snapshot_path(&self, id: &str) -> PathBuf {
            self.root.join("snapshots").join(id)
        }
        
        fn upper_path(&self, id: &str) -> PathBuf {
            self.root.join("upper").join(id)
        }
        
        fn work_path(&self, id: &str) -> PathBuf {
            self.root.join("work").join(id)
        }
        
        fn merged_path(&self, id: &str) -> PathBuf {
            self.root.join("merged").join(id)
        }
    }
    
    #[async_trait::async_trait]
    impl Snapshotter for OverlayFsSnapshotter {
        async fn create_snapshot(&self, id: &str, parent: Option<&str>, labels: HashMap<String, String>) -> Result<String> {
            let snap_path = self.snapshot_path(id);
            fs::create_dir_all(&snap_path).await?;
            fs::create_dir_all(self.upper_path(id)).await?;
            fs::create_dir_all(self.work_path(id)).await?;
            fs::create_dir_all(self.merged_path(id)).await?;
            
            // If parent exists, create overlay mount
            if let Some(parent_id) = parent {
                let lower = self.merged_path(parent_id);
                let upper = self.upper_path(id);
                let work = self.work_path(id);
                let merged = self.merged_path(id);
                
                mount(
                    Some("overlay"),
                    &merged,
                    Some("overlay"),
                    MsFlags::empty(),
                    Some(&format!("lowerdir={},upperdir={},workdir={}", 
                        lower.display(), upper.display(), work.display())),
                )?;
            }
            
            let info = SnapshotInfo {
                id: id.to_string(),
                parent: parent.map(|s| s.to_string()),
                kind: SnapshotKind::Active,
                size: 0,
                created_at: chrono::Utc::now(),
                labels,
            };
            
            self.snapshots.write().await.insert(id.to_string(), info);
            Ok(id.to_string())
        }
        
        async fn create_view(&self, id: &str, parent: &str, labels: HashMap<String, String>) -> Result<String> {
            // View is a read-only snapshot
            let info = SnapshotInfo {
                id: id.to_string(),
                parent: Some(parent.to_string()),
                kind: SnapshotKind::View,
                size: 0,
                created_at: chrono::Utc::now(),
                labels,
            };
            
            self.snapshots.write().await.insert(id.to_string(), info);
            Ok(id.to_string())
        }
        
        async fn remove_snapshot(&self, id: &str) -> Result<()> {
            // Unmount if mounted
            let merged = self.merged_path(id);
            if merged.exists() {
                nix::mount::umount(&merged)?;
            }
            
            // Remove directories
            fs::remove_dir_all(self.snapshot_path(id)).await.ok();
            fs::remove_dir_all(self.upper_path(id)).await.ok();
            fs::remove_dir_all(self.work_path(id)).await.ok();
            fs::remove_dir_all(self.merged_path(id)).await.ok();
            
            self.snapshots.write().await.remove(id);
            Ok(())
        }
        
        async fn get_snapshot(&self, id: &str) -> Result<Option<SnapshotInfo>> {
            Ok(self.snapshots.read().await.get(id).cloned())
        }
        
        async fn list_snapshots(&self) -> Result<Vec<SnapshotInfo>> {
            Ok(self.snapshots.read().await.values().cloned().collect())
        }
        
        async fn mount_snapshot(&self, id: &str, target: &PathBuf) -> Result<()> {
            let merged = self.merged_path(id);
            fs::create_dir_all(target).await?;
            
            nix::mount::mount(
                Some(&merged),
                target,
                Some("bind"),
                MsFlags::MS_BIND | MsFlags::MS_REC,
                None::<&str>,
            )?;
            
            Ok(())
        }
        
        async fn unmount_snapshot(&self, id: &str) -> Result<()> {
            let merged = self.merged_path(id);
            nix::mount::umount(&merged)?;
            Ok(())
        }
        
        async fn commit_snapshot(&self, id: &str) -> Result<()> {
            if let Some(info) = self.snapshots.write().await.get_mut(id) {
                info.kind = SnapshotKind::Committed;
            }
            Ok(())
        }
        
        async fn prepare_snapshot(&self, id: &str, parent: &str, labels: HashMap<String, String>) -> Result<String> {
            self.create_snapshot(id, Some(parent), labels).await
        }
    }
}

// ZFS snapshotter
mod zfs {
    use super::*;
    use tokio::process::Command;
    
    pub struct ZfsSnapshotter {
        pool: String,
        root: PathBuf,
        snapshots: Arc<RwLock<HashMap<String, SnapshotInfo>>>,
    }
    
    impl ZfsSnapshotter {
        pub async fn new(root: PathBuf) -> Result<Self> {
            // Check if ZFS is available
            let output = Command::new("zfs")
                .arg("list")
                .output()
                .await?;
            
            if !output.status.success() {
                return Err(anyhow::anyhow!("ZFS not available"));
            }
            
            Ok(Self {
                pool: "rustos".to_string(),
                root,
                snapshots: Arc::new(RwLock::new(HashMap::new())),
            })
        }
    }
    
    #[async_trait::async_trait]
    impl Snapshotter for ZfsSnapshotter {
        async fn create_snapshot(&self, id: &str, parent: Option<&str>, labels: HashMap<String, String>) -> Result<String> {
            let dataset = format!("{}/{}", self.pool, id);
            
            let mut cmd = Command::new("zfs");
            cmd.args(["create", "-p", &dataset]);
            
            if let Some(parent_id) = parent {
                let parent_dataset = format!("{}/{}", self.pool, parent_id);
                cmd.args(["-o", &format!("origin={}", parent_dataset)]);
            }
            
            let output = cmd.output().await?;
            if !output.status.success() {
                return Err(anyhow::anyhow!("zfs create failed: {}", String::from_utf8_lossy(&output.stderr)));
            }
            
            let info = SnapshotInfo {
                id: id.to_string(),
                parent: parent.map(|s| s.to_string()),
                kind: SnapshotKind::Active,
                size: 0,
                created_at: chrono::Utc::now(),
                labels,
            };
            
            self.snapshots.write().await.insert(id.to_string(), info);
            Ok(id.to_string())
        }
        
        async fn create_view(&self, id: &str, parent: &str, labels: HashMap<String, String>) -> Result<String> {
            let snapshot_name = format!("{}/{}@view-{}", self.pool, parent, id);
            
            let output = Command::new("zfs")
                .args(["snapshot", "-r", &snapshot_name])
                .output()
                .await?;
            
            if !output.status.success() {
                return Err(anyhow::anyhow!("zfs snapshot failed: {}", String::from_utf8_lossy(&output.stderr)));
            }
            
            let info = SnapshotInfo {
                id: id.to_string(),
                parent: Some(parent.to_string()),
                kind: SnapshotKind::View,
                size: 0,
                created_at: chrono::Utc::now(),
                labels,
            };
            
            self.snapshots.write().await.insert(id.to_string(), info);
            Ok(id.to_string())
        }
        
        async fn remove_snapshot(&self, id: &str) -> Result<()> {
            let dataset = format!("{}/{}", self.pool, id);
            
            let output = Command::new("zfs")
                .args(["destroy", "-r", &dataset])
                .output()
                .await?;
            
            if !output.status.success() {
                return Err(anyhow::anyhow!("zfs destroy failed: {}", String::from_utf8_lossy(&output.stderr)));
            }
            
            self.snapshots.write().await.remove(id);
            Ok(())
        }
        
        async fn get_snapshot(&self, id: &str) -> Result<Option<SnapshotInfo>> {
            Ok(self.snapshots.read().await.get(id).cloned())
        }
        
        async fn list_snapshots(&self) -> Result<Vec<SnapshotInfo>> {
            Ok(self.snapshots.read().await.values().cloned().collect())
        }
        
        async fn mount_snapshot(&self, id: &str, target: &PathBuf) -> Result<()> {
            let dataset = format!("{}/{}", self.pool, id);
            
            let output = Command::new("zfs")
                .args(["mount", &dataset])
                .output()
                .await?;
            
            if !output.status.success() {
                return Err(anyhow::anyhow!("zfs mount failed: {}", String::from_utf8_lossy(&output.stderr)));
            }
            
            Ok(())
        }
        
        async fn unmount_snapshot(&self, id: &str) -> Result<()> {
            let dataset = format!("{}/{}", self.pool, id);
            
            let output = Command::new("zfs")
                .args(["unmount", &dataset])
                .output()
                .await?;
            
            if !output.status.success() {
                return Err(anyhow::anyhow!("zfs unmount failed: {}", String::from_utf8_lossy(&output.stderr)));
            }
            
            Ok(())
        }
        
        async fn commit_snapshot(&self, id: &str) -> Result<()> {
            if let Some(info) = self.snapshots.write().await.get_mut(id) {
                info.kind = SnapshotKind::Committed;
            }
            Ok(())
        }
        
        async fn prepare_snapshot(&self, id: &str, parent: &str, labels: HashMap<String, String>) -> Result<String> {
            // ZFS: create clone from snapshot
            let parent_snapshot = format!("{}/{}@prepare", self.pool, parent);
            let clone = format!("{}/{}", self.pool, id);
            
            let output = Command::new("zfs")
                .args(["clone", &parent_snapshot, &clone])
                .output()
                .await?;
            
            if !output.status.success() {
                return Err(anyhow::anyhow!("zfs clone failed: {}", String::from_utf8_lossy(&output.stderr)));
            }
            
            let info = SnapshotInfo {
                id: id.to_string(),
                parent: Some(parent.to_string()),
                kind: SnapshotKind::Active,
                size: 0,
                created_at: chrono::Utc::now(),
                labels,
            };
            
            self.snapshots.write().await.insert(id.to_string(), info);
            Ok(id.to_string())
        }
    }
}

// Btrfs snapshotter
mod btrfs {
    use super::*;
    use tokio::process::Command;
    
    pub struct BtrfsSnapshotter {
        root: PathBuf,
        snapshots: Arc<RwLock<HashMap<String, SnapshotInfo>>>,
    }
    
    impl BtrfsSnapshotter {
        pub async fn new(root: PathBuf) -> Result<Self> {
            let output = Command::new("btrfs")
                .args(["subvolume", "list", root.to_str().unwrap()])
                .output()
                .await?;
            
            if !output.status.success() {
                return Err(anyhow::anyhow!("Btrfs not available"));
            }
            
            Ok(Self {
                root,
                snapshots: Arc::new(RwLock::new(HashMap::new())),
            })
        }
    }
    
    #[async_trait::async_trait]
    impl Snapshotter for BtrfsSnapshotter {
        async fn create_snapshot(&self, id: &str, parent: Option<&str>, labels: HashMap<String, String>) -> Result<String> {
            let path = self.root.join(id);
            let parent_path = parent.map(|p| self.root.join(p));
            
            let mut cmd = Command::new("btrfs");
            cmd.args(["subvolume", "snapshot"]);
            
            if let Some(p) = parent_path {
                cmd.args([p.to_str().unwrap(), path.to_str().unwrap()]);
            } else {
                cmd.args([self.root.to_str().unwrap(), path.to_str().unwrap()]);
            }
            
            let output = cmd.output().await?;
            if !output.status.success() {
                return Err(anyhow::anyhow!("btrfs snapshot failed: {}", String::from_utf8_lossy(&output.stderr)));
            }
            
            let info = SnapshotInfo {
                id: id.to_string(),
                parent: parent.map(|s| s.to_string()),
                kind: SnapshotKind::Active,
                size: 0,
                created_at: chrono::Utc::now(),
                labels,
            };
            
            self.snapshots.write().await.insert(id.to_string(), info);
            Ok(id.to_string())
        }
        
        async fn create_view(&self, id: &str, parent: &str, labels: HashMap<String, String>) -> Result<String> {
            // Btrfs: create read-only snapshot
            let path = self.root.join(id);
            let parent_path = self.root.join(parent);
            
            let output = Command::new("btrfs")
                .args(["subvolume", "snapshot", "-r", parent_path.to_str().unwrap(), path.to_str().unwrap()])
                .output()
                .await?;
            
            if !output.status.success() {
                return Err(anyhow::anyhow!("btrfs snapshot -r failed: {}", String::from_utf8_lossy(&output.stderr)));
            }
            
            let info = SnapshotInfo {
                id: id.to_string(),
                parent: Some(parent.to_string()),
                kind: SnapshotKind::View,
                size: 0,
                created_at: chrono::Utc::now(),
                labels,
            };
            
            self.snapshots.write().await.insert(id.to_string(), info);
            Ok(id.to_string())
        }
        
        async fn remove_snapshot(&self, id: &str) -> Result<()> {
            let path = self.root.join(id);
            
            let output = Command::new("btrfs")
                .args(["subvolume", "delete", path.to_str().unwrap()])
                .output()
                .await?;
            
            if !output.status.success() {
                return Err(anyhow::anyhow!("btrfs delete failed: {}", String::from_utf8_lossy(&output.stderr)));
            }
            
            self.snapshots.write().await.remove(id);
            Ok(())
        }
        
        async fn get_snapshot(&self, id: &str) -> Result<Option<SnapshotInfo>> {
            Ok(self.snapshots.read().await.get(id).cloned())
        }
        
        async fn list_snapshots(&self) -> Result<Vec<SnapshotInfo>> {
            Ok(self.snapshots.read().await.values().cloned().collect())
        }
        
        async fn mount_snapshot(&self, id: &str, target: &PathBuf) -> Result<()> {
            // Btrfs subvolumes are already mounted
            tokio::fs::create_dir_all(target).await?;
            Ok(())
        }
        
        async fn unmount_snapshot(&self, id: &str) -> Result<()> {
            Ok(())
        }
        
        async fn commit_snapshot(&self, id: &str) -> Result<()> {
            if let Some(info) = self.snapshots.write().await.get_mut(id) {
                info.kind = SnapshotKind::Committed;
            }
            Ok(())
        }
        
        async fn prepare_snapshot(&self, id: &str, parent: &str, labels: HashMap<String, String>) -> Result<String> {
            // Btrfs: create writable snapshot from read-only
            self.create_snapshot(id, Some(parent), labels).await
        }
    }
}

// Native snapshotter (directory-based)
mod native {
    use super::*;
    use tokio::fs;
    
    pub struct NativeSnapshotter {
        root: PathBuf,
        snapshots: Arc<RwLock<HashMap<String, SnapshotInfo>>>,
    }
    
    impl NativeSnapshotter {
        pub async fn new(root: PathBuf) -> Result<Self> {
            fs::create_dir_all(&root).await?;
            Ok(Self {
                root,
                snapshots: Arc::new(RwLock::new(HashMap::new())),
            })
        }
    }
    
    #[async_trait::async_trait]
    impl Snapshotter for NativeSnapshotter {
        async fn create_snapshot(&self, id: &str, parent: Option<&str>, labels: HashMap<String, String>) -> Result<String> {
            let path = self.root.join(id);
            
            if let Some(parent_id) = parent {
                let parent_path = self.root.join(parent_id);
                // Copy parent to new snapshot
                copy_dir(&parent_path, &path).await?;
            } else {
                fs::create_dir_all(&path).await?;
            }
            
            let info = SnapshotInfo {
                id: id.to_string(),
                parent: parent.map(|s| s.to_string()),
                kind: SnapshotKind::Active,
                size: 0,
                created_at: chrono::Utc::now(),
                labels,
            };
            
            self.snapshots.write().await.insert(id.to_string(), info);
            Ok(id.to_string())
        }
        
        async fn create_view(&self, id: &str, parent: &str, labels: HashMap<String, String>) -> Result<String> {
            // Native: hardlink-based copy-on-write (simplified)
            let path = self.root.join(id);
            let parent_path = self.root.join(parent);
            
            // Create hardlink-based copy
            copy_dir_hardlink(&parent_path, &path).await?;
            
            let info = SnapshotInfo {
                id: id.to_string(),
                parent: Some(parent.to_string()),
                kind: SnapshotKind::View,
                size: 0,
                created_at: chrono::Utc::now(),
                labels,
            };
            
            self.snapshots.write().await.insert(id.to_string(), info);
            Ok(id.to_string())
        }
        
        async fn remove_snapshot(&self, id: &str) -> Result<()> {
            let path = self.root.join(id);
            fs::remove_dir_all(&path).await?;
            self.snapshots.write().await.remove(id);
            Ok(())
        }
        
        async fn get_snapshot(&self, id: &str) -> Result<Option<SnapshotInfo>> {
            Ok(self.snapshots.read().await.get(id).cloned())
        }
        
        async fn list_snapshots(&self) -> Result<Vec<SnapshotInfo>> {
            Ok(self.snapshots.read().await.values().cloned().collect())
        }
        
        async fn mount_snapshot(&self, id: &str, target: &PathBuf) -> Result<()> {
            let path = self.root.join(id);
            fs::create_dir_all(target).await?;
            
            // Bind mount
            nix::mount::mount(
                Some(&path),
                target,
                Some("bind"),
                nix::mount::MsFlags::MS_BIND | nix::mount::MsFlags::MS_REC,
                None::<&str>,
            )?;
            
            Ok(())
        }
        
        async fn unmount_snapshot(&self, id: &str) -> Result<()> {
            let path = self.root.join(id);
            nix::mount::umount(&path)?;
            Ok(())
        }
        
        async fn commit_snapshot(&self, id: &str) -> Result<()> {
            if let Some(info) = self.snapshots.write().await.get_mut(id) {
                info.kind = SnapshotKind::Committed;
            }
            Ok(())
        }
        
        async fn prepare_snapshot(&self, id: &str, parent: &str, labels: HashMap<String, String>) -> Result<String> {
            self.create_snapshot(id, Some(parent), labels).await
        }
    }
    
    async fn copy_dir(src: &PathBuf, dst: &PathBuf) -> Result<()> {
        tokio::fs::create_dir_all(dst).await?;
        let mut entries = tokio::fs::read_dir(src).await?;
        while let Some(entry) = entries.next_entry().await? {
            let src_path = entry.path();
            let dst_path = dst.join(entry.file_name());
            let ft = entry.file_type().await?;
            
            if ft.is_dir() {
                copy_dir(&src_path, &dst_path).await?;
            } else if ft.is_file() {
                tokio::fs::copy(&src_path, &dst_path).await?;
            } else if ft.is_symlink() {
                let target = tokio::fs::read_link(&src_path).await?;
                tokio::fs::symlink(target, &dst_path).await?;
            }
        }
        Ok(())
    }
    
    async fn copy_dir_hardlink(src: &PathBuf, dst: &PathBuf) -> Result<()> {
        tokio::fs::create_dir_all(dst).await?;
        let mut entries = tokio::fs::read_dir(src).await?;
        while let Some(entry) = entries.next_entry().await? {
            let src_path = entry.path();
            let dst_path = dst.join(entry.file_name());
            let ft = entry.file_type().await?;
            
            if ft.is_dir() {
                copy_dir_hardlink(&src_path, &dst_path).await?;
            } else if ft.is_file() {
                // Try hardlink first, fall back to copy
                if tokio::fs::hard_link(&src_path, &dst_path).await.is_err() {
                    tokio::fs::copy(&src_path, &dst_path).await?;
                }
            } else if ft.is_symlink() {
                let target = tokio::fs::read_link(&src_path).await?;
                tokio::fs::symlink(target, &dst_path).await?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    
    #[tokio::test]
    async fn test_overlayfs_snapshotter() {
        let temp_dir = TempDir::new().unwrap();
        let snapshotter = overlayfs::OverlayFsSnapshotter::new(temp_dir.path().to_path_buf()).await.unwrap();
        
        let id = snapshotter.create_snapshot("test1", None, HashMap::new()).await.unwrap();
        assert_eq!(id, "test1");
        
        let id2 = snapshotter.create_snapshot("test2", Some("test1"), HashMap::new()).await.unwrap();
        assert_eq!(id2, "test2");
        
        let snap = snapshotter.get_snapshot("test1").await.unwrap().unwrap();
        assert_eq!(snap.kind, SnapshotKind::Active);
    }
}