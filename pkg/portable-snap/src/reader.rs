//! Snap reader - reads and extracts Snap packages.

use std::path::{Path, PathBuf};
use std::fs;
use portable_core::{Error, Result, Package, PackageMetadata, PackageFormat, Architecture, Manifest, ManifestEntry, FileEntry, DirectoryEntry, SymlinkEntry, FileMode, Hash, HashAlgorithm};
use tokio::fs;
use tempfile::TempDir;
use walkdir::WalkDir;
use crate::SnapMetadata;

/// Snap reader
pub struct SnapReader {
    path: PathBuf,
}

impl SnapReader {
    pub fn new(path: &PathBuf) -> Result<Self> {
        if !path.exists() {
            return Err(Error::NotFound(format!("Snap not found: {}", path.display())));
        }

        Ok(Self {
            path: path.clone(),
        })
    }

    /// Read package metadata
    pub fn metadata(&self) -> Result<PackageMetadata> {
        let temp_dir = TempDir::new()?;
        self.extract_to(temp_dir.path())?;

        // Read meta/snap.yaml
        let snap_yaml_path = temp_dir.path().join("meta/snap.yaml");
        if snap_yaml_path.exists() {
            let content = std::fs::read_to_string(&snap_yaml_path)?;
            let snap_meta: SnapMetadata = serde_yaml::from_str(&content)?;

            let mut metadata = PackageMetadata::new(
                snap_meta.name.clone(),
                snap_meta.version.parse().unwrap_or_else(|_| semver::Version::new(0, 0, 1)),
                PackageFormat::Snap,
            );

            metadata.description = snap_meta.description;
            metadata.summary = Some(snap_meta.summary);
            metadata.architecture = Architecture::host();

            return Ok(metadata);
        }

        // Fallback: read from squashfs directly
        Err(Error::NotFound("No snap.yaml found in snap".into()))
    }

    /// Read full package
    pub async fn read_package(&self) -> Result<Package> {
        let temp_dir = TempDir::new()?;
        self.extract_to(temp_dir.path())?;

        let metadata = self.metadata()?;
        let manifest = self.build_manifest(temp_dir.path())?;

        // Read entire file for hash
        let data = fs::read(&self.path).await?;
        let hash = Hash::compute(&data, HashAlgorithm::Blake3);

        Ok(Package::new(metadata, manifest, data))
    }

    /// Extract Snap to directory
    pub async fn extract(&self, dest: &Path) -> Result<()> {
        self.extract_to(dest)?;
        Ok(())
    }

    /// Extract to directory (internal)
    fn extract_to(&self, dest: &Path) -> Result<()> {
        // Extract squashfs using unsquashfs
        let output = std::process::Command::new("unsquashfs")
            .args(["-f", "-d", dest.to_str().unwrap(), self.path.to_str().unwrap()])
            .output()
            .map_err(|e| Error::Internal(format!("Failed to extract snap: {}", e)))?;

        if !output.status.success() {
            return Err(Error::Internal(format!("Snap extraction failed: {}", String::from_utf8_lossy(&output.stderr))));
        }

        Ok(())
    }

    /// Build manifest from extracted files
    fn build_manifest(&self, root: &Path) -> Result<Manifest> {
        let mut manifest = Manifest::new();

        // Skip meta directory
        let meta_dir = root.join("meta");

        for entry in WalkDir::new(root) {
            let entry = entry?;
            let path = entry.path();

            // Skip meta directory
            if path.starts_with(&meta_dir) {
                continue;
            }

            let rel_path = path.strip_prefix(root)
                .map_err(|e| Error::Path(e.to_string()))?;

            if rel_path.as_os_str().is_empty() {
                continue;
            }

            let metadata = entry.metadata()?;

            if metadata.is_dir() {
                manifest.add_directory(DirectoryEntry::new(
                    rel_path.to_path_buf(),
                    FileMode::from_bits(metadata.mode() & 0o7777),
                ));
            } else if metadata.is_file() {
                let mut file_entry = FileEntry::new(
                    rel_path.to_path_buf(),
                    metadata.len(),
                    FileMode::from_bits(metadata.mode() & 0o7777),
                );
                file_entry.uid = metadata.uid();
                file_entry.gid = metadata.gid();
                file_entry.mtime = metadata.mtime();
                file_entry.hash = Some(Hash::compute(&std::fs::read(path)?, HashAlgorithm::Blake3));
                manifest.add_file(file_entry);
            } else if metadata.file_type().is_symlink() {
                let target = fs::read_link(path)?;
                manifest.add_symlink(SymlinkEntry::new(
                    rel_path.to_path_buf(),
                    target,
                    FileMode::symlink(),
                ));
            }
        }

        Ok(manifest)
    }

    /// Verify Snap integrity
    pub fn verify(&self) -> Result<bool> {
        let temp_dir = TempDir::new()?;
        self.extract_to(temp_dir.path())?;

        // Verify meta/snap.yaml exists
        let snap_yaml = temp_dir.path().join("meta/snap.yaml");
        if !snap_yaml.exists() {
            return Ok(false);
        }

        // Verify it's valid YAML
        let content = std::fs::read_to_string(&snap_yaml)?;
        serde_yaml::from_str::<SnapMetadata>(&content)?;

        Ok(true)
    }

    /// List apps in snap
    pub fn list_apps(&self) -> Result<Vec<String>> {
        let temp_dir = TempDir::new()?;
        self.extract_to(temp_dir.path())?;

        let snap_yaml = temp_dir.path().join("meta/snap.yaml");
        let content = std::fs::read_to_string(&snap_yaml)?;
        let snap_meta: SnapMetadata = serde_yaml::from_str(&content)?;

        Ok(snap_meta.apps.keys().cloned().collect())
    }

    /// Get snap metadata
    pub fn snap_metadata(&self) -> Result<SnapMetadata> {
        let temp_dir = TempDir::new()?;
        self.extract_to(temp_dir.path())?;

        let snap_yaml = temp_dir.path().join("meta/snap.yaml");
        let content = std::fs::read_to_string(&snap_yaml)?;
        serde_yaml::from_str(&content)
            .map_err(|e| Error::Serialization(e.into()))
    }
}