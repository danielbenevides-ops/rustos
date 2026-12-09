//! Delta applier for applying binary patches.

use portable_core::{Error, Result, Package, Delta, Hash, HashAlgorithm};
use tokio::fs;
use std::path::Path;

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
    pub async fn apply(&self, old_package: &Package, delta: &Delta) -> Result<Package> {
        // Apply delta to package data
        let new_data = delta.apply(&old_package.data)?;

        // Create new package with updated data
        let mut new_package = old_package.clone();
        new_package.data = new_data;
        
        // Update metadata
        new_package.metadata.hash = Hash::compute(&new_package.data, HashAlgorithm::Blake3);
        new_package.metadata.download_size = new_package.data.len() as u64;

        // Verify if requested
        if self.verify_after_apply {
            new_package.verify()?;
        }

        Ok(new_package)
    }

    /// Apply delta to file
    pub async fn apply_to_file(
        &self,
        old_path: &Path,
        delta: &Delta,
        new_path: &Path,
    ) -> Result<()> {
        let old_data = fs::read(old_path).await?;
        let new_data = delta.apply(&old_data)?;
        
        // Verify
        if self.verify_after_apply {
            let hash = Hash::compute(&new_data, HashAlgorithm::Blake3);
            if hash != delta.metadata.target_hash {
                return Err(Error::checksum_mismatch(
                    delta.metadata.target_hash.to_hex(),
                    hash.to_hex(),
                ));
            }
        }

        // Write new file
        if let Some(parent) = new_path.parent() {
            fs::create_dir_all(parent).await?;
        }
        fs::write(new_path, new_data).await?;

        Ok(())
    }

    /// Apply patch (multiple deltas) to directory
    pub async fn apply_patch(
        &self,
        old_dir: &Path,
        patch: &crate::Patch,
        new_dir: &Path,
    ) -> Result<()> {
        patch.verify()?;

        fs::create_dir_all(new_dir).await?;

        // Copy old directory to new directory first
        portable_core::util::copy_dir_all(old_dir, new_dir)?;

        // Apply each delta
        for (file_path, delta_meta) in &patch.deltas {
            if file_path.starts_with("DELETE:") {
                // Delete file
                let del_path = file_path.strip_prefix("DELETE:").unwrap();
                let target = new_dir.join(del_path);
                if target.exists() {
                    fs::remove_file(target).await?;
                }
                continue;
            }

            let old_file = old_dir.join(file_path);
            let new_file = new_dir.join(file_path);

            if old_file.exists() {
                // Apply delta
                let delta_data = self.extract_delta_data(patch, delta_meta)?;
                let delta = Delta::new(delta_meta.clone(), delta_data);
                self.apply_to_file(&old_file, &delta, &new_file).await?;
            } else {
                // New file - delta is from empty
                let delta_data = self.extract_delta_data(patch, delta_meta)?;
                let delta = Delta::new(delta_meta.clone(), delta_data);
                self.apply_to_file(&Path::new(""), &delta, &new_file).await?;
            }
        }

        Ok(())
    }

    /// Extract delta data from patch
    fn extract_delta_data(&self, patch: &crate::Patch, meta: &DeltaMetadata) -> Result<Vec<u8>> {
        // In real implementation, would extract from patch.data using offsets
        // For now, return empty - would need proper patch format implementation
        Ok(Vec::new())
    }

    /// Apply delta in-place (modify file)
    pub async fn apply_in_place(&self, file_path: &Path, delta: &Delta) -> Result<()> {
        let old_data = fs::read(file_path).await?;
        let new_data = delta.apply(&old_data)?;
        
        if self.verify_after_apply {
            let hash = Hash::compute(&new_data, HashAlgorithm::Blake3);
            if hash != delta.metadata.target_hash {
                return Err(Error::checksum_mismatch(
                    delta.metadata.target_hash.to_hex(),
                    hash.to_hex(),
                ));
            }
        }

        // Atomic write: write to temp file then rename
        let temp_path = file_path.with_extension("tmp.delta");
        fs::write(&temp_path, new_data).await?;
        fs::rename(&temp_path, file_path).await?;

        Ok(())
    }
}

impl Default for DeltaApplier {
    fn default() -> Self {
        Self::new()
    }
}