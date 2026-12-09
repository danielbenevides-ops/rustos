//! Delta updates using bsdiff and courgette.

pub mod generator;
pub mod applier;
pub mod manager;
pub mod patch;

pub use generator::DeltaGenerator;
pub use applier::DeltaApplier;
pub use manager::DeltaManager;
pub use patch::{Patch, PatchFormat, PatchMetadata};

use portable_core::{Error, Result, Package, Delta, DeltaAlgorithm, DeltaMetadata, Hash, HashAlgorithm, CompressionAlgorithm};
use std::path::PathBuf;

/// Delta format handler
pub struct DeltaFormat;

impl DeltaFormat {
    /// Generate delta between two packages
    pub async fn generate(
        old_package: &Package,
        new_package: &Package,
        algorithm: DeltaAlgorithm,
    ) -> Result<Delta> {
        let generator = DeltaGenerator::new(algorithm);
        generator.generate(old_package, new_package).await
    }

    /// Apply delta to package
    pub async fn apply(
        old_package: &Package,
        delta: &Delta,
    ) -> Result<Package> {
        let applier = DeltaApplier::new();
        applier.apply(old_package, delta).await
    }

    /// Create patch from multiple deltas
    pub fn create_patch(
        package_name: String,
        from_version: String,
        to_version: String,
        architecture: String,
        deltas: Vec<(String, Delta)>,
    ) -> Result<Patch> {
        let mut patch = Patch::new(package_name, from_version, to_version, architecture);
        for (file_path, delta) in deltas {
            patch.add_delta(file_path, delta);
        }
        patch.finalize()?;
        Ok(patch)
    }

    /// Verify delta can be applied
    pub fn verify_delta(delta: &Delta, source_data: &[u8]) -> Result<bool> {
        delta.verify(source_data)
    }
}

/// Generate delta between two byte arrays
pub async fn generate_delta(
    algorithm: DeltaAlgorithm,
    source: &[u8],
    target: &[u8],
    compression: CompressionAlgorithm,
    compression_level: u32,
) -> Result<Delta> {
    Delta::generate(algorithm, source, target, compression, compression_level)
}

/// Apply delta to source data
pub fn apply_delta(delta: &Delta, source: &[u8]) -> Result<Vec<u8>> {
    delta.apply(source)
}

/// Delta file format
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DeltaFile {
    pub metadata: DeltaMetadata,
    pub data: Vec<u8>,
}

impl DeltaFile {
    pub fn new(metadata: DeltaMetadata, data: Vec<u8>) -> Self {
        Self { metadata, data }
    }

    pub fn save(&self, path: &PathBuf) -> Result<()> {
        let data = bincode::serialize(self)
            .map_err(|e| Error::Serialization(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())))?;
        std::fs::write(path, data)?;
        Ok(())
    }

    pub fn load(path: &PathBuf) -> Result<Self> {
        let data = std::fs::read(path)?;
        bincode::deserialize(&data)
            .map_err(|e| Error::Serialization(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())))
    }
}