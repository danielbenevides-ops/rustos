//! Metadata store for rustos-containerd
//! Uses sled embedded database for persistence

use sled::Db;
use std::path::Path;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{info, debug, error};
use anyhow::Result;
use serde::{Serialize, Deserialize};
use chrono::{DateTime, Utc};
use uuid::Uuid;

/// Metadata store using sled
pub struct MetadataStore {
    db: Arc<Db>,
    images: Arc<sled::Tree>,
    containers: Arc<sled::Tree>,
    blobs: Arc<sled::Tree>,
    snapshots: Arc<sled::Tree>,
    networks: Arc<sled::Tree>,
    volumes: Arc<sled::Tree>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageRecord {
    pub name: String,
    pub digest: String,
    pub size: u64,
    pub manifest: serde_json::Value,
    pub config: serde_json::Value,
    pub labels: std::collections::HashMap<String, String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerRecord {
    pub id: String,
    pub name: String,
    pub image: String,
    pub runtime: String,
    pub spec: serde_json::Value,
    pub state: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub labels: std::collections::HashMap<String, String>,
    pub annotations: std::collections::HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlobRecord {
    pub digest: String,
    pub size: u64,
    pub created_at: DateTime<Utc>,
    pub labels: std::collections::HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotRecord {
    pub id: String,
    pub parent: Option<String>,
    pub kind: String,
    pub size: u64,
    pub created_at: DateTime<Utc>,
    pub labels: std::collections::HashMap<String, String>,
}

impl MetadataStore {
    pub async fn new(path: &Path) -> Result<Self> {
        let config = sled::Config::new()
            .path(path)
            .use_compression(true)
            .compression_factor(10)
            .mode(sled::Mode::HighThroughput);
        
        let db = Arc::new(config.open()?);
        
        let images = Arc::new(db.open_tree("images")?);
        let containers = Arc::new(db.open_tree("containers")?);
        let blobs = Arc::new(db.open_tree("blobs")?);
        let snapshots = Arc::new(db.open_tree("snapshots")?);
        let networks = Arc::new(db.open_tree("networks")?);
        let volumes = Arc::new(db.open_tree("volumes")?);
        
        Ok(Self {
            db,
            images,
            containers,
            blobs,
            snapshots,
            networks,
            volumes,
        })
    }
    
    // Image operations
    
    pub async fn put_image(&self, digest: &str, record: &ImageRecord) -> Result<()> {
        let key = digest.as_bytes();
        let value = serde_json::to_vec(record)?;
        self.images.insert(key, value)?;
        self.images.flush_async().await?;
        Ok(())
    }
    
    pub async fn get_image(&self, digest: &str) -> Result<Option<ImageRecord>> {
        let key = digest.as_bytes();
        if let Some(value) = self.images.get(key)? {
            let record = serde_json::from_slice(&value)?;
            Ok(Some(record))
        } else {
            Ok(None)
        }
    }
    
    pub async fn delete_image(&self, digest: &str) -> Result<()> {
        self.images.remove(digest.as_bytes())?;
        self.images.flush_async().await?;
        Ok(())
    }
    
    pub async fn list_images(&self) -> Result<Vec<ImageRecord>> {
        let mut images = Vec::new();
        for result in self.images.iter() {
            let (_, value) = result?;
            let record = serde_json::from_slice(&value)?;
            images.push(record);
        }
        Ok(images)
    }
    
    // Container operations
    
    pub async fn put_container(&self, id: &str, record: &ContainerRecord) -> Result<()> {
        let key = id.as_bytes();
        let value = serde_json::to_vec(record)?;
        self.containers.insert(key, value)?;
        self.containers.flush_async().await?;
        Ok(())
    }
    
    pub async fn get_container(&self, id: &str) -> Result<Option<ContainerRecord>> {
        let key = id.as_bytes();
        if let Some(value) = self.containers.get(key)? {
            let record = serde_json::from_slice(&value)?;
            Ok(Some(record))
        } else {
            Ok(None)
        }
    }
    
    pub async fn delete_container(&self, id: &str) -> Result<()> {
        self.containers.remove(id.as_bytes())?;
        self.containers.flush_async().await?;
        Ok(())
    }
    
    pub async fn list_containers(&self) -> Result<Vec<ContainerRecord>> {
        let mut containers = Vec::new();
        for result in self.containers.iter() {
            let (_, value) = result?;
            let record = serde_json::from_slice(&value)?;
            containers.push(record);
        }
        Ok(containers)
    }
    
    // Blob operations
    
    pub async fn put_blob(&self, digest: &str, size: u64) -> Result<()> {
        let record = BlobRecord {
            digest: digest.to_string(),
            size,
            created_at: Utc::now(),
            labels: std::collections::HashMap::new(),
        };
        let key = digest.as_bytes();
        let value = serde_json::to_vec(&record)?;
        self.blobs.insert(key, value)?;
        self.blobs.flush_async().await?;
        Ok(())
    }
    
    pub async fn get_blob(&self, digest: &str) -> Result<Option<BlobRecord>> {
        let key = digest.as_bytes();
        if let Some(value) = self.blobs.get(key)? {
            let record = serde_json::from_slice(&value)?;
            Ok(Some(record))
        } else {
            Ok(None)
        }
    }
    
    pub async fn delete_blob(&self, digest: &str) -> Result<()> {
        self.blobs.remove(digest.as_bytes())?;
        self.blobs.flush_async().await?;
        Ok(())
    }
    
    pub async fn list_blobs(&self) -> Result<Vec<BlobRecord>> {
        let mut blobs = Vec::new();
        for result in self.blobs.iter() {
            let (_, value) = result?;
            let record = serde_json::from_slice(&value)?;
            blobs.push(record);
        }
        Ok(blobs)
    }
    
    // Snapshot operations
    
    pub async fn put_snapshot(&self, id: &str, record: &SnapshotRecord) -> Result<()> {
        let key = id.as_bytes();
        let value = serde_json::to_vec(record)?;
        self.snapshots.insert(key, value)?;
        self.snapshots.flush_async().await?;
        Ok(())
    }
    
    pub async fn get_snapshot(&self, id: &str) -> Result<Option<SnapshotRecord>> {
        let key = id.as_bytes();
        if let Some(value) = self.snapshots.get(key)? {
            let record = serde_json::from_slice(&value)?;
            Ok(Some(record))
        } else {
            Ok(None)
        }
    }
    
    pub async fn delete_snapshot(&self, id: &str) -> Result<()> {
        self.snapshots.remove(id.as_bytes())?;
        self.snapshots.flush_async().await?;
        Ok(())
    }
    
    pub async fn list_snapshots(&self) -> Result<Vec<SnapshotRecord>> {
        let mut snapshots = Vec::new();
        for result in self.snapshots.iter() {
            let (_, value) = result?;
            let record = serde_json::from_slice(&value)?;
            snapshots.push(record);
        }
        Ok(snapshots)
    }
    
    // Generic operations
    
    pub async fn get(&self, tree: &str, key: &str) -> Result<Option<Vec<u8>>> {
        let tree = self.get_tree(tree)?;
        Ok(tree.get(key.as_bytes())?.map(|v| v.to_vec()))
    }
    
    pub async fn put(&self, tree: &str, key: &str, value: &[u8]) -> Result<()> {
        let tree = self.get_tree(tree)?;
        tree.insert(key.as_bytes(), value)?;
        tree.flush_async().await?;
        Ok(())
    }
    
    pub async fn delete(&self, tree: &str, key: &str) -> Result<()> {
        let tree = self.get_tree(tree)?;
        tree.remove(key.as_bytes())?;
        tree.flush_async().await?;
        Ok(())
    }
    
    fn get_tree(&self, name: &str) -> Result<Arc<sled::Tree>> {
        match name {
            "images" => Ok(self.images.clone()),
            "containers" => Ok(self.containers.clone()),
            "blobs" => Ok(self.blobs.clone()),
            "snapshots" => Ok(self.snapshots.clone()),
            "networks" => Ok(self.networks.clone()),
            "volumes" => Ok(self.volumes.clone()),
            _ => {
                let tree = Arc::new(self.db.open_tree(name)?);
                Ok(tree)
            }
        }
    }
    
    /// Backup database
    pub async fn backup(&self, path: &Path) -> Result<()> {
        self.db.export(path.to_str().unwrap())?;
        Ok(())
    }
    
    /// Get database size
    pub async fn size(&self) -> Result<u64> {
        Ok(self.db.size_on_disk()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    
    #[tokio::test]
    async fn test_metadata_store() {
        let temp_dir = TempDir::new().unwrap();
        let store = MetadataStore::new(temp_dir.path()).await.unwrap();
        
        let image = ImageRecord {
            name: "test:latest".to_string(),
            digest: "sha256:abc123".to_string(),
            size: 1024,
            manifest: serde_json::json!({}),
            config: serde_json::json!({}),
            labels: std::collections::HashMap::new(),
            created_at: Utc::now(),
        };
        
        store.put_image(&image.digest, &image).await.unwrap();
        let retrieved = store.get_image(&image.digest).await.unwrap().unwrap();
        
        assert_eq!(retrieved.name, image.name);
        assert_eq!(retrieved.digest, image.digest);
    }
}