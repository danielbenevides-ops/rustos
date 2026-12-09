//! Delta generator for creating binary patches.

use portable_core::{Error, Result, Package, Delta, DeltaAlgorithm, DeltaMetadata, Hash, HashAlgorithm, CompressionAlgorithm, Compression};
use tokio::fs;

/// Delta generator
pub struct DeltaGenerator {
    algorithm: DeltaAlgorithm,
    compression: CompressionAlgorithm,
    compression_level: u32,
}

impl DeltaGenerator {
    pub fn new(algorithm: DeltaAlgorithm) -> Self {
        Self {
            algorithm,
            compression: CompressionAlgorithm::Zstd,
            compression_level: 3,
        }
    }

    pub fn with_compression(mut self, algorithm: CompressionAlgorithm, level: u32) -> Self {
        self.compression = algorithm;
        self.compression_level = level;
        self
    }

    /// Generate delta between two packages
    pub async fn generate(&self, old_package: &Package, new_package: &Package) -> Result<Delta> {
        // For package-level delta, compare the compressed data
        let old_data = &old_package.data;
        let new_data = &new_package.data;

        Delta::generate(
            self.algorithm,
            old_data,
            new_data,
            self.compression,
            self.compression_level,
        )
    }

    /// Generate delta between two files
    pub async fn generate_from_files(
        &self,
        old_path: &std::path::Path,
        new_path: &std::path::Path,
    ) -> Result<Delta> {
        let old_data = fs::read(old_path).await?;
        let new_data = fs::read(new_path).await?;

        Delta::generate(
            self.algorithm,
            &old_data,
            &new_data,
            self.compression,
            self.compression_level,
        )
    }

    /// Generate delta between two directories (file-by-file)
    pub async fn generate_from_dirs(
        &self,
        old_dir: &std::path::Path,
        new_dir: &std::path::Path,
    ) -> Result<Vec<(String, Delta)>> {
        let mut deltas = Vec::new();

        // Walk new directory and find corresponding files in old directory
        for entry in walkdir::WalkDir::new(new_dir) {
            let entry = entry?;
            let path = entry.path();
            
            if !path.is_file() {
                continue;
            }

            let rel_path = path.strip_prefix(new_dir)
                .map_err(|e| Error::Path(e.to_string()))?;
            
            let old_file = old_dir.join(&rel_path);
            
            if old_file.exists() {
                // Generate delta for this file
                let delta = self.generate_from_files(&old_file, path).await?;
                deltas.push((rel_path.to_string_lossy().to_string(), delta));
            } else {
                // New file - create delta from empty
                let new_data = fs::read(path).await?;
                let delta = Delta::generate(
                    self.algorithm,
                    &[],
                    &new_data,
                    self.compression,
                    self.compression_level,
                )?;
                deltas.push((rel_path.to_string_lossy().to_string(), delta));
            }
        }

        // Check for deleted files
        for entry in walkdir::WalkDir::new(old_dir) {
            let entry = entry?;
            let path = entry.path();
            
            if !path.is_file() {
                continue;
            }

            let rel_path = path.strip_prefix(old_dir)
                .map_err(|e| Error::Path(e.to_string()))?;
            
            let new_file = new_dir.join(&rel_path);
            
            if !new_file.exists() {
                // Deleted file - create delta to empty
                let old_data = fs::read(path).await?;
                let delta = Delta::generate(
                    self.algorithm,
                    &old_data,
                    &[],
                    self.compression,
                    self.compression_level,
                )?;
                deltas.push((format!("DELETE:{}", rel_path.to_string_lossy()), delta));
            }
        }

        Ok(deltas)
    }

    /// Generate optimal delta by trying multiple algorithms
    pub async fn generate_optimal(
        &self,
        old_data: &[u8],
        new_data: &[u8],
    ) -> Result<(DeltaAlgorithm, Delta)> {
        let algorithms = [
            DeltaAlgorithm::Bsdiff,
            DeltaAlgorithm::Courgette,
            DeltaAlgorithm::Zstd,
        ];

        let mut best_delta = None;
        let mut best_algorithm = DeltaAlgorithm::Bsdiff;
        let mut best_size = usize::MAX;

        for algorithm in algorithms {
            if !algorithm.is_available() {
                continue;
            }

            match Delta::generate(
                algorithm,
                old_data,
                new_data,
                self.compression,
                self.compression_level,
            ) {
                Ok(delta) => {
                    if delta.data.len() < best_size {
                        best_size = delta.data.len();
                        best_delta = Some(delta);
                        best_algorithm = algorithm;
                    }
                }
                Err(_) => continue,
            }
        }

        best_delta.ok_or_else(|| Error::Delta("No algorithm succeeded".into()))
            .map(|d| (best_algorithm, d))
    }
}