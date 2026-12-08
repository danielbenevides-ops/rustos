//! Storage backend for registry

use std::path::{Path, PathBuf};
use anyhow::Result;
use async_trait::async_trait;
use sha2::{Sha256, Digest};
use tokio::fs;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// Storage backend trait
#[async_trait]
pub trait Storage: Send + Sync {
    async fn put_blob(&self, digest: &str, data: &[u8]) -> Result<()>;
    async fn get_blob(&self, digest: &str) -> Result<Option<Vec<u8>>>;
    async fn has_blob(&self, digest: &str) -> Result<bool>;
    async fn delete_blob(&self, digest: &str) -> Result<()>;
    
    async fn put_manifest(&self, name: &str, reference: &str, data: &[u8], media_type: &str) -> Result<()>;
    async fn get_manifest(&self, name: &str, reference: &str) -> Result<Option<(Vec<u8>, String)>>;
    async fn delete_manifest(&self, name: &str, reference: &str) -> Result<()>;
    
    async fn list_tags(&self, name: &str) -> Result<Vec<String>>;
    async fn list_repositories(&self) -> Result<Vec<String>>;
    
    async fn begin_upload(&self) -> Result<String>; // Returns upload UUID
    async fn upload_chunk(&self, uuid: &str, offset: u64, data: &[u8]) -> Result<()>;
    async fn complete_upload(&self, uuid: &str, digest: &str) -> Result<()>;
    async fn cancel_upload(&self, uuid: &str) -> Result<()>;
}

/// Filesystem storage backend
pub struct FilesystemStorage {
    root: PathBuf,
    blobs_dir: PathBuf,
    manifests_dir: PathBuf,
    uploads_dir: PathBuf,
}

impl FilesystemStorage {
    pub async fn new(root: &Path) -> Result<Self> {
        let blobs_dir = root.join("blobs");
        let manifests_dir = root.join("manifests");
        let uploads_dir = root.join("uploads");
        
        fs::create_dir_all(&blobs_dir).await?;
        fs::create_dir_all(&manifests_dir).await?;
        fs::create_dir_all(&uploads_dir).await?;
        
        // Create sha256 subdirectory
        fs::create_dir_all(blobs_dir.join("sha256")).await?;
        
        Ok(Self {
            root: root.to_path_buf(),
            blobs_dir,
            manifests_dir,
            uploads_dir,
        })
    }

    fn blob_path(&self, digest: &str) -> PathBuf {
        // digest format: sha256:abc123...
        let hash = digest.strip_prefix("sha256:").unwrap_or(digest);
        self.blobs_dir.join("sha256").join(&hash[..2]).join(&hash[2..])
    }

    fn manifest_path(&self, name: &str, reference: &str) -> PathBuf {
        self.manifests_dir.join(name).join(reference)
    }

    fn upload_path(&self, uuid: &str) -> PathBuf {
        self.uploads_dir.join(uuid)
    }
}

#[async_trait]
impl Storage for FilesystemStorage {
    async fn put_blob(&self, digest: &str, data: &[u8]) -> Result<()> {
        let path = self.blob_path(digest);
        fs::create_dir_all(path.parent().unwrap()).await?;
        
        // Verify digest
        let mut hasher = Sha256::new();
        hasher.update(data);
        let computed = format!("sha256:{}", hex::encode(hasher.finalize()));
        
        if computed != digest {
            return Err(anyhow::anyhow!("Digest mismatch"));
        }
        
        fs::write(&path, data).await?;
        Ok(())
    }

    async fn get_blob(&self, digest: &str) -> Result<Option<Vec<u8>>> {
        let path = self.blob_path(digest);
        if !path.exists() {
            return Ok(None);
        }
        let data = fs::read(&path).await?;
        Ok(Some(data))
    }

    async fn has_blob(&self, digest: &str) -> Result<bool> {
        Ok(self.blob_path(digest).exists())
    }

    async fn delete_blob(&self, digest: &str) -> Result<()> {
        let path = self.blob_path(digest);
        if path.exists() {
            fs::remove_file(&path).await?;
        }
        Ok(())
    }

    async fn put_manifest(&self, name: &str, reference: &str, data: &[u8], media_type: &str) -> Result<()> {
        let path = self.manifest_path(name, reference);
        fs::create_dir_all(path.parent().unwrap()).await?;
        
        // Store with media type as extension
        let ext = media_type.replace('/', "_").replace('+', "_");
        let final_path = path.with_extension(ext);
        
        fs::write(&final_path, data).await?;
        
        // Also create link for tag if reference is a tag
        if !reference.starts_with("sha256:") {
            let tag_path = self.manifests_dir.join(name).join("tags").join(reference);
            fs::create_dir_all(tag_path.parent().unwrap()).await?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::symlink;
                let _ = fs::remove_file(&tag_path).await;
                symlink(&final_path, &tag_path)?;
            }
        }
        
