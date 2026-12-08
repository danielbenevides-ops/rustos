//! Delta generator using bsdiff and courgette.

use std::path::{Path, PathBuf};
use portable_core::{Error, Result, Package, Hash, HashAlgorithm, CompressionAlgorithm, DeltaAlgorithm, DeltaMetadata};
use tokio::fs;
use tokio::process::Command;
use tempfile::TempDir;
use crate::patch::{DeltaPatch, PatchFormat, PatchMetadata};

/// Delta generator
pub struct DeltaGenerator {
    compression: CompressionAlgorithm,
    compression_level: u32,
}

impl DeltaGenerator {
    pub fn new() -> Self {
        Self {
            compression: CompressionAlgorithm::Zstd,
            compression_level: 3,
        }
    }

    pub fn with_compression(mut self, compression: CompressionAlgorithm, level: u32) -> Self {
        self.compression = compression;
        self.compression_level = level;
        self
    }

    /// Generate delta between two packages
    pub async fn generate(
        &self,
        old_package: &Package,
        new_package: &Package,
        algorithm: DeltaAlgorithm,
    ) -> Result<DeltaPatch> {
        // For package-level delta, we'd extract both and diff
        // This is simplified - would extract to temp dirs and diff
        
        let temp_dir = TempDir::new()?;
        let old_dir = temp_dir.path().join("old");
        let new_dir = temp_dir.path().join("new");
        
        fs::create_dir_all(&old_dir).await?;
        fs::create_dir_all(&new_dir).await?;
        
        // Extract packages (simplified)
        // self.extract_package(old_package, &old_dir).await?;
        // self.extract_package(new_package, &new_dir).await?;
        
        // Generate patch
        let patch = self.generate_directory_delta(&old_dir, &new_dir, algorithm).await?;
        
        Ok(patch)
    }

    /// Generate delta between two files
    pub async fn generate_file_delta(
        &self,
        old_file: &PathBuf,
        new_file: &PathBuf,
        algorithm: DeltaAlgorithm,
    ) -> Result<DeltaPatch> {
        let old_data = fs::read(old_file).await?;
        let new_data = fs::read(new_file).await?;
        
        let patch_data = match algorithm {
            DeltaAlgorithm::Bsdiff => self.generate_bsdiff(&old_data, &new_data)?,
            DeltaAlgorithm::Courgette => self.generate_courgette(&old_data, &new_data)?,
            DeltaAlgorithm::Xdelta3 => self.generate_xdelta3(&old_data, &new_data)?,
            DeltaAlgorithm::Zstd => self.generate_zstd_delta(&old_data, &new_data)?,
        };
        
        // Compress patch
        let compressed = portable_core::Compression::new(self.compression, self.compression_level)
            .compress(&patch_data)?;
        
        let source_hash = Hash::compute(&old_data, HashAlgorithm::Blake3);
        let target_hash = Hash::compute(&new_data, HashAlgorithm::Blake3);
        
        let metadata = DeltaMetadata::new(
            algorithm,
            source_hash,
            target_hash,
            old_data.len() as u64,
            new_data.len() as u64,
            compressed.len() as u64,
        );
        
        let mut patch = DeltaPatch::new(metadata, compressed);
        patch.format = PatchFormat::SingleFile;
        patch.source_path = old_file.to_string_lossy().to_string();
        patch.target_path = new_file.to_string_lossy().to_string();
        
        Ok(patch)
    }

    /// Generate directory delta
    async fn generate_directory_delta(
        &self,
        old_dir: &Path,
        new_dir: &Path,
        algorithm: DeltaAlgorithm,
    ) -> Result<DeltaPatch> {
        // This would walk both directories and generate patches for changed files
        // For now, return a placeholder
        Err(Error::Unsupported("Directory delta not implemented".into()))
    }

    fn generate_bsdiff(&self, old: &[u8], new: &[u8]) -> Result<Vec<u8>> {
        let mut patch = Vec::new();
        bsdiff::diff(old, new, &mut patch)
            .map_err(|e| Error::Delta(format!("bsdiff failed: {}", e)))?;
        Ok(patch)
    }

    fn generate_courgette(&self, old: &[u8], new: &[u8]) -> Result<Vec<u8>> {
        let mut patch = Vec::new();
        courgette::generate(old, new, &mut patch)
            .map_err(|e| Error::Delta(format!("courgette failed: {}", e)))?;
        Ok(patch)
    }

    fn generate_xdelta3(&self, old: &[u8], new: &[u8]) -> Result<Vec<u8>> {
        // Use xdelta3 command line tool
        let temp_dir = TempDir::new()?;
        let old_file = temp_dir.path().join("old");
        let new_file = temp_dir.path().join("new");
        let patch_file = temp_dir.path().join("patch");
        
        tokio::fs::write(&old_file, old).await?;
        tokio::fs::write(&new_file, new).await?;
        
        let output = Command::new("xdelta3")
            .args(["-e", "-s", old_file.to_str().unwrap(), new_file.to_str().unwrap(), patch_file.to_str().unwrap()])
            .output()
            .await
            .map_err(|e| Error::Delta(format!("xdelta3 failed: {}", e)))?;
        
        if !output.status.success() {
            return Err(Error::Delta(format!("xdelta3 failed: {}", String::from_utf8_lossy(&output.stderr))));
        }
        
        let patch = tokio::fs::read(&patch_file).await?;
        Ok(patch)
    }

    fn generate_zstd_delta(&self, old: &[u8], new: &[u8]) -> Result<Vec<u8>> {
        // zstd --patch-from=old new -o patch
        let temp_dir = TempDir::new()?;
        let old_file = temp_dir.path().join("old");
        let new_file = temp_dir.path().join("new");
        let patch_file = temp_dir.path().join("patch");
        
        tokio::fs::write(&old_file, old).await?;
        tokio::fs::write(&new_file, new).await?;
        
        let output = Command::new("zstd")
            .args(["--patch-from", old_file.to_str().unwrap(), new_file.to_str().unwrap(), "-o", patch_file.to_str().unwrap()])
            .output()
            .await
            .map_err(|e| Error::Delta(format!("zstd delta failed: {}", e)))?;
        
        if !output.status.success() {
            return Err(Error::Delta(format!("zstd delta failed: {}", String::from_utf8_lossy(&output.stderr))));
        }
        
        let patch = tokio::fs::read(&patch_file).await?;
        Ok(patch)
    }
}

impl Default for DeltaGenerator {
    fn default() -> Self {
        Self::new()
    }
}