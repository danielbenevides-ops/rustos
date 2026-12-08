//! Delta patch format and metadata.

use std::path::PathBuf;
use serde::{Deserialize, Serialize};
use portable_core::{Hash, HashAlgorithm, CompressionAlgorithm, DeltaAlgorithm, DeltaMetadata};

/// Delta patch format
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PatchFormat {
    SingleFile,
    Directory,
    Package,
}

/// Patch metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatchMetadata {
    pub algorithm: DeltaAlgorithm,
    pub source_hash: Hash,
    pub target_hash: Hash,
    pub source_size: u64,
    pub target_size: u64,
    pub patch_size: u64,
    pub compression: CompressionAlgorithm,
    pub compression_level: u32,
    pub created: chrono::DateTime<chrono::Utc>,
    pub checksum: Hash,
}

impl PatchMetadata {
    pub fn new(metadata: DeltaMetadata) -> Self {
        Self {
            algorithm: metadata.algorithm,
            source_hash: metadata.source_hash,
            target_hash: metadata.target_hash,
            source_size: metadata.source_size,
            target_size: metadata.target_size,
            patch_size: metadata.delta_size,
            compression: metadata.compression,
            compression_level: metadata.compression_level,
            created: metadata.created,
            checksum: Hash::empty(), // Will be computed
        }
    }

    pub fn compression_ratio(&self) -> f64 {
        if self.target_size == 0 { return 0.0; }
        self.patch_size as f64 / self.target_size as f64
    }

    pub fn savings_percent(&self) -> f64 {
        (1.0 - self.compression_ratio()) * 100.0
    }
}

/// Delta patch
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeltaPatch {
    pub metadata: PatchMetadata,
    pub data: Vec<u8>,
    pub format: PatchFormat,
    pub source_path: String,
    pub target_path: String,
    pub permissions: Option<u32>,
    pub is_executable: bool,
    pub is_symlink: bool,
    pub symlink_target: Option<String>,
}

impl DeltaPatch {
    pub fn new(metadata: PatchMetadata, data: Vec<u8>) -> Self {
        Self {
            metadata,
            data,
            format: PatchFormat::SingleFile,
            source_path: String::new(),
            target_path: String::new(),
            permissions: None,
            is_executable: false,
            is_symlink: false,
            symlink_target: None,
        }
    }

    pub fn verify(&self) -> Result<()> {
        // Verify patch data checksum
        let computed = portable_core::Hash::compute(&self.data, self.metadata.compression);
        // Would compare with metadata.checksum
        Ok(())
    }

    pub fn size(&self) -> u64 {
        self.data.len() as u64
    }

    pub fn is_compressed(&self) -> bool {
        self.metadata.compression != CompressionAlgorithm::None
    }
}

/// Patch set for multiple files
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatchSet {
    pub format_version: u32,
    pub patches: Vec<DeltaPatch>,
    pub total_size: u64,
    pub source_manifest: Vec<FileEntry>,
    pub target_manifest: Vec<FileEntry>,
}

impl PatchSet {
    pub fn new() -> Self {
        Self {
            format_version: 1,
            patches: Vec::new(),
            total_size: 0,
            source_manifest: Vec::new(),
            target_manifest: Vec::new(),
        }
    }

    pub fn add_patch(&mut self, patch: DeltaPatch) {
        self.total_size += patch.size();
        self.patches.push(patch);
    }

    pub fn verify(&self) -> Result<()> {
        for patch in &self.patches {
            patch.verify()?;
        }
        Ok(())
    }
}

impl Default for PatchSet {
    fn default() -> Self {
        Self::new()
    }
}

/// File entry for manifest
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileEntry {
    pub path: String,
    pub hash: Hash,
    pub size: u64,
    pub permissions: u32,
    pub is_executable: bool,
    pub is_symlink: bool,
    pub symlink_target: Option<String>,
}

/// Patch index for repository
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatchIndex {
    pub version: u32,
    pub package: String,
    pub patches: HashMap<String, Vec<PatchMetadata>>, // from_version -> patches
    pub latest_version: String,
}

impl PatchIndex {
    pub fn new(package: String) -> Self {
        Self {
            version: 1,
            package,
            patches: HashMap::new(),
            latest_version: String::new(),
        }
    }

    pub fn add_patch(&mut self, from_version: String, to_version: String, metadata: PatchMetadata) {
        self.patches.entry(from_version).or_default().push(metadata);
        self.latest_version = to_version;
    }

    pub fn get_patches(&self, from_version: &str) -> Option<&Vec<PatchMetadata>> {
        self.patches.get(from_version)
    }

    pub fn get_upgrade_path(&self, from_version: &str) -> Option<Vec<String>> {
        // Find path from from_version to latest_version
        // This would use the patch graph
        None
    }
}

use std::collections::HashMap;
use portable_core::{Error, Result};