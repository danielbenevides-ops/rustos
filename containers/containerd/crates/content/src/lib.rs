//! Content-addressable storage for rustos-containerd
//! Implements content store with deduplication, compression, and verification

use std::path::{Path, PathBuf};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tracing::{info, debug, error};
use anyhow::Result;
use sha2::{Sha256, Digest};
use digest::Digest as _;
use rustos_containerd_metadata::MetadataStore;

/// Content store for blob storage
pub struct ContentStore {
    root: PathBuf,
    blobs: PathBuf,
    ingest: PathBuf,
    metadata: Arc<MetadataStore>,
    writers: Arc<RwLock<HashMap<String, IngestWriter>>>,
}

#[derive(Debug)]
struct IngestWriter {
    path: PathBuf,
    file: tokio::fs::File,
    hasher: Sha256,
    size: u64,
    expected_digest: Option<String>,
}

impl ContentStore {
    pub async fn new(root: &Path) -> Result<Self> {
        let blobs = root.join("blobs");
        let ingest = root.join("ingest");
        
        tokio::fs::create_dir_all(&blobs).await?;
        tokio::fs::create_dir_all(&ingest).await?;
        
        // Create sha256 subdirectory for blobs
        tokio::fs::create_dir_all(blobs.join("sha256")).await?;
        
        let metadata = Arc::new(MetadataStore::new(root.join("metadata")).await?);
        
        Ok(Self {
            root: root.to_path_buf(),
            blobs,
            ingest,
            metadata,
            writers: Arc::new(RwLock::new(HashMap::new())),
        })
    }
    
    /// Write content to store, returns digest
    pub async fn write(&self, data: &[u8]) -> Result<String> {
        let digest = self.digest(data);
        let path = self.blob_path(&digest);
        
        // Check if already exists
        if path.exists() {
            // Verify existing content
            let existing = tokio::fs::read(&path).await?;
            if self.digest(&existing) == digest {
                debug!("Content already exists: {}", digest);
                return Ok(digest);
            }
        }
        
        // Write new content
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        tokio::fs::write(&path, data).await?;
        
        // Update metadata
        self.metadata.put_blob(&digest, data.len() as u64).await?;
        
        info!("Stored content: {} ({} bytes)", digest, data.len());
        Ok(digest)
    }
    
    /// Read content by digest
    pub async fn read(&self, digest: &str) -> Result<Vec<u8>> {
        let path = self.blob_path(digest);
        let data = tokio::fs::read(&path).await?;
        
        // Verify digest
        if self.digest(&data) != digest {
            return Err(anyhow::anyhow!("Content digest mismatch for {}", digest));
        }
        
        Ok(data)
    }
    
    /// Check if content exists
    pub async fn exists(&self, digest: &str) -> bool {
        self.blob_path(digest).exists()
    }
    
    /// Delete content
    pub async fn delete(&self, digest: &str) -> Result<()> {
        let path = self.blob_path(digest);
        if path.exists() {
            tokio::fs::remove_file(&path).await?;
            self.metadata.delete_blob(digest).await?;
            info!("Deleted content: {}", digest);
        }
        Ok(())
    }
    
    /// Get content info
    pub async fn info(&self, digest: &str) -> Result<ContentInfo> {
        let path = self.blob_path(digest);
        let metadata = self.metadata.get_blob(digest).await?
            .ok_or_else(|| anyhow::anyhow!("Content not found: {}", digest))?;
        
        Ok(ContentInfo {
            digest: digest.to_string(),
            size: metadata.size,
            created_at: metadata.created_at,
            labels: metadata.labels,
        })
    }
    
    /// Start ingest session for large content
    pub async fn start_ingest(&self, expected_digest: Option<&str>) -> Result<String> {
        let id = uuid::Uuid::new_v4().to_string();
        let path = self.ingest.join(&id);
        tokio::fs::create_dir_all(&path).await?;
        
        let file = tokio::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .open(&path.join("data"))
            .await?;
        
        let writer = IngestWriter {
            path: path.join("data"),
            file,
            hasher: Sha256::new(),
            size: 0,
            expected_digest: expected_digest.map(|s| s.to_string()),
        };
        
        self.writers.write().await.insert(id.clone(), writer);
        Ok(id)
    }
    
    /// Write to ingest session
    pub async fn ingest_write(&self, id: &str, data: &[u8]) -> Result<()> {
        let mut writers = self.writers.write().await;
        let writer = writers.get_mut(id)
            .ok_or_else(|| anyhow::anyhow!("Ingest session not found: {}", id))?;
        
        writer.file.write_all(data).await?;
        writer.hasher.update(data);
        writer.size += data.len() as u64;
        
        Ok(())
    }
    
