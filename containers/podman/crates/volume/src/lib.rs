//! Volume management for rustos-podman
//! Local volumes, CSI integration, bind mounts

use rustos_containerd_csi::{CsiService, v1};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use anyhow::Result;
use tracing::{info, debug};
use std::path::PathBuf;

/// Volume manager
pub struct VolumeManager {
    csi: Arc<CsiService>,
    local_volumes: Arc<RwLock<HashMap<String, Volume>>>,
}

impl VolumeManager {
    pub fn new(csi: Arc<CsiService>) -> Self {
        Self {
            csi,
            local_volumes: Arc::new(RwLock::new(HashMap::new())),
        }
    }
    
    /// Create a volume
    pub async fn create(&self, spec: &VolumeSpec) -> Result<Volume> {
        let volume_id = spec.name.clone().unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        
        info!("Creating volume: {} with driver {}", volume_id, spec.driver);
        
        let volume = if spec.driver == "local" {
            self.create_local_volume(&volume_id, spec).await?
        } else {
            self.create_csi_volume(&volume_id, spec).await?
        };
        
        self.local_volumes.write().await.insert(volume_id.clone(), volume.clone());
        
        Ok(volume)
    }
    
    /// Remove a volume
    pub async fn remove(&self, volume_id: &str, force: bool) -> Result<()> {
        let mut volumes = self.local_volumes.write().await;
        let volume = volumes.get(volume_id)
            .ok_or_else(|| anyhow::anyhow!("Volume not found: {}", volume_id))?;
        
        if !force && volume.ref_count > 0 {
            return Err(anyhow::anyhow!("Volume is in use by {} containers", volume.ref_count));
        }
        
        if volume.driver != "local" {
            // Remove via CSI
            self.csi.into_controller_server().delete_volume(v1::DeleteVolumeRequest {
                volume_id: volume_id.to_string(),
            }).await?;
        } else {
            // Remove local volume
            tokio::fs::remove_dir_all(&volume.mount_point).await.ok();
        }
        
        volumes.remove(volume_id);
        info!("Removed volume: {}", volume_id);
        Ok(())
    }
    
    /// List volumes
    pub async fn list(&self) -> Vec<Volume> {
        self.local_volumes.read().await.values().cloned().collect()
    }
    
    /// Get volume
    pub async fn get(&self, volume_id: &str) -> Option<Volume> {
        self.local_volumes.read().await.get(volume_id).cloned()
    }
    
    /// Inspect volume
    pub async fn inspect(&self, volume_id: &str) -> Result<VolumeInspect> {
        let volume = self.get(volume_id).await
            .ok_or_else(|| anyhow::anyhow!("Volume not found: {}", volume_id))?;
        
        Ok(VolumeInspect {
            name: volume.name.clone(),
            driver: volume.driver.clone(),
            mount_point: volume.mount_point.clone(),
            created_at: volume.created_at,
            labels: volume.labels.clone(),
            options: volume.options.clone(),
            scope: volume.scope.clone(),
            ref_count: volume.ref_count,
        })
    }
    
    /// Prune unused volumes
    pub async fn prune(&self) -> Result<PruneReport> {
        let mut volumes = self.local_volumes.write().await;
        let mut removed = Vec::new();
        let mut reclaimed = 0u64;
        
        volumes.retain(|id, volume| {
            if volume.ref_count == 0 {
                removed.push(id.clone());
                // Calculate size would need disk usage
                reclaimed += 0;
                false
            } else {
                true
            }
        });
        
        Ok(PruneReport { removed, reclaimed_space: reclaimed })
    }
    
    async fn create_local_volume(&self, volume_id: &str, spec: &VolumeSpec) -> Result<Volume> {
        let mount_point = PathBuf::from("/var/lib/rustos-podman/volumes").join(volume_id);
        tokio::fs::create_dir_all(&mount_point).await?;
        
        Ok(Volume {
            id: volume_id.to_string(),
            name: spec.name.clone().unwrap_or_else(|| volume_id.to_string()),
            driver: "local".to_string(),
            mount_point,
            created_at: chrono::Utc::now(),
            labels: spec.labels.clone(),
            options: spec.options.clone(),
            scope: "local".to_string(),
            ref_count: 0,
        })
    }
    
