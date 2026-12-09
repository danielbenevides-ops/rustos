//! OCI Layer Management

use std::path::PathBuf;
use anyhow::{Result, Context};
use tracing::{info, debug};
use flate2::write::GzEncoder;
use flate2::Compression;
use tar::Builder;
use sha2::{Sha256, Digest};

/// Layer manager for OCI images
pub struct LayerManager {
    work_dir: PathBuf,
    compression_level: u32,
}

impl LayerManager {
    pub fn new(work_dir: PathBuf, compression_level: u32) -> Result<Self> {
        std::fs::create_dir_all(&work_dir)
            .context("Failed to create layer work directory")?;

        Ok(Self {
            work_dir,
            compression_level,
        })
    }

    /// Create a layer tarball from a rootfs directory
    pub fn create_layer(&self, rootfs: &PathBuf, layer_name: &str) -> Result<LayerInfo> {
        info!("Creating layer from rootfs: {:?}", rootfs);

        let layer_tar = self.work_dir.join(format!("{}.tar", layer_name));
        let layer_tar_gz = self.work_dir.join(format!("{}.tar.gz", layer_name));

        // Create tar archive
        let tar_file = std::fs::File::create(&layer_tar)
            .context("Failed to create layer tar file")?;
        
        let mut builder = Builder::new(tar_file);
        builder.append_dir_all(".", rootfs)
            .context("Failed to add rootfs to tar")?;
        builder.finish()
            .context("Failed to finish tar archive")?;

        // Compress with gzip
        let tar_content = std::fs::read(&layer_tar)?;
        let mut encoder = GzEncoder::new(Vec::new(), Compression::new(self.compression_level));
        std::io::Write::write_all(&mut encoder, &tar_content)?;
        let compressed = encoder.finish()?;
        
        std::fs::write(&layer_tar_gz, &compressed)
            .context("Failed to write compressed layer")?;

        // Calculate digest
        let mut hasher = Sha256::new();
        hasher.update(&compressed);
        let digest = format!("sha256:{:x}", hasher.finalize());
        
        let size = compressed.len() as u64;

        // Clean up uncompressed tar
        let _ = std::fs::remove_file(&layer_tar);

        let layer_info = LayerInfo {
            digest,
            size,
            path: layer_tar_gz,
            media_type: "application/vnd.oci.image.layer.v1.tar+gzip".to_string(),
        };

        debug!("Created layer: {} (size: {})", layer_info.digest, size);
        Ok(layer_info)
    }

    /// Create a layer from a directory of files
    pub fn create_layer_from_files(&self, files: Vec<(PathBuf, PathBuf)>, layer_name: &str) -> Result<LayerInfo> {
        info!("Creating layer from files: {}", layer_name);

        let layer_tar = self.work_dir.join(format!("{}.tar", layer_name));
        let layer_tar_gz = self.work_dir.join(format!("{}.tar.gz", layer_name));

        let tar_file = std::fs::File::create(&layer_tar)
            .context("Failed to create layer tar file")?;
        
        let mut builder = Builder::new(tar_file);
        
        for (src, dest) in files {
            if src.is_dir() {
                builder.append_dir_all(dest, src)
                    .context("Failed to add directory to tar")?;
            } else {
                builder.append_path_with_name(&src, dest)
                    .context("Failed to add file to tar")?;
            }
        }
        
        builder.finish()
            .context("Failed to finish tar archive")?;

        // Compress
        let tar_content = std::fs::read(&layer_tar)?;
        let mut encoder = GzEncoder::new(Vec::new(), Compression::new(self.compression_level));
        std::io::Write::write_all(&mut encoder, &tar_content)?;
        let compressed = encoder.finish()?;
        
        std::fs::write(&layer_tar_gz, &compressed)
            .context("Failed to write compressed layer")?;

        // Calculate digest
        let mut hasher = Sha256::new();
        hasher.update(&compressed);
        let digest = format!("sha256:{:x}", hasher.finalize());
        
        let size = compressed.len() as u64;

        let _ = std::fs::remove_file(&layer_tar);

        let layer_info = LayerInfo {
            digest,
            size,
            path: layer_tar_gz,
            media_type: "application/vnd.oci.image.layer.v1.tar+gzip".to_string(),
        };

        debug!("Created layer from files: {} (size: {})", layer_info.digest, size);
        Ok(layer_info)
    }

    /// Move layer to OCI layout blobs directory
    pub fn move_to_blobs(&self, layer: &LayerInfo, blobs_dir: &PathBuf) -> Result<()> {
        let dest = blobs_dir.join(&layer.digest[7..]); // Remove "sha256:" prefix
        std::fs::create_dir_all(blobs_dir)
            .context("Failed to create blobs directory")?;
        
        std::fs::rename(&layer.path, &dest)
            .context("Failed to move layer to blobs")?;

        debug!("Moved layer to blobs: {:?}", dest);
        Ok(())
    }
}

/// Layer information
#[derive(Debug, Clone)]
pub struct LayerInfo {
    pub digest: String,
    pub size: u64,
    pub path: PathBuf,
    pub media_type: String,
}

impl LayerInfo {
    pub fn digest_short(&self) -> &str {
        &self.digest[7..] // Remove "sha256:" prefix
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_create_layer() {
        let temp_dir = TempDir::new().unwrap();
        let work_dir = temp_dir.path().join("work");
        let rootfs = temp_dir.path().join("rootfs");
        
        std::fs::create_dir_all(&rootfs).unwrap();
        std::fs::write(rootfs.join("test.txt"), "hello").unwrap();

        let manager = LayerManager::new(work_dir, 3).unwrap();
        let layer = manager.create_layer(&rootfs, "test-layer").unwrap();

        assert!(layer.digest.starts_with("sha256:"));
        assert!(layer.size > 0);
    }
}