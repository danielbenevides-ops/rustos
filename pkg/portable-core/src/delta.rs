//! Delta updates using bsdiff and courgette.

use std::path::PathBuf;
use serde::{Deserialize, Serialize};
use crate::{Error, Result, Hash, HashAlgorithm, CompressionAlgorithm};

/// Delta algorithm
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeltaAlgorithm {
    /// bsdiff (general binary diff)
    Bsdiff,
    /// courgette (Chrome-specific, better for executables)
    Courgette,
    /// xdelta3 (compatible with xdelta)
    Xdelta3,
    /// zstd delta (zstd --patch-from)
    Zstd,
}

impl DeltaAlgorithm {
    pub fn name(&self) -> &'static str {
        match self {
            DeltaAlgorithm::Bsdiff => "bsdiff",
            DeltaAlgorithm::Courgette => "courgette",
            DeltaAlgorithm::Xdelta3 => "xdelta3",
            DeltaAlgorithm::Zstd => "zstd",
        }
    }

    pub fn extension(&self) -> &'static str {
        match self {
            DeltaAlgorithm::Bsdiff => "bspatch",
            DeltaAlgorithm::Courgette => "courgette",
            DeltaAlgorithm::Xdelta3 => "xdelta",
            DeltaAlgorithm::Zstd => "zstd",
        }
    }

    pub fn is_available(&self) -> bool {
        match self {
            DeltaAlgorithm::Bsdiff => true,
            DeltaAlgorithm::Courgette => true,
            DeltaAlgorithm::Xdelta3 => cfg!(feature = "xdelta3"),
            DeltaAlgorithm::Zstd => true,
        }
    }
}

impl Default for DeltaAlgorithm {
    fn default() -> Self {
        DeltaAlgorithm::Bsdiff
    }
}

/// Delta metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeltaMetadata {
    /// Delta algorithm
    pub algorithm: DeltaAlgorithm,
    /// Source file hash
    pub source_hash: Hash,
    /// Target file hash
    pub target_hash: Hash,
    /// Source file size
    pub source_size: u64,
    /// Target file size
    pub target_size: u64,
    /// Delta size
    pub delta_size: u64,
    /// Compression algorithm for delta
    pub compression: CompressionAlgorithm,
    /// Compression level
    pub compression_level: u32,
    /// Creation timestamp
    pub created: chrono::DateTime<chrono::Utc>,
    /// Custom metadata
    #[serde(default)]
    pub custom: std::collections::HashMap<String, serde_json::Value>,
}

impl DeltaMetadata {
    pub fn new(algorithm: DeltaAlgorithm, source_hash: Hash, target_hash: Hash, source_size: u64, target_size: u64, delta_size: u64) -> Self {
        Self {
            algorithm,
            source_hash,
            target_hash,
            source_size,
            target_size,
            delta_size,
            compression: CompressionAlgorithm::Zstd,
            compression_level: 3,
            created: chrono::Utc::now(),
            custom: std::collections::HashMap::new(),
        }
    }

    /// Compression ratio
    pub fn compression_ratio(&self) -> f64 {
        if self.target_size == 0 { return 0.0; }
        self.delta_size as f64 / self.target_size as f64
    }

    /// Space savings percentage
    pub fn savings_percent(&self) -> f64 {
        (1.0 - self.compression_ratio()) * 100.0
    }
}

/// Delta patch
#[derive(Debug, Clone)]
pub struct Delta {
    /// Metadata
    pub metadata: DeltaMetadata,
    /// Patch data
    pub data: Vec<u8>,
}

impl Delta {
    /// Create a new delta
    pub fn new(metadata: DeltaMetadata, data: Vec<u8>) -> Self {
        Self { metadata, data }
    }

    /// Generate delta between two files
    pub fn generate(
        algorithm: DeltaAlgorithm,
        source: &[u8],
        target: &[u8],
        compression: CompressionAlgorithm,
        compression_level: u32,
    ) -> Result<Self> {
        let source_hash = Hash::compute(source, HashAlgorithm::Blake3);
        let target_hash = Hash::compute(target, HashAlgorithm::Blake3);

        let patch_data = match algorithm {
            DeltaAlgorithm::Bsdiff => Self::generate_bsdiff(source, target)?,
            DeltaAlgorithm::Courgette => Self::generate_courgette(source, target)?,
            DeltaAlgorithm::Xdelta3 => Self::generate_xdelta3(source, target)?,
            DeltaAlgorithm::Zstd => Self::generate_zstd_delta(source, target)?,
        };

        // Compress patch
        let compressed = crate::Compression::new(compression, compression_level).compress(&patch_data)?;

        let metadata = DeltaMetadata::new(
            algorithm,
            source_hash,
            target_hash,
            source.len() as u64,
            target.len() as u64,
            compressed.len() as u64,
        );

        Ok(Self::new(metadata, compressed))
    }