    async fn create_csi_volume(&self, volume_id: &str, spec: &VolumeSpec) -> Result<Volume> {
        let response = self.csi.into_controller_server().create_volume(v1::CreateVolumeRequest {
            name: volume_id.to_string(),
            capacity_range: None,
            volume_capabilities: vec![],
            parameters: spec.options.clone(),
            secrets: None,
            volume_content_source: None,
        }).await?;
        
        let volume = response.into_inner().volume.unwrap();
        
        Ok(Volume {
            id: volume.volume_id,
            name: spec.name.clone().unwrap_or_else(|| volume_id.to_string()),
            driver: spec.driver.clone(),
            mount_point: PathBuf::new(),
            created_at: chrono::Utc::now(),
            labels: spec.labels.clone(),
            options: spec.options.clone(),
            scope: "global".to_string(),
            ref_count: 0,
        })
    }
    
    pub async fn mount(&self, volume_id: &str, target: &PathBuf, readonly: bool) -> Result<()> {
        let mut volumes = self.local_volumes.write().await;
        let volume = volumes.get_mut(volume_id)
            .ok_or_else(|| anyhow::anyhow!("Volume not found: {}", volume_id))?;
        
        if volume.driver == "local" {
            // Bind mount
            nix::mount::mount(
                Some(&volume.mount_point),
                target,
                Some("bind"),
                if readonly { nix::mount::MsFlags::MS_BIND | nix::mount::MsFlags::MS_RDONLY } else { nix::mount::MsFlags::MS_BIND },
                None::<&str>,
            )?;
        } else {
            // CSI mount
            let response = self.csi.into_node_server().node_publish_volume(v1::NodePublishVolumeRequest {
                volume_id: volume_id.to_string(),
                target_path: target.to_string_lossy().to_string(),
                volume_capability: None,
                readonly,
                volume_context: volume.options.clone(),
                secrets: None,
            }).await?;
        }
        
        volume.ref_count += 1;
        Ok(())
    }
    
    pub async fn unmount(&self, volume_id: &str, target: &PathBuf) -> Result<()> {
        let mut volumes = self.local_volumes.write().await;
        let volume = volumes.get_mut(volume_id)
            .ok_or_else(|| anyhow::anyhow!("Volume not found: {}", volume_id))?;
        
        if volume.driver == "local" {
            nix::mount::umount(target)?;
        } else {
            // CSI unmount
            self.csi.into_node_server().node_unpublish_volume(v1::NodeUnpublishVolumeRequest {
                volume_id: volume_id.to_string(),
                target_path: target.to_string_lossy().to_string(),
            }).await?;
        }
        
        if volume.ref_count > 0 {
            volume.ref_count -= 1;
        }
        
        Ok(())
    }
}

/// Volume specification
#[derive(Debug, Clone)]
pub struct VolumeSpec {
    pub name: Option<String>,
    pub driver: String,
    pub labels: HashMap<String, String>,
    pub options: HashMap<String, String>,
}

/// Volume representation
#[derive(Debug, Clone)]
pub struct Volume {
    pub id: String,
    pub name: String,
    pub driver: String,
    pub mount_point: PathBuf,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub labels: HashMap<String, String>,
    pub options: HashMap<String, String>,
    pub scope: String,
    pub ref_count: u32,
}

/// Volume inspect output
#[derive(Debug, Clone)]
pub struct VolumeInspect {
    pub name: String,
    pub driver: String,
    pub mount_point: PathBuf,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub labels: HashMap<String, String>,
    pub options: HashMap<String, String>,
    pub scope: String,
    pub ref_count: u32,
}

/// Prune report
#[derive(Debug, Clone)]
pub struct PruneReport {
    pub removed: Vec<String>,
    pub reclaimed_space: u64,
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_volume_spec() {
        let spec = VolumeSpec {
            name: Some("test".to_string()),
            driver: "local".to_string(),
            labels: HashMap::new(),
            options: HashMap::new(),
        };
        
        assert_eq!(spec.driver, "local");
    }
}