    /// Finish ingest session
    pub async fn finish_ingest(&self, id: &str) -> Result<String> {
        let mut writers = self.writers.write().await;
        let writer = writers.remove(id)
            .ok_or_else(|| anyhow::anyhow!("Ingest session not found: {}", id))?;
        
        writer.file.flush().await?;
        drop(writer.file);
        
        let digest = format!("sha256:{}", hex::encode(writer.hasher.finalize()));
        
        // Verify expected digest
        if let Some(expected) = writer.expected_digest {
            if expected != digest {
                tokio::fs::remove_file(&writer.path).await.ok();
                return Err(anyhow::anyhow!("Digest mismatch: expected {}, got {}", expected, digest));
            }
        }
        
        // Move to blobs
        let final_path = self.blob_path(&digest);
        if let Some(parent) = final_path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        tokio::fs::rename(&writer.path, &final_path).await?;
        
        // Cleanup ingest dir
        tokio::fs::remove_dir_all(&writer.path.parent().unwrap()).await.ok();
        
        // Update metadata
        self.metadata.put_blob(&digest, writer.size).await?;
        
        info!("Completed ingest: {} ({} bytes)", digest, writer.size);
        Ok(digest)
    }
    
    /// Cancel ingest session
    pub async fn cancel_ingest(&self, id: &str) -> Result<()> {
        let mut writers = self.writers.write().await;
        if let Some(writer) = writers.remove(id) {
            drop(writer.file);
            tokio::fs::remove_dir_all(&writer.path.parent().unwrap()).await.ok();
        }
        Ok(())
    }
    
    /// Get blob path
    fn blob_path(&self, digest: &str) -> PathBuf {
        // Format: sha256/ab/cd/ef... (first 2 chars as subdir)
        if let Some(stripped) = digest.strip_prefix("sha256:") {
            if stripped.len() >= 2 {
                let (prefix, rest) = stripped.split_at(2);
                self.blobs.join("sha256").join(prefix).join(rest)
            } else {
                self.blobs.join("sha256").join(stripped)
            }
        } else {
            self.blobs.join("sha256").join(digest)
        }
    }
    
    /// Compute SHA256 digest
    fn digest(&self, data: &[u8]) -> String {
        format!("sha256:{}", hex::encode(Sha256::digest(data)))
    }
    
    /// Garbage collect unreferenced blobs
    pub async fn gc(&self, referenced: &[String]) -> Result<Vec<String>> {
        let mut deleted = Vec::new();
        let ref_set: std::collections::HashSet<_> = referenced.iter().collect();
        
        let mut entries = tokio::fs::read_dir(self.blobs.join("sha256")).await?;
        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            if path.is_dir() {
                // Recurse into subdir
                let mut sub_entries = tokio::fs::read_dir(&path).await?;
                while let Some(sub_entry) = sub_entries.next_entry().await? {
                    let sub_path = sub_entry.path();
                    let digest = format!("sha256:{}{}", path.file_name().unwrap().to_string_lossy(), sub_path.file_name().unwrap().to_string_lossy());
                    
                    if !ref_set.contains(&digest) {
                        tokio::fs::remove_file(&sub_path).await?;
                        self.metadata.delete_blob(&digest).await?;
                        deleted.push(digest);
                    }
                }
            }
        }
        
        info!("Garbage collected {} blobs", deleted.len());
        Ok(deleted)
    }
}

#[derive(Debug, Clone)]
pub struct ContentInfo {
    pub digest: String,
    pub size: u64,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub labels: HashMap<String, String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    
    #[tokio::test]
    async fn test_content_store() {
        let temp_dir = TempDir::new().unwrap();
        let store = ContentStore::new(temp_dir.path()).await.unwrap();
        
        let data = b"hello world";
        let digest = store.write(data).await.unwrap();
        
        assert!(store.exists(&digest).await);
        
        let read_data = store.read(&digest).await.unwrap();
        assert_eq!(read_data, data);
        
        let info = store.info(&digest).await.unwrap();
        assert_eq!(info.size, data.len() as u64);
    }
    
    #[tokio::test]
    async fn test_ingest() {
        let temp_dir = TempDir::new().unwrap();
        let store = ContentStore::new(temp_dir.path()).await.unwrap();
        
        let id = store.start_ingest(None).await.unwrap();
        store.ingest_write(&id, b"chunk1").await.unwrap();
        store.ingest_write(&id, b"chunk2").await.unwrap();
        let digest = store.finish_ingest(&id).await.unwrap();
        
        let data = store.read(&digest).await.unwrap();
        assert_eq!(data, b"chunk1chunk2");
    }
}