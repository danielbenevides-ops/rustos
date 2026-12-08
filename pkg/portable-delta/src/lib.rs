//! Delta updates using bsdiff and courgette.

pub mod generator;
pub mod applier;
pub mod patch;
pub mod courgette_delta;

pub use generator::DeltaGenerator;
pub use applier::DeltaApplier;
pub use patch::{DeltaPatch, PatchFormat, PatchMetadata};
pub use courgette_delta::CourgetteDelta;

use portable_core::{Error, Result, Package, Hash, HashAlgorithm, CompressionAlgorithm};
use std::path::PathBuf;

/// Delta manager
pub struct DeltaManager {
    generator: DeltaGenerator,
    applier: DeltaApplier,
    cache_dir: PathBuf,
}

impl DeltaManager {
    pub fn new(cache_dir: PathBuf) -> Self {
        Self {
            generator: DeltaGenerator::new(),
            applier: DeltaApplier::new(),
            cache_dir,
        }
    }

    /// Generate delta between two package versions
    pub async fn generate_delta(
        &self,
        old_package: &Package,
        new_package: &Package,
        algorithm: portable_core::DeltaAlgorithm,
    ) -> Result<DeltaPatch> {
        self.generator.generate(old_package, new_package, algorithm).await
    }

    /// Apply delta to old package to get new package
    pub async fn apply_delta(
        &self,
        old_package: &Package,
        patch: &DeltaPatch,
    ) -> Result<Package> {
        self.applier.apply(old_package, patch).await
    }

    /// Generate delta for specific files
    pub async fn generate_file_delta(
        &self,
        old_file: &PathBuf,
        new_file: &PathBuf,
        algorithm: portable_core::DeltaAlgorithm,
    ) -> Result<DeltaPatch> {
        self.generator.generate_file_delta(old_file, new_file, algorithm).await
    }

    /// Apply file delta
    pub async fn apply_file_delta(
        &self,
        old_file: &PathBuf,
        patch: &DeltaPatch,
        output: &PathBuf,
    ) -> Result<()> {
        self.applier.apply_file_delta(old_file, patch, output).await
    }
}

/// Delta format for distribution
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DeltaPackage {
    pub format_version: u32,
    pub package_name: String,
    pub from_version: String,
    pub to_version: String,
    pub architecture: String,
    pub algorithm: portable_core::DeltaAlgorithm,
    pub patches: Vec<DeltaPatch>,
    pub metadata: PackageDeltaMetadata,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PackageDeltaMetadata {
    pub source_hash: Hash,
    pub target_hash: Hash,
    pub total_patch_size: u64,
    pub compression: CompressionAlgorithm,
    pub created: chrono::DateTime<chrono::Utc>,
    pub signatures: Vec<portable_core::Signature>,
}

impl DeltaPackage {
    pub fn new(package_name: String, from_version: String, to_version: String, architecture: String) -> Self {
        Self {
            format_version: 1,
            package_name,
            from_version,
            to_version,
            architecture,
            algorithm: portable_core::DeltaAlgorithm::Bsdiff,
            patches: Vec::new(),
            metadata: PackageDeltaMetadata {
                source_hash: Hash::empty(),
                target_hash: Hash::empty(),
                total_patch_size: 0,
                compression: CompressionAlgorithm::Zstd,
                created: chrono::Utc::now(),
                signatures: Vec::new(),
            },
        }
    }

    pub fn add_patch(&mut self, patch: DeltaPatch) {
        self.metadata.total_patch_size += patch.metadata.patch_size;
        self.patches.push(patch);
    }

    pub fn finalize(&mut self, source_hash: Hash, target_hash: Hash) -> Result<()> {
        self.metadata.source_hash = source_hash;
        self.metadata.target_hash = target_hash;
        Ok(())
    }

    pub fn sign(&mut self, private_key: &portable_core::PrivateKey) -> Result<()> {
        let data = serde_json::to_vec(self)?;
        self.metadata.signatures.push(private_key.sign(&data)?);
        Ok(())
    }

    pub fn verify(&self) -> Result<()> {
        // Verify all patches
        for patch in &self.patches {
            patch.verify()?;
        }
        Ok(())
    }
}