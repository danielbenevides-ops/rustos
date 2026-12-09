//! Patch format for distributing deltas.

use std::collections::HashMap;
use std::path::PathBuf;
use portable_core::{Error, Result, Delta, DeltaMetadata, DeltaAlgorithm, Hash, HashAlgorithm, Signature, PrivateKey, PublicKey};
use serde::{Deserialize, Serialize};
use bincode;

/// Patch format version
pub const PATCH_VERSION: u32 = 1;

/// Patch container for multiple deltas
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Patch {
    /// Patch format version
    pub version: u32,
    /// Package name
    pub package: String,
    /// From version
    pub from_version: String,
    /// To version
    pub to_version: String,
    /// Architecture
    pub architecture: String,
    /// Deltas (file path -> delta metadata)
    pub deltas: HashMap<String, DeltaMetadata>,
    /// Patch data (concatenated compressed deltas with offsets)
    pub data: Vec<u8>,
    /// Overall hash
    pub hash: Hash,
    /// Signatures
    pub signatures: Vec<Signature>,
    /// Creation timestamp
    pub created: chrono::DateTime<chrono::Utc>,
    /// Custom metadata
    #[serde(default)]
    pub custom: HashMap<String, serde_json::Value>,
}

impl Patch {
    pub fn new(package: String, from_version: String, to_version: String, architecture: String) -> Self {
        Self {
            version: PATCH_VERSION,
            package,
            from_version,
            to_version,
            architecture,
            deltas: HashMap::new(),
            data: Vec::new(),
            hash: Hash::empty(),
            signatures: Vec::new(),
            created: chrono::Utc::now(),
            custom: HashMap::new(),
        }
    }

    /// Add a delta to the patch
    pub fn add_delta(&mut self, file_path: String, delta: Delta) {
        self.deltas.insert(file_path, delta.metadata);
        // In real implementation, would append delta.data to self.data with offset tracking
        // For now, just store the first delta's data
        if self.data.is_empty() {
            self.data = delta.data;
        }
    }

    /// Finalize patch (compute hash)
    pub fn finalize(&mut self) -> Result<()> {
        self.hash = Hash::compute(&self.data, HashAlgorithm::Blake3);
        self.created = chrono::Utc::now();
        Ok(())
    }

    /// Verify patch integrity
    pub fn verify(&self) -> Result<()> {
        let computed = Hash::compute(&self.data, HashAlgorithm::Blake3);
        if computed != self.hash {
            return Err(Error::checksum_mismatch(self.hash.to_hex(), computed.to_hex()));
        }
        Ok(())
    }

    /// Sign patch
    pub fn sign(&mut self, private_key: &PrivateKey) -> Result<()> {
        self.finalize()?;
        let data = serde_json::to_vec(self)?;
        self.signatures.push(private_key.sign(&data)?);
        Ok(())
    }

    /// Verify patch signature
    pub fn verify_signature(&self, public_key: &PublicKey) -> Result<()> {
        if let Some(sig) = &self.signatures.first() {
            let mut patch = self.clone();
            patch.signatures.clear();
            let data = serde_json::to_vec(&patch)?;
            public_key.verify(&data, sig)
        } else {
            Err(Error::InvalidSignature("Patch not signed".into()))
        }
    }

    /// Save patch to file
    pub fn save(&self, path: &PathBuf) -> Result<()> {
        let data = bincode::serialize(self)
            .map_err(|e| Error::Serialization(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())))?;
        std::fs::write(path, data)?;
        Ok(())
    }

    /// Load patch from file
    pub fn load(path: &PathBuf) -> Result<Self> {
        let data = std::fs::read(path)?;
        bincode::deserialize(&data)
            .map_err(|e| Error::Serialization(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())))
    }

    /// Get total size of all deltas
    pub fn total_delta_size(&self) -> u64 {
        self.deltas.values().map(|d| d.delta_size).sum()
    }

    /// Get number of files in patch
    pub fn file_count(&self) -> usize {
        self.deltas.len()
    }

    /// Check if patch contains deletions
    pub fn has_deletions(&self) -> bool {
        self.deltas.keys().any(|k| k.starts_with("DELETE:"))
    }

    /// Get list of modified files
    pub fn modified_files(&self) -> Vec<String> {
        self.deltas.keys()
            .filter(|k| !k.starts_with("DELETE:"))
            .cloned()
            .collect()
    }

    /// Get list of deleted files
    pub fn deleted_files(&self) -> Vec<String> {
        self.deltas.keys()
            .filter(|k| k.starts_with("DELETE:"))
            .map(|k| k.strip_prefix("DELETE:").unwrap().to_string())
            .collect()
    }
}

/// Patch format for serialization
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PatchFormat {
    Binary,
    Json,
    MessagePack,
}

impl Default for PatchFormat {
    fn default() -> Self {
        PatchFormat::Binary
    }
}

/// Patch metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatchMetadata {
    pub package: String,
    pub from_version: String,
    pub to_version: String,
    pub architecture: String,
    pub algorithm: DeltaAlgorithm,
    pub total_size: u64,
    pub file_count: usize,
    pub has_deletions: bool,
    pub created: chrono::DateTime<chrono::Utc>,
    pub hash: Hash,
}

impl PatchMetadata {
    pub fn from_patch(patch: &Patch) -> Self {
        Self {
            package: patch.package.clone(),
            from_version: patch.from_version.clone(),
            to_version: patch.to_version.clone(),
            architecture: patch.architecture.clone(),
            algorithm: patch.deltas.values().next().map(|d| d.algorithm).unwrap_or(DeltaAlgorithm::Bsdiff),
            total_size: patch.total_delta_size(),
            file_count: patch.file_count(),
            has_deletions: patch.has_deletions(),
            created: patch.created,
            hash: patch.hash.clone(),
        }
    }
}

/// Patch builder
pub struct PatchBuilder {
    patch: Patch,
}

impl PatchBuilder {
    pub fn new(package: String, from_version: String, to_version: String, architecture: String) -> Self {
        Self {
            patch: Patch::new(package, from_version, to_version, architecture),
        }
    }

    pub fn add_delta(mut self, file_path: String, delta: Delta) -> Self {
        self.patch.add_delta(file_path, delta);
        self
    }

    pub fn add_deltas(mut self, deltas: Vec<(String, Delta)>) -> Self {
        for (file_path, delta) in deltas {
            self.patch.add_delta(file_path, delta);
        }
        self
    }

    pub fn set_custom(mut self, key: String, value: serde_json::Value) -> Self {
        self.patch.custom.insert(key, value);
        self
    }

    pub fn build(mut self) -> Result<Patch> {
        self.patch.finalize()?;
        Ok(self.patch)
    }

    pub fn build_and_sign(mut self, private_key: &PrivateKey) -> Result<Patch> {
        self.patch.finalize()?;
        self.patch.sign(private_key)?;
        Ok(self.patch)
    }
}

/// Incremental patch (chain of patches)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IncrementalPatch {
    pub base_version: String,
    pub patches: Vec<Patch>,
}

impl IncrementalPatch {
    pub fn new(base_version: String) -> Self {
        Self {
            base_version,
            patches: Vec::new(),
        }
    }

    pub fn add_patch(&mut self, patch: Patch) {
        self.patches.push(patch);
    }

    pub fn can_apply(&self, current_version: &str) -> bool {
        // Check if we have a chain from current_version to target
        if self.patches.is_empty() {
            return false;
        }
        
        // First patch should be from current_version
        self.patches[0].from_version == current_version
    }

    pub fn target_version(&self) -> Option<&str> {
        self.patches.last().map(|p| p.to_version.as_str())
    }

    pub fn total_size(&self) -> u64 {
        self.patches.iter().map(|p| p.total_delta_size()).sum()
    }

    pub fn verify_chain(&self) -> Result<()> {
        for i in 0..self.patches.len() {
            self.patches[i].verify()?;
            
            if i > 0 {
                // Check chain continuity
                if self.patches[i-1].to_version != self.patches[i].from_version {
                    return Err(Error::InvalidFormat(format!(
                        "Patch chain broken: {} -> {}",
                        self.patches[i-1].to_version,
                        self.patches[i].from_version
                    )));
                }
            }
        }
        Ok(())
    }
}

/// Patch set for a package (all available patches)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatchSet {
    pub package: String,
    pub architecture: String,
    pub patches: Vec<Patch>,
}

impl PatchSet {
    pub fn new(package: String, architecture: String) -> Self {
        Self {
            package,
            architecture,
            patches: Vec::new(),
        }
    }

    pub fn add_patch(&mut self, patch: Patch) {
        self.patches.push(patch);
    }

    pub fn find_patch(&self, from_version: &str, to_version: &str) -> Option<&Patch> {
        self.patches.iter().find(|p| 
            p.from_version == from_version && p.to_version == to_version
        )
    }

    pub fn find_update_path(&self, current_version: &str) -> Option<Vec<&Patch>> {
        // Find best path from current_version to latest
        let mut candidates: Vec<&Patch> = self.patches.iter()
            .filter(|p| p.from_version == current_version)
            .collect();

        if candidates.is_empty() {
            return None;
        }

        // Sort by target version (newest first)
        candidates.sort_by(|a, b| b.to_version.cmp(&a.to_version));
        
        Some(vec![candidates[0]])
    }

    pub fn verify_all(&self) -> Result<()> {
        for patch in &self.patches {
            patch.verify()?;
        }
        Ok(())
    }
}