    /// Generate bsdiff patch
    fn generate_bsdiff(source: &[u8], target: &[u8]) -> Result<Vec<u8>> {
        // Use bsdiff crate
        let mut patch = Vec::new();
        bsdiff::diff(source, target, &mut patch)
            .map_err(|e| Error::Delta(format!("bsdiff failed: {}", e)))?;
        Ok(patch)
    }

    /// Generate courgette patch
    fn generate_courgette(source: &[u8], target: &[u8]) -> Result<Vec<u8>> {
        // Use courgette crate
        let mut patch = Vec::new();
        courgette::generate(source, target, &mut patch)
            .map_err(|e| Error::Delta(format!("courgette failed: {}", e)))?;
        Ok(patch)
    }

    /// Generate xdelta3 patch
    fn generate_xdelta3(source: &[u8], target: &[u8]) -> Result<Vec<u8>> {
        Err(Error::Unsupported("xdelta3 not implemented".into()))
    }

    /// Generate zstd delta
    fn generate_zstd_delta(source: &[u8], target: &[u8]) -> Result<Vec<u8>> {
        // zstd --patch-from=source target -o patch
        // This requires zstd with dictionary support
        Err(Error::Unsupported("zstd delta not implemented".into()))
    }

    /// Apply delta to source to produce target
    pub fn apply(&self, source: &[u8]) -> Result<Vec<u8>> {
        // Decompress patch
        let patch_data = crate::Compression::new(self.metadata.compression, self.metadata.compression_level)
            .decompress(&self.data)?;

        let target = match self.metadata.algorithm {
            DeltaAlgorithm::Bsdiff => Self::apply_bsdiff(source, &patch_data)?,
            DeltaAlgorithm::Courgette => Self::apply_courgette(source, &patch_data)?,
            DeltaAlgorithm::Xdelta3 => Self::apply_xdelta3(source, &patch_data)?,
            DeltaAlgorithm::Zstd => Self::apply_zstd_delta(source, &patch_data)?,
        };

        // Verify target hash
        let target_hash = Hash::compute(&target, HashAlgorithm::Blake3);
        if target_hash != self.metadata.target_hash {
            return Err(Error::checksum_mismatch(
                self.metadata.target_hash.to_hex(),
                target_hash.to_hex(),
            ));
        }

        Ok(target)
    }

    /// Apply bsdiff patch
    fn apply_bsdiff(source: &[u8], patch: &[u8]) -> Result<Vec<u8>> {
        let mut target = Vec::new();
        bsdiff::patch(source, patch, &mut target)
            .map_err(|e| Error::PatchFailed(format!("bsdiff patch failed: {}", e)))?;
        Ok(target)
    }

    /// Apply courgette patch
    fn apply_courgette(source: &[u8], patch: &[u8]) -> Result<Vec<u8>> {
        let mut target = Vec::new();
        courgette::apply(source, patch, &mut target)
            .map_err(|e| Error::PatchFailed(format!("courgette patch failed: {}", e)))?;
        Ok(target)
    }

    /// Apply xdelta3 patch
    fn apply_xdelta3(_source: &[u8], _patch: &[u8]) -> Result<Vec<u8>> {
        Err(Error::Unsupported("xdelta3 not implemented".into()))
    }

    /// Apply zstd delta
    fn apply_zstd_delta(_source: &[u8], _patch: &[u8]) -> Result<Vec<u8>> {
        Err(Error::Unsupported("zstd delta not implemented".into()))
    }

    /// Save delta to file
    pub fn save(&self, path: &PathBuf) -> Result<()> {
        let data = bincode::serialize(self)
            .map_err(|e| Error::Serialization(e.into()))?;
        std::fs::write(path, data)?;
        Ok(())
    }

    /// Load delta from file
    pub fn load(path: &PathBuf) -> Result<Self> {
        let data = std::fs::read(path)?;
        bincode::deserialize(&data)
            .map_err(|e| Error::Serialization(e.into()))
    }

    /// Verify delta can be applied to source
    pub fn verify(&self, source: &[u8]) -> Result<bool> {
        let source_hash = Hash::compute(source, HashAlgorithm::Blake3);
        if source_hash != self.metadata.source_hash {
            return Ok(false);
        }

        // Try applying
        match self.apply(source) {
            Ok(target) => {
                let target_hash = Hash::compute(&target, HashAlgorithm::Blake3);
                Ok(target_hash == self.metadata.target_hash)
            }
            Err(_) => Ok(false),
        }
    }
}

/// Patch format for distributing deltas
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
    /// Deltas (file path -> delta)
    pub deltas: std::collections::HashMap<String, DeltaMetadata>,
    /// Patch data (concatenated compressed deltas)
    pub data: Vec<u8>,
    /// Overall hash
    pub hash: Hash,
    /// Signatures
    pub signatures: Vec<crate::Signature>,
}

impl Patch {
    pub fn new(package: String, from_version: String, to_version: String, architecture: String) -> Self {
        Self {
            version: 1,
            package,
            from_version,
            to_version,
            architecture,
            deltas: std::collections::HashMap::new(),
            data: Vec::new(),
            hash: Hash::empty(),
            signatures: Vec::new(),
        }
    }

    pub fn add_delta(&mut self, file_path: String, delta: Delta) {
        self.deltas.insert(file_path, delta.metadata);
        // In real implementation, would concatenate delta data with offsets
    }

    pub fn finalize(&mut self) -> Result<()> {
        self.hash = Hash::compute(&self.data, HashAlgorithm::Blake3);
        Ok(())
    }

    pub fn verify(&self) -> Result<()> {
        let computed = Hash::compute(&self.data, HashAlgorithm::Blake3);
        if computed != self.hash {
            return Err(Error::checksum_mismatch(self.hash.to_hex(), computed.to_hex()));
        }
        Ok(())
    }

    pub fn sign(&mut self, private_key: &crate::PrivateKey) -> Result<()> {
        self.finalize()?;
        let data = serde_json::to_vec(self)?;
        self.signatures.push(private_key.sign(&data)?);
        Ok(())
    }
}

/// Delta manager for handling package updates
pub struct DeltaManager {
    cache_dir: PathBuf,
}

impl DeltaManager {
    pub fn new(cache_dir: PathBuf) -> Self {
        Self { cache_dir }
    }

    pub fn generate_delta(
        &self,
        algorithm: DeltaAlgorithm,
        old_package_path: &PathBuf,
        new_package_path: &PathBuf,
        output_path: &PathBuf,
    ) -> Result<Delta> {
        // Read package files
        let old_data = std::fs::read(old_package_path)?;
        let new_data = std::fs::read(new_package_path)?;

        // Generate delta
        let delta = Delta::generate(
            algorithm,
            &old_data,
            &new_data,
            CompressionAlgorithm::Zstd,
            3,
        )?;

        // Save
        delta.save(output_path)?;

        Ok(delta)
    }

    pub fn apply_delta(
        &self,
        old_package_path: &PathBuf,
        delta_path: &PathBuf,
        new_package_path: &PathBuf,
    ) -> Result<()> {
        let old_data = std::fs::read(old_package_path)?;
        let delta = Delta::load(delta_path)?;
        
        let new_data = delta.apply(&old_data)?;
        
        // Verify
        delta.verify(&old_data)?;

        std::fs::write(new_package_path, new_data)?;
        Ok(())
    }

    pub fn create_patch(
        &self,
        package: String,
        from_version: String,
        to_version: String,
        architecture: String,
        file_deltas: Vec<(String, Delta)>,
    ) -> Result<Patch> {
        let mut patch = Patch::new(package, from_version, to_version, architecture);
        
        for (file_path, delta) in file_deltas {
            patch.add_delta(file_path, delta);
        }
        
        patch.finalize()?;
        Ok(patch)
    }

    pub fn apply_patch(
        &self,
        old_package_dir: &PathBuf,
        patch: &Patch,
        new_package_dir: &PathBuf,
    ) -> Result<()> {
        patch.verify()?;
        
        std::fs::create_dir_all(new_package_dir)?;
        
        // For each delta, apply to corresponding file
        for (file_path, delta_meta) in &patch.deltas {
            let old_file = old_package_dir.join(file_path);
            let new_file = new_package_dir.join(file_path);
            
            if old_file.exists() {
                let old_data = std::fs::read(&old_file)?;
                // Would extract specific delta from patch.data and apply
                // This is simplified - real implementation would handle multiple deltas in one file
            }
        }
        
        Ok(())
    }
}