        Ok(())
    }

    async fn get_manifest(&self, name: &str, reference: &str) -> Result<Option<(Vec<u8>, String)>> {
        let path = self.manifest_path(name, reference);
        
        // Try exact match first
        if path.exists() {
            let data = fs::read(&path).await?;
            let media_type = path.extension()
                .and_then(|e| e.to_str())
                .map(|e| e.replace('_', "/").replace('_', "+"))
                .unwrap_or_else(|| "application/vnd.oci.image.manifest.v1+json".to_string());
            return Ok(Some((data, media_type)));
        }
        
        // Try tag lookup
        let tag_path = self.manifests_dir.join(name).join("tags").join(reference);
        if tag_path.exists() {
            let target = fs::read_link(&tag_path).await?;
            let data = fs::read(&target).await?;
            let media_type = target.extension()
                .and_then(|e| e.to_str())
                .map(|e| e.replace('_', "/").replace('_', "+"))
                .unwrap_or_else(|| "application/vnd.oci.image.manifest.v1+json".to_string());
            return Ok(Some((data, media_type)));
        }
        
        Ok(None)
    }

    async fn delete_manifest(&self, name: &str, reference: &str) -> Result<()> {
        let path = self.manifest_path(name, reference);
        if path.exists() {
            fs::remove_file(&path).await?;
        }
        
        // Also remove tag link
        let tag_path = self.manifests_dir.join(name).join("tags").join(reference);
        if tag_path.exists() {
            fs::remove_file(&tag_path).await?;
        }
        
        Ok(())
    }

    async fn list_tags(&self, name: &str) -> Result<Vec<String>> {
        let tags_dir = self.manifests_dir.join(name).join("tags");
        if !tags_dir.exists() {
            return Ok(vec![]);
        }
        
        let mut tags = Vec::new();
        let mut entries = fs::read_dir(&tags_dir).await?;
        while let Some(entry) = entries.next_entry().await? {
            if let Some(name) = entry.file_name().to_str() {
                tags.push(name.to_string());
            }
        }
        Ok(tags)
    }

    async fn list_repositories(&self) -> Result<Vec<String>> {
        let mut repos = Vec::new();
        if !self.manifests_dir.exists() {
            return Ok(repos);
        }
        
        let mut entries = fs::read_dir(&self.manifests_dir).await?;
        while let Some(entry) = entries.next_entry().await? {
            let meta = entry.metadata().await?;
            if meta.is_dir() {
                if let Some(name) = entry.file_name().to_str() {
                    if name != "tags" {
                        repos.push(name.to_string());
                    }
                }
            }
        }
        Ok(repos)
    }

    async fn begin_upload(&self) -> Result<String> {
        let uuid = uuid::Uuid::new_v4().to_string();
        let path = self.upload_path(&uuid);
        fs::create_dir_all(&path).await?;
        fs::write(path.join("offset"), b"0").await?;
        Ok(uuid)
    }

    async fn upload_chunk(&self, uuid: &str, offset: u64, data: &[u8]) -> Result<()> {
        let path = self.upload_path(uuid);
        let data_file = path.join("data");
        
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&data_file)
            .await?;
        
        file.write_all(data).await?;
        
        // Update offset
        let new_offset = offset + data.len() as u64;
        fs::write(path.join("offset"), new_offset.to_string()).await?;
        
        Ok(())
    }

    async fn complete_upload(&self, uuid: &str, digest: &str) -> Result<()> {
        let path = self.upload_path(uuid);
        let data_file = path.join("data");
        
        if !data_file.exists() {
            return Err(anyhow::anyhow!("Upload not found"));
        }
        
        let data = fs::read(&data_file).await?;
        
        // Verify digest
        let mut hasher = Sha256::new();
        hasher.update(&data);
        let computed = format!("sha256:{}", hex::encode(hasher.finalize()));
        
        if computed != digest {
            return Err(anyhow::anyhow!("Digest mismatch on upload completion"));
        }
        
        // Move to blobs
        self.put_blob(digest, &data).await?;
        
        // Clean up upload
        fs::remove_dir_all(&path).await?;
        
        Ok(())
    }

    async fn cancel_upload(&self, uuid: &str) -> Result<()> {
        let path = self.upload_path(uuid);
        if path.exists() {
            fs::remove_dir_all(&path).await?;
        }
        Ok(())
    }
}

/// Storage backend factory
pub struct StorageBackend;

impl StorageBackend {
    pub async fn new(config: &crate::RegistryConfig) -> Result<Box<dyn Storage>> {
        match &config.storage.backend {
            crate::StorageBackend::Filesystem => {
                Ok(Box::new(FilesystemStorage::new(&config.data_dir).await?))
            }
            crate::StorageBackend::S3(cfg) => {
                // Would implement S3 storage
                Err(anyhow::anyhow!("S3 storage not yet implemented"))
            }
            crate::StorageBackend::Azure(cfg) => {
                Err(anyhow::anyhow!("Azure storage not yet implemented"))
            }
            crate::StorageBackend::GCS(cfg) => {
                Err(anyhow::anyhow!("GCS storage not yet implemented"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_filesystem_storage() {
        let temp = tempfile::tempdir().unwrap();
        let storage = FilesystemStorage::new(temp.path()).await.unwrap();
        
        let digest = "sha256:abc123";
        let data = b"hello world";
        
        storage.put_blob(digest, data).await.unwrap();
        assert!(storage.has_blob(digest).await.unwrap());
        
        let retrieved = storage.get_blob(digest).await.unwrap();
        assert_eq!(retrieved, Some(data.to_vec()));
    }
}