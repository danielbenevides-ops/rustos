//! Image management for rustos-containerd
//! OCI image spec, Docker image manifest, pull/push, content-addressable storage

pub mod store;
mod manifest;
mod index;
mod config;
mod diff;
mod tar;
mod docker;

use oci_spec::image::{ImageManifest, ImageIndex, ImageConfiguration, Descriptor};
use oci_distribution::{Client, Registry, Reference};
use rustos_containerd_content::ContentStore;
use rustos_containerd_snapshots::Snapshotter;
use rustos_containerd_metadata::MetadataStore;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{info, debug, error};
use anyhow::Result;
use sha2::{Sha256, Digest};
use digest::Digest as _;

/// Image service for managing container images
pub struct ImageService {
    content: Arc<ContentStore>,
    snapshots: Arc<Snapshotter>,
    metadata: Arc<MetadataStore>,
    client: Arc<Client>,
    images: Arc<RwLock<std::collections::HashMap<String, ImageRecord>>>,
}

#[derive(Debug, Clone)]
pub struct ImageRecord {
    pub name: String,
    pub digest: String,
    pub size: u64,
    pub manifest: ImageManifest,
    pub config: ImageConfiguration,
    pub labels: std::collections::HashMap<String, String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

impl ImageService {
    pub async fn new(
        content: Arc<ContentStore>,
        snapshots: Arc<Snapshotter>,
        metadata: Arc<MetadataStore>,
    ) -> Result<Self> {
        let client = Client::new();
        
        Ok(Self {
            content,
            snapshots,
            metadata,
            client: Arc::new(client),
            images: Arc::new(RwLock::new(std::collections::HashMap::new())),
        })
    }
    
    /// Pull an image from a registry
    pub async fn pull(&self, reference: &str, auth: Option<&AuthConfig>) -> Result<ImageRecord> {
        info!("Pulling image: {}", reference);
        
        let reference: Reference = reference.parse()?;
        let registry = Registry::from_reference(&reference)?;
        
        // Get manifest
        let manifest = self.fetch_manifest(&registry, &reference, auth).await?;
        
        // Get config
        let config = self.fetch_config(&registry, &manifest.config, auth).await?;
        
        // Download layers
        for layer in &manifest.layers {
            self.fetch_layer(&registry, layer, auth).await?;
        }
        
        // Create image record
        let digest = format!("sha256:{}", hex::encode(Sha256::digest(serde_json::to_vec(&manifest)?)));
        let size = manifest.layers.iter().map(|l| l.size).sum();
        
        let record = ImageRecord {
            name: reference.to_string(),
            digest: digest.clone(),
            size,
            manifest,
            config,
            labels: std::collections::HashMap::new(),
            created_at: chrono::Utc::now(),
        };
        
        // Store in metadata
        self.metadata.put_image(&digest, &record).await?;
        
        // Add to index
        self.images.write().await.insert(digest.clone(), record.clone());
        
        info!("Pulled image: {} ({})", reference, digest);
        Ok(record)
    }
    
    /// Push an image to a registry
    pub async fn push(&self, reference: &str, auth: Option<&AuthConfig>) -> Result<()> {
        info!("Pushing image: {}", reference);
        
        // Get image from local store
        let digest = reference.split(':').nth(1).unwrap_or("latest");
        let record = self.images.read().await.get(digest)
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("Image not found: {}", reference))?;
        
        let reference: Reference = reference.parse()?;
        let registry = Registry::from_reference(&reference)?;
        
        // Push manifest
        self.push_manifest(&registry, &reference, &record.manifest, auth).await?;
        
        // Push layers
        for layer in &record.manifest.layers {
            self.push_layer(&registry, layer, auth).await?;
        }
        
        info!("Pushed image: {}", reference);
        Ok(())
    }
    
    /// Get image by name or digest
    pub async fn get(&self, name: &str) -> Result<Option<ImageRecord>> {
        // Check by digest
        if let Some(record) = self.images.read().await.get(name) {
            return Ok(Some(record.clone()));
        }
        
        // Check by name
        for record in self.images.read().await.values() {
            if record.name == name {
                return Ok(Some(record.clone()));
            }
        }
        
        // Check metadata
        if let Some(record) = self.metadata.get_image(name).await? {
            return Ok(Some(record));
        }
        
        Ok(None)
    }
    
    /// List all images
    pub async fn list(&self) -> Vec<ImageRecord> {
        self.images.read().await.values().cloned().collect()
    }
    
    /// Remove an image
    pub async fn remove(&self, name: &str) -> Result<()> {
        if let Some(record) = self.get(name).await? {
            self.images.write().await.remove(&record.digest);
            self.metadata.delete_image(&record.digest).await?;
            
            // Cleanup layers if not referenced
            for layer in &record.manifest.layers {
                self.cleanup_layer(&layer.digest).await?;
            }
            
            info!("Removed image: {}", record.digest);
        }
        Ok(())
    }
    
    /// Create a snapshot from image
    pub async fn create_snapshot(&self, image: &ImageRecord, snapshot_id: &str) -> Result<String> {
        let diff_ids = &image.config.rootfs.diff_ids;
        let mut parent = None;
        
        for diff_id in diff_ids {
            let layer = image.manifest.layers.iter()
                .find(|l| l.digest == *diff_id)
                .ok_or_else(|| anyhow::anyhow!("Layer not found: {}", diff_id))?;
            
            let snapshot = self.snapshots.create_snapshot(snapshot_id, parent, &layer.digest).await?;
            parent = Some(snapshot);
        }
        
        Ok(parent.unwrap())
    }
    
    // Private methods
    
    async fn fetch_manifest(&self, registry: &Registry, reference: &Reference, auth: Option<&AuthConfig>) -> Result<ImageManifest> {
        let manifest = registry.pull_manifest(reference, auth).await?;
        Ok(manifest)
    }
    
    async fn fetch_config(&self, registry: &Registry, descriptor: &Descriptor, auth: Option<&AuthConfig>) -> Result<ImageConfiguration> {
        let config = registry.pull_blob(reference, descriptor, auth).await?;
        let config: ImageConfiguration = serde_json::from_slice(&config)?;
        Ok(config)
    }
    
    async fn fetch_layer(&self, registry: &Registry, descriptor: &Descriptor, auth: Option<&AuthConfig>) -> Result<()> {
        let data = registry.pull_blob(reference, descriptor, auth).await?;
        
        // Verify digest
        let digest = format!("sha256:{}", hex::encode(Sha256::digest(&data)));
        if digest != descriptor.digest {
            return Err(anyhow::anyhow!("Layer digest mismatch: expected {}, got {}", descriptor.digest, digest));
        }
        
        // Store in content store
        self.content.write(&descriptor.digest, &data).await?;
        
        Ok(())
    }
    
    async fn push_manifest(&self, registry: &Registry, reference: &Reference, manifest: &ImageManifest, auth: Option<&AuthConfig>) -> Result<()> {
        registry.push_manifest(reference, manifest, auth).await?;
        Ok(())
    }
    
    async fn push_layer(&self, registry: &Registry, descriptor: &Descriptor, auth: Option<&AuthConfig>) -> Result<()> {
        let data = self.content.read(&descriptor.digest).await?;
        registry.push_blob(reference, descriptor, &data, auth).await?;
        Ok(())
    }
    
    async fn cleanup_layer(&self, digest: &str) -> Result<()> {
        // Check if layer is referenced by other images
        let referenced = self.images.read().await.values().any(|img| {
            img.manifest.layers.iter().any(|l| l.digest == digest)
        });
        
        if !referenced {
            self.content.delete(digest).await?;
        }
        
        Ok(())
    }
}

/// Authentication configuration for registry
#[derive(Debug, Clone)]
pub struct AuthConfig {
    pub username: String,
    pub password: String,
    pub auth: Option<String>,
    pub identity_token: Option<String>,
    pub registry_token: Option<String>,
}

impl Default for AuthConfig {
    fn default() -> Self {
        Self {
            username: String::new(),
            password: String::new(),
            auth: None,
            identity_token: None,
            registry_token: None,
        }
    }
}

/// Image manifest handling
mod manifest {
    use super::*;
    
    pub fn create_manifest(config: &ImageConfiguration, layers: &[Descriptor]) -> ImageManifest {
        ImageManifest {
            schema_version: 2,
            media_type: "application/vnd.oci.image.manifest.v1+json".to_string(),
            config: Descriptor {
                media_type: "application/vnd.oci.image.config.v1+json".to_string(),
                size: serde_json::to_vec(config).unwrap().len() as i64,
                digest: format!("sha256:{}", hex::encode(Sha256::digest(serde_json::to_vec(config).unwrap()))),
                data: None,
                annotations: None,
            },
            layers: layers.to_vec(),
            annotations: None,
            subject: None,
        }
    }
}

/// Image index handling (multi-platform)
mod index {
    use super::*;
    
    pub fn create_index(manifests: &[Descriptor]) -> ImageIndex {
        ImageIndex {
            schema_version: 2,
            media_type: "application/vnd.oci.image.index.v1+json".to_string(),
            manifests: manifests.to_vec(),
            annotations: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_auth_config_default() {
        let auth = AuthConfig::default();
        assert!(auth.username.is_empty());
    }
}