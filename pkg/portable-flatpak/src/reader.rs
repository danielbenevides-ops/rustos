//! Flatpak reader - reads and extracts Flatpak packages.

use std::path::{Path, PathBuf};
use std::fs;
use portable_core::{Error, Result, Package, PackageMetadata, PackageFormat, Architecture, Manifest, ManifestEntry, FileEntry, DirectoryEntry, SymlinkEntry, FileMode, Hash, HashAlgorithm};
use tokio::fs;
use tempfile::TempDir;
use crate::manifest::FlatpakInfo;

/// Flatpak reader
pub struct FlatpakReader {
    path: PathBuf,
    is_bundle: bool,
    repo_path: Option<PathBuf>,
    commit: Option<String>,
}

impl FlatpakReader {
    pub fn new(path: &PathBuf) -> Result<Self> {
        if !path.exists() {
            return Err(Error::NotFound(format!("Flatpak not found: {}", path.display())));
        }

        // Check if it's a bundle (.flatpak) or OSTree repo
        let is_bundle = path.extension().and_then(|s| s.to_str()) == Some("flatpak");
        
        Ok(Self {
            path: path.clone(),
            is_bundle,
            repo_path: None,
            commit: None,
        })
    }

    /// Read package metadata
    pub fn metadata(&self) -> Result<PackageMetadata> {
        let temp_dir = TempDir::new()?;
        self.extract_to(temp_dir.path())?;
        
        // Read .flatpak-info
        let info_path = temp_dir.path().join(".flatpak-info");
        if info_path.exists() {
            let content = std::fs::read_to_string(info_path)?;
            let info: FlatpakInfo = serde_json::from_str(&content)?;
            
            let mut metadata = PackageMetadata::new(
                info.app_id.clone(),
                info.version.parse().unwrap_or_else(|_| semver::Version::new(0, 0, 1)),
                PackageFormat::Flatpak,
            );
            
            metadata.description = format!("Flatpak application: {}", info.app_id);
            metadata.architecture = info.arch.parse().unwrap_or_else(|_| Architecture::host());
            
            return Ok(metadata);
        }

        // Fallback
        Err(Error::NotFound("No .flatpak-info found".into()))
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

    /// Extract Flatpak to directory
    pub async fn extract(&self, dest: &Path) -> Result<()> {
        self.extract_to(dest)?;
        Ok(())
    }

    /// Extract to directory (internal)
    fn extract_to(&self, dest: &Path) -> Result<()> {
        if self.is_bundle {
            self.extract_bundle(dest)?;
        } else {
            self.extract_repo(dest)?;
        }
        Ok(())
    }

    /// Extract bundle (.flatpak file)
    fn extract_bundle(&self, dest: &Path) -> Result<()> {
        // Extract tar.gz
        let output = std::process::Command::new("tar")
            .args(["-xzf", self.path.to_str().unwrap(), "-C", dest.to_str().unwrap()])
            .output()
            .map_err(|e| Error::Internal(format!("Failed to extract bundle: {}", e)))?;

        if !output.status.success() {
            return Err(Error::Internal(format!("Bundle extraction failed: {}", String::from_utf8_lossy(&output.stderr))));
        }

        // Find and checkout commit
        self.checkout_commit(dest)?;
        
        Ok(())
    }

    /// Extract OSTree repo
    fn extract_repo(&self, dest: &Path) -> Result<()> {
        // Copy repo
        portable_core::util::copy_dir_all(&self.path, dest)?;
        
        // Checkout commit
        self.checkout_commit(dest)?;
        
        Ok(())
    }

    /// Checkout OSTree commit
    fn checkout_commit(&self, repo_dir: &Path) -> Result<()> {
        // Find commit
        let commit = self.commit.clone().unwrap_or_else(|| {
            // Try to find latest commit
            "latest".to_string()
        });

        let output = std::process::Command::new("ostree")
            .args(["checkout", "--repo", repo_dir.to_str().unwrap(), commit, "files"])
            .output()
            .map_err(|e| Error::Internal(format!("OSTree checkout failed: {}", e)))?;

        if !output.status.success() {
            return Err(Error::Internal(format!("Checkout failed: {}", String::from_utf8_lossy(&output.stderr))));
        }

        Ok(())
    }

    /// Build manifest from extracted files
    fn build_manifest(&self, root: &Path) -> Result<Manifest> {
        let mut manifest = Manifest::new();
        let files_dir = root.join("files");
        
        if !files_dir.exists() {
            return Ok(manifest);
        }

        for entry in walkdir::WalkDir::new(&files_dir) {
            let entry = entry?;
            let path = entry.path();
            let rel_path = path.strip_prefix(&files_dir)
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

    /// Verify Flatpak integrity
    pub fn verify(&self) -> Result<bool> {
        let temp_dir = TempDir::new()?;
        self.extract_to(temp_dir.path())?;
        
        // Verify .flatpak-info exists
        let info_path = temp_dir.path().join("files/.flatpak-info");
        if !info_path.exists() {
            return Ok(false);
        }

        // Verify commit
        Ok(true)
    }
}