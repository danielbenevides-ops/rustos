//! Delta manager for handling package updates.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use portable_core::{Error, Result, Package, Delta, DeltaAlgorithm, DeltaMetadata, Patch, Hash, HashAlgorithm, CompressionAlgorithm};
use tokio::fs;
use crate::{DeltaGenerator, DeltaApplier};

/// Delta manager
pub struct DeltaManager {
    cache_dir: PathBuf,
    generator: DeltaGenerator,
    applier: DeltaApplier,
}

impl DeltaManager {
    pub fn new(cache_dir: PathBuf) -> Self {
        Self {
            cache_dir,
            generator: DeltaGenerator::new(DeltaAlgorithm::Bsdiff),
            applier: DeltaApplier::new(),
        }
    }

    pub fn with_algorithm(mut self, algorithm: DeltaAlgorithm) -> Self {
        self.generator = DeltaGenerator::new(algorithm);
        self
    }

    pub fn with_compression(mut self, algorithm: CompressionAlgorithm, level: u32) -> Self {
        self.generator = self.generator.with_compression(algorithm, level);
        self
    }

    /// Generate delta between two package files
    pub async fn generate_delta(
        &self,
        old_package_path: &PathBuf,
        new_package_path: &PathBuf,
        output_path: &PathBuf,
    ) -> Result<Delta> {
        // Load packages
        let old_data = fs::read(old_package_path).await?;
        let new_data = fs::read(new_package_path).await?;

        // Generate delta
        let delta = Delta::generate(
            self.generator.algorithm,
            &old_data,
            &new_data,
            self.generator.compression,
            self.generator.compression_level,
        )?;

        // Save delta
        delta.save(output_path)?;

        Ok(delta)
    }

    /// Generate delta between two packages
    pub async fn generate_package_delta(
        &self,
        old_package: &Package,
        new_package: &Package,
        output_path: &PathBuf,
    ) -> Result<Delta> {
        let delta = self.generator.generate(old_package, new_package).await?;
        delta.save(output_path)?;
        Ok(delta)
    }

    /// Apply delta to package file
    pub async fn apply_delta(
        &self,
        old_package_path: &PathBuf,
        delta_path: &PathBuf,
        new_package_path: &PathBuf,
    ) -> Result<Package> {
        let old_data = fs::read(old_package_path).await?;
        let delta = Delta::load(delta_path)?;
        
        let new_data = delta.apply(&old_data)?;
        
        // Verify
        delta.verify(&old_data)?;

        // Save new package
        fs::write(new_package_path, &new_data).await?;

        // Load and return new package
        // This would need proper package deserialization
        // For now, return a basic package
        Ok(Package::new(
            old_package.metadata.clone(),
            old_package.manifest.clone(),
            new_data,
        ))
    }

    /// Create patch from multiple file deltas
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

    /// Apply patch to package directory
    pub async fn apply_patch(
        &self,
        old_package_dir: &PathBuf,
        patch: &Patch,
        new_package_dir: &PathBuf,
    ) -> Result<()> {
        patch.verify()?;
        
        fs::create_dir_all(new_package_dir).await?;
        
        // Copy old directory
        portable_core::util::copy_dir_all(old_package_dir, new_package_dir)?;
        
        // Apply each delta
        for (file_path, delta_meta) in &patch.deltas {
            let old_file = old_package_dir.join(file_path);
            let new_file = new_package_dir.join(file_path);
            
            if old_file.exists() {
                let old_data = fs::read(&old_file).await?;
                // Would extract specific delta from patch.data
                // This is simplified
            }
        }
        
        Ok(())
    }

    /// Generate delta for package update (from repository)
    pub async fn generate_update_delta(
        &self,
        old_version: &str,
        new_version: &str,
        package_name: &str,
        architecture: &str,
        repo_path: &PathBuf,
    ) -> Result<Patch> {
        let old_pkg_path = repo_path.join("packages").join(format!("{}-{}-{}.portable", package_name, old_version, architecture));
        let new_pkg_path = repo_path.join("packages").join(format!("{}-{}-{}.portable", package_name, new_version, architecture));

        if !old_pkg_path.exists() {
            return Err(Error::NotFound(format!("Old package not found: {}", old_pkg_path.display())));
        }
        if !new_pkg_path.exists() {
            return Err(Error::NotFound(format!("New package not found: {}", new_pkg_path.display())));
        }

        // Load packages
        let old_data = fs::read(&old_pkg_path).await?;
        let new_data = fs::read(&new_pkg_path).await?;

        // Generate delta
        let delta = Delta::generate(
            self.generator.algorithm,
            &old_data,
            &new_data,
            self.generator.compression,
            self.generator.compression_level,
        )?;

        // Create patch
        let mut patch = Patch::new(
            package_name.to_string(),
            old_version.to_string(),
            new_version.to_string(),
            architecture.to_string(),
        );
        
        patch.add_delta("package".to_string(), delta);
        patch.finalize()?;

        Ok(patch)
    }

    /// Check if delta update is available
    pub async fn check_delta_available(
        &self,
        package_name: &str,
        current_version: &str,
        target_version: &str,
        architecture: &str,
        repo_path: &PathBuf,
    ) -> Result<Option<Patch>> {
        let delta_path = repo_path.join("deltas")
            .join(format!("{}-{}-{}-{}.patch", package_name, current_version, target_version, architecture));

        if delta_path.exists() {
            let patch_data = fs::read(&delta_path).await?;
            let patch: Patch = bincode::deserialize(&patch_data)
                .map_err(|e| Error::Serialization(e.into()))?;
            Ok(Some(patch))
        } else {
            Ok(None)
        }
    }

    /// Download and apply delta update
    pub async fn download_and_apply_delta(
        &self,
        package_name: &str,
        current_version: &str,
        target_version: &str,
        architecture: &str,
        repo_url: &str,
        install_dir: &PathBuf,
    ) -> Result<()> {
        // Download patch
        let patch_url = format!(
            "{}/deltas/{}-{}-{}-{}.patch",
            repo_url.trim_end_matches('/'),
            package_name, current_version, target_version, architecture
        );

        let response = reqwest::get(&patch_url).await
            .map_err(|e| Error::Network(format!("Failed to download patch: {}", e)))?;

        if !response.status().is_success() {
            return Err(Error::Network(format!("Patch download failed: {}", response.status())));
        }

        let patch_data = response.bytes().await
            .map_err(|e| Error::Network(format!("Failed to read patch: {}", e)))?;

        let patch: Patch = bincode::deserialize(&patch_data)
            .map_err(|e| Error::Serialization(e.into()))?;

        // Verify patch
        patch.verify()?;

        // Apply to installed package
        let old_install_dir = install_dir.join(package_name);
        let new_install_dir = install_dir.join(format!("{}-new", package_name));

        self.apply_patch(&old_install_dir, &patch, &new_install_dir).await?;

        // Atomic swap
        let backup_dir = install_dir.join(format!("{}-backup", package_name));
        if old_install_dir.exists() {
            fs::rename(&old_install_dir, &backup_dir).await?;
        }
        fs::rename(&new_install_dir, &old_install_dir).await?;

        // Cleanup backup on success
        if backup_dir.exists() {
            fs::remove_dir_all(&backup_dir).await?;
        }

        Ok(())
    }

    /// List available deltas for a package
    pub async fn list_deltas(
        &self,
        package_name: &str,
        architecture: &str,
        repo_path: &PathBuf,
    ) -> Result<Vec<DeltaInfo>> {
        let deltas_dir = repo_path.join("deltas");
        if !deltas_dir.exists() {
            return Ok(Vec::new());
        }

        let mut deltas = Vec::new();
        let mut entries = fs::read_dir(&deltas_dir).await?;
        
        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("patch") {
                if let Some(filename) = path.file_name().and_then(|s| s.to_str()) {
                    if filename.starts_with(&format!("{}-", package_name)) && filename.contains(architecture) {
                        let patch_data = fs::read(&path).await?;
                        let patch: Patch = bincode::deserialize(&patch_data)
                            .map_err(|e| Error::Serialization(e.into()))?;
                        
                        deltas.push(DeltaInfo {
                            from_version: patch.from_version,
                            to_version: patch.to_version,
                            architecture: patch.architecture,
                            size: patch.data.len() as u64,
                            file_count: patch.deltas.len(),
                            path: path.to_path_buf(),
                        });
                    }
                }
            }
        }

        Ok(deltas)
    }

    /// Clean up old deltas
    pub async fn cleanup_old_deltas(
        &self,
        package_name: &str,
        architecture: &str,
        repo_path: &PathBuf,
        keep_versions: usize,
    ) -> Result<usize> {
        let mut deltas = self.list_deltas(package_name, architecture, repo_path).await?;
        
        // Sort by to_version (newest first)
        deltas.sort_by(|a, b| b.to_version.cmp(&a.to_version));
        
        let mut removed = 0;
        for delta in deltas.iter().skip(keep_versions) {
            fs::remove_file(&delta.path).await?;
            removed += 1;
        }

        Ok(removed)
    }
}

/// Delta information
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DeltaInfo {
    pub from_version: String,
    pub to_version: String,
    pub architecture: String,
    pub size: u64,
    pub file_count: usize,
    pub path: PathBuf,
}

/// Delta update checker
pub struct DeltaUpdateChecker {
    manager: DeltaManager,
}

impl DeltaUpdateChecker {
    pub fn new(manager: DeltaManager) -> Self {
        Self { manager }
    }

    /// Check for available delta updates
    pub async fn check_updates(
        &self,
        installed_packages: &[InstalledPackage],
        repo_url: &str,
    ) -> Result<Vec<DeltaUpdate>> {
        let mut updates = Vec::new();

        for pkg in installed_packages {
            // Fetch repository index
            let index_url = format!("{}/index.json", repo_url.trim_end_matches('/'));
            let response = reqwest::get(&index_url).await
                .map_err(|e| Error::Network(format!("Failed to fetch index: {}", e)))?;

            if !response.status().is_success() {
                continue;
            }

            let index_data = response.bytes().await
                .map_err(|e| Error::Network(format!("Failed to read index: {}", e)))?;

            let index: crate::RepositoryIndex = serde_json::from_slice(&index_data)
                .map_err(|e| Error::Serialization(e.into()))?;

            // Find newer version
            for entry in index.find_packages(&pkg.name) {
                if entry.version > pkg.version && entry.architecture == pkg.architecture {
                    // Check if delta is available
                    if let Some(patch) = self.manager.check_delta_available(
                        &pkg.name,
                        &pkg.version,
                        &entry.version,
                        &pkg.architecture,
                        &PathBuf::from("."), // Would use local cache
                    ).await? {
                        updates.push(DeltaUpdate {
                            package: pkg.name.clone(),
                            current_version: pkg.version.clone(),
                            target_version: entry.version.clone(),
                            architecture: pkg.architecture.clone(),
                            delta_size: patch.data.len() as u64,
                            full_size: entry.download_size,
                            savings_percent: (1.0 - patch.data.len() as f64 / entry.download_size as f64) * 100.0,
                        });
                    }
                }
            }
        }

        Ok(updates)
    }
}

/// Installed package info
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct InstalledPackage {
    pub name: String,
    pub version: String,
    pub architecture: String,
    pub install_path: PathBuf,
}

/// Delta update info
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DeltaUpdate {
    pub package: String,
    pub current_version: String,
    pub target_version: String,
    pub architecture: String,
    pub delta_size: u64,
    pub full_size: u64,
    pub savings_percent: f64,
}