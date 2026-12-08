//! Delta applier for applying patches.

use std::path::{Path, PathBuf};
use portable_core::{Error, Result, Hash, HashAlgorithm, CompressionAlgorithm, DeltaAlgorithm};
use tokio::fs;
use tokio::process::Command;
use tempfile::TempDir;
use crate::patch::{DeltaPatch, PatchFormat};

/// Delta applier
pub struct DeltaApplier {
    verify_after_apply: bool,
}

impl DeltaApplier {
    pub fn new() -> Self {
        Self {
            verify_after_apply: true,
        }
    }

    pub fn with_verification(mut self, verify: bool) -> Self {
        self.verify_after_apply = verify;
        self
    }

    /// Apply delta to package
    pub async fn apply(
        &self,
        old_package: &crate::Package,
        patch: &DeltaPatch,
    ) -> Result<crate::Package> {
        // This would extract old package, apply patches, and create new package
        Err(Error::Unsupported("Package delta apply not implemented".into()))
    }

    /// Apply file delta
    pub async fn apply_file_delta(
        &self,
        old_file: &PathBuf,
        patch: &DeltaPatch,
        output: &PathBuf,
    ) -> Result<()> {
        let old_data = fs::read(old_file).await?;
        
        // Decompress patch
        let patch_data = portable_core::Compression::new(patch.metadata.compression, patch.metadata.compression_level)
            .decompress(&patch.data)?;
        
        // Apply patch
        let new_data = match patch.metadata.algorithm {
            DeltaAlgorithm::Bsdiff => self.apply_bsdiff(&old_data, &patch_data)?,
            DeltaAlgorithm::Courgette => self.apply_courgette(&old_data, &patch_data)?,
            DeltaAlgorithm::Xdelta3 => self.apply_xdelta3(&old_data, &patch_data)?,
            DeltaAlgorithm::Zstd => self.apply_zstd_delta(&old_data, &patch_data)?,
        };
        
        // Verify target hash
        if self.verify_after_apply {
            let target_hash = Hash::compute(&new_data, HashAlgorithm::Blake3);
            if target_hash != patch.metadata.target_hash {
                return Err(Error::checksum_mismatch(
                    patch.metadata.target_hash.to_hex(),
                    target_hash.to_hex(),
                ));
            }
        }
        
        // Write output
        fs::write(output, new_data).await?;
        Ok(())
    }

    /// Apply patch set (multiple file patches)
    pub async fn apply_patch_set(
        &self,
        old_dir: &Path,
        patches: &[DeltaPatch],
        new_dir: &Path,
    ) -> Result<()> {
        fs::create_dir_all(new_dir).await?;
        
        // Copy unchanged files
        // Apply patches to changed files
        // Remove deleted files
        
        for patch in patches {
            let old_file = old_dir.join(&patch.source_path);
            let new_file = new_dir.join(&patch.target_path);
            
            if patch.format == PatchFormat::SingleFile {
                self.apply_file_delta(&old_file, patch, &new_file).await?;
            }
        }
        
        Ok(())
    }

    fn apply_bsdiff(&self, old: &[u8], patch: &[u8]) -> Result<Vec<u8>> {
        let mut new = Vec::new();
        bsdiff::patch(old, patch, &mut new)
            .map_err(|e| Error::PatchFailed(format!("bsdiff patch failed: {}", e)))?;
        Ok(new)
    }

    fn apply_courgette(&self, old: &[u8], patch: &[u8]) -> Result<Vec<u8>> {
        let mut new = Vec::new();
        courgette::apply(old, patch, &mut new)
            .map_err(|e| Error::PatchFailed(format!("courgette patch failed: {}", e)))?;
        Ok(new)
    }

    fn apply_xdelta3(&self, old: &[u8], patch: &[u8]) -> Result<Vec<u8>> {
        let temp_dir = TempDir::new()?;
        let old_file = temp_dir.path().join("old");
        let patch_file = temp_dir.path().join("patch");
        let new_file = temp_dir.path().join("new");
        
        tokio::fs::write(&old_file, old).await?;
        tokio::fs::write(&patch_file, patch).await?;
        
        let output = Command::new("xdelta3")
            .args(["-d", "-s", old_file.to_str().unwrap(), patch_file.to_str().unwrap(), new_file.to_str().unwrap()])
            .output()
            .await
            .map_err(|e| Error::PatchFailed(format!("xdelta3 apply failed: {}", e)))?;
        
        if !output.status.success() {
            return Err(Error::PatchFailed(format!("xdelta3 apply failed: {}", String::from_utf8_lossy(&output.stderr))));
        }
        
        let new = tokio::fs::read(&new_file).await?;
        Ok(new)
    }

    fn apply_zstd_delta(&self, old: &[u8], patch: &[u8]) -> Result<Vec<u8>> {
        let temp_dir = TempDir::new()?;
        let old_file = temp_dir.path().join("old");
        let patch_file = temp_dir.path().join("patch");
        let new_file = temp_dir.path().join("new");
        
        tokio::fs::write(&old_file, old).await?;
        tokio::fs::write(&patch_file, patch).await?;
        
        let output = Command::new("zstd")
            .args(["-d", "--patch-from", old_file.to_str().unwrap(), patch_file.to_str().unwrap(), "-o", new_file.to_str().unwrap()])
            .output()
            .await
            .map_err(|e| Error::PatchFailed(format!("zstd apply failed: {}", e)))?;
        
        if !output.status.success() {
            return Err(Error::PatchFailed(format!("zstd apply failed: {}", String::from_utf8_lossy(&output.stderr))));
        }
        
        let new = tokio::fs::read(&new_file).await?;
        Ok(new)
    }
}

impl Default for DeltaApplier {
    fn default() -> Self {
        Self::new()
    }
}