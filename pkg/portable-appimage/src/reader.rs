//! AppImage reader - reads and extracts AppImage packages.

use std::path::{Path, PathBuf};
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use portable_core::{Error, Result, Package, PackageMetadata, PackageFormat, Architecture, Manifest, ManifestEntry, FileEntry, DirectoryEntry, SymlinkEntry, FileMode, DesktopEntry, Hash, HashAlgorithm};
use tokio::fs;
use squashfs::{SquashFsReader, SquashFsOptions};
use tempfile::TempDir;

/// AppImage reader
pub struct AppImageReader {
    path: PathBuf,
    squashfs_offset: Option<u64>,
    squashfs_size: Option<u64>,
}

impl AppImageReader {
    pub fn new(path: &PathBuf) -> Result<Self> {
        let mut reader = Self {
            path: path.clone(),
            squashfs_offset: None,
            squashfs_size: None,
        };
        reader.find_squashfs()?;
        Ok(reader)
    }

    /// Find squashfs offset in AppImage file
    fn find_squashfs(&mut self) -> Result<()> {
        let mut file = fs::File::open(&self.path)?;
        let mut buffer = [0u8; 4096];
        
        // Search for squashfs magic (hsqs or sqsh)
        let mut offset = 0;
        loop {
            let n = file.read(&mut buffer)?;
            if n == 0 { break; }
            
            // Search for magic bytes
            for i in 0..n.saturating_sub(3) {
                if &buffer[i..i+4] == b"hsqs" || &buffer[i..i+4] == b"sqsh" {
                    self.squashfs_offset = Some(offset + i as u64);
                    // Get file size for squashfs size
                    let file_size = file.metadata()?.len();
                    self.squashfs_size = Some(file_size - self.squashfs_offset.unwrap());
                    return Ok(());
                }
            }
            offset += n as u64;
        }
        
        Err(Error::invalid_format("No squashfs found in AppImage"))
    }

    /// Read package metadata
    pub fn metadata(&self) -> Result<PackageMetadata> {
        // Extract desktop entry from AppImage
        let temp_dir = TempDir::new()?;
        self.extract_squashfs(temp_dir.path())?;
        
        // Look for .desktop file
        let desktop = self.find_desktop_entry(temp_dir.path())?;
        
        let mut metadata = PackageMetadata::new(
            desktop.name.clone(),
            desktop.exec.as_ref()
                .and_then(|e| e.split_whitespace().next())
                .and_then(|s| s.trim_start_matches("./"))
                .and_then(|s| s.strip_prefix("usr/bin/"))
                .unwrap_or("unknown")
                .parse()
                .unwrap_or_else(|_| semver::Version::new(0, 0, 1)),
            PackageFormat::AppImage,
        );
        
        metadata.description = desktop.comment.clone().unwrap_or_default();
        metadata.architecture = Architecture::host();
        
        Ok(metadata)
    }

    /// Find desktop entry in extracted squashfs
    fn find_desktop_entry(&self, root: &Path) -> Result<DesktopEntry> {
        for entry in walkdir::WalkDir::new(root) {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("desktop") {
                let content = std::fs::read_to_string(path)?;
                return DesktopEntry::from_desktop_file(&content);
            }
        }
        
        // Fallback: check for AppRun
        let apprun = root.join("AppRun");
        if apprun.exists() {
            let content = std::fs::read_to_string(apprun)?;
            if let Some(line) = content.lines().find(|l| l.starts_with("# AppRun script for ")) {
                let name = line["# AppRun script for ".len()..].trim().to_string();
                return Ok(DesktopEntry::new_application(name, "./AppRun".to_string()));
            }
        }
        
        Err(Error::NotFound("No desktop entry found".into()))
    }

    /// Extract squashfs to directory
    fn extract_squashfs(&self, dest: &Path) -> Result<()> {
        let mut file = fs::File::open(&self.path)?;
        let offset = self.squashfs_offset.ok_or_else(|| Error::invalid_format("No squashfs offset"))?;
        
        file.seek(SeekFrom::Start(offset))?;
        
        let reader = SquashFsReader::new(file)
            .map_err(|e| Error::Decompression(format!("Failed to open squashfs: {}", e)))?;
        
        reader.extract_all(dest)
            .map_err(|e| Error::Decompression(format!("Failed to extract squashfs: {}", e)))?;
        
        Ok(())
    }

    /// Read full package
    pub async fn read_package(&self) -> Result<Package> {
        let temp_dir = TempDir::new()?;
        self.extract_squashfs(temp_dir.path())?;
        
        let metadata = self.metadata()?;
        let manifest = self.build_manifest(temp_dir.path())?;
        
        // Read entire file for hash
        let data = fs::read(&self.path).await?;
        let hash = Hash::compute(&data, HashAlgorithm::Blake3);
        
        Ok(Package::new(metadata, manifest, data))
    }

    /// Build manifest from extracted files
    fn build_manifest(&self, root: &Path) -> Result<Manifest> {
        let mut manifest = Manifest::new();
        
        for entry in walkdir::WalkDir::new(root) {
            let entry = entry?;
            let path = entry.path();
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

    /// Verify AppImage integrity
    pub fn verify(&self) -> Result<bool> {
        // Check squashfs can be read
        let temp_dir = TempDir::new()?;
        self.extract_squashfs(temp_dir.path())?;
        Ok(true)
    }

    /// Extract AppImage contents
    pub async fn extract(&self, dest: &Path) -> Result<()> {
        self.extract_squashfs(dest)?;
        Ok(())
    }

    /// Get squashfs offset
    pub fn squashfs_offset(&self) -> Option<u64> {
        self.squashfs_offset
    }

    /// Get squashfs size
    pub fn squashfs_size(&self) -> Option<u64> {
        self.squashfs_size
    }
}