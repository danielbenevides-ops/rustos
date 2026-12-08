//! XBPS builder - creates XBPS packages from portable packages.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::fs;
use portable_core::{Error, Result, Package, PackageMetadata, PackageFormat, Architecture, Manifest, ManifestEntry, FileEntry, DirectoryEntry, SymlinkEntry, FileMode, Hash, HashAlgorithm, CompressionAlgorithm};
use tokio::fs;
use tokio::process::Command;
use walkdir::WalkDir;
use tempfile::TempDir;
use flate2::write::GzEncoder;
use flate2::Compression as GzCompression;
use std::io::Write;

/// XBPS builder
pub struct XbpsBuilder {
    source_dir: Option<PathBuf>,
    metadata: Option<PackageMetadata>,
    xbps_metadata: Option<XbpsPackage>,
    build_dir: Option<PathBuf>,
    output_path: Option<PathBuf>,
    compression: CompressionAlgorithm,
    compression_level: u32,
}

impl XbpsBuilder {
    pub fn new() -> Self {
        Self {
            source_dir: None,
            metadata: None,
            xbps_metadata: None,
            build_dir: None,
            output_path: None,
            compression: CompressionAlgorithm::Gzip,
            compression_level: 6,
        }
    }

    pub fn set_source_dir(&mut self, dir: &Path) {
        self.source_dir = Some(dir.to_path_buf());
    }

    pub fn set_metadata(&mut self, metadata: PackageMetadata) {
        self.metadata = Some(metadata);
    }

    pub fn set_xbps_metadata(&mut self, metadata: XbpsPackage) {
        self.xbps_metadata = Some(metadata);
    }

    pub fn set_build_dir(&mut self, dir: &Path) {
        self.build_dir = Some(dir.to_path_buf());
    }

    pub fn set_output_path(&mut self, path: &Path) {
        self.output_path = Some(path.to_path_buf());
    }

    pub fn set_compression(&mut self, algorithm: CompressionAlgorithm, level: u32) {
        self.compression = algorithm;
        self.compression_level = level;
    }

    /// Build XBPS from portable package
    pub async fn build_from_package(&mut self, package: &Package) -> Result<()> {
        let temp_dir = TempDir::new()?;
        let build_root = temp_dir.path().join("xbps-build");
        fs::create_dir_all(&build_root).await?;

        // Extract package to build root
        self.extract_package(package, &build_root).await?;

        // Generate XBPS metadata from package metadata
        let xbps_meta = self.generate_xbps_metadata(package)?;
        self.xbps_metadata = Some(xbps_meta);

        // Build the XBPS package
        self.build().await?;

        temp_dir.keep();
        Ok(())
    }

    /// Generate XBPS metadata from package metadata
    fn generate_xbps_metadata(&self, package: &Package) -> Result<XbpsPackage> {
        let meta = self.metadata.as_ref().unwrap_or(&package.metadata);
        
        let mut files = Vec::new();
        for entry in package.manifest.all_entries() {
            match entry {
                ManifestEntry::File(f) => {
                    files.push(XbpsFile {
                        path: f.path.to_string_lossy().to_string(),
                        mode: f.mode.bits(),
                        uid: f.uid,
                        gid: f.gid,
                        size: f.size,
                        mtime: f.mtime,
                        sha256: f.hash.as_ref().map(|h| h.to_hex()).unwrap_or_default(),
                        file_type: "file".to_string(),
                        link_target: f.hardlink.as_ref().map(|p| p.to_string_lossy().to_string()),
                    });
                }
                ManifestEntry::Directory(d) => {
                    files.push(XbpsFile {
                        path: d.path.to_string_lossy().to_string(),
                        mode: d.mode.bits(),
                        uid: d.uid,
                        gid: d.gid,
                        size: 0,
                        mtime: d.mtime,
                        sha256: String::new(),
                        file_type: "dir".to_string(),
                        link_target: None,
                    });
                }
                ManifestEntry::Symlink(s) => {
                    files.push(XbpsFile {
                        path: s.path.to_string_lossy().to_string(),
                        mode: s.mode.bits(),
                        uid: s.uid,
                        gid: s.gid,
                        size: 0,
                        mtime: 0,
                        sha256: String::new(),
                        file_type: "symlink".to_string(),
                        link_target: Some(s.target.to_string_lossy().to_string()),
                    });
                }
                ManifestEntry::Device(dev) => {
                    files.push(XbpsFile {
                        path: dev.path.to_string_lossy().to_string(),
                        mode: dev.mode.bits(),
                        uid: dev.uid,
                        gid: dev.gid,
                        size: 0,
                        mtime: 0,
                        sha256: String::new(),
                        file_type: match dev.device_type {
                            portable_core::FileType::BlockDevice => "block".to_string(),
                            portable_core::FileType::CharDevice => "char".to_string(),
                            _ => "device".to_string(),
                        },
                        link_target: None,
                    });
                }
            }
        }

        let mut run_depends = Vec::new();
        for (dep, ver) in &meta.depends {
            run_depends.push(format!("{}>={}", dep, ver));
        }

        let mut build_depends = Vec::new();
        for (dep, ver) in &meta.makedepends {
            build_depends.push(format!("{}>={}", dep, ver));
        }

        Ok(XbpsPackage {
            pkgname: meta.name.clone(),
            version: meta.version.to_string(),
            revision: "1".to_string(),
            arch: meta.architecture.to_string(),
            maintainer: meta.maintainer.clone().unwrap_or_else(|| "Unknown <unknown@example.com>".to_string()),
            license: meta.license.clone(),
            short_desc: meta.summary.clone().unwrap_or_else(|| meta.description.clone()),
            long_desc: meta.description.clone(),
            homepage: meta.homepage.clone().unwrap_or_default(),
            build_options: vec!["bootstrap".to_string()],
            run_depends,
            build_depends,
            provides: meta.provides.clone(),
            conflicts: meta.conflicts.clone(),
            replaces: meta.replaces.clone(),
            preserves: meta.backup.iter().map(|p| p.to_string_lossy().to_string()).collect(),
            config_files: meta.backup.iter().map(|p| p.to_string_lossy().to_string()).collect(),
            files,
            hash: meta.hash.to_hex(),
            size: package.size(),
            installed_size: meta.installed_size,
            filename: format!("{}-{}_{}.xbps", meta.name, meta.version, meta.architecture),
        })
    }

    /// Build the XBPS package
    pub async fn build(&mut self) -> Result<()> {
        let xbps_meta = self.xbps_metadata.as_ref()
            .ok_or_else(|| Error::invalid_format("XBPS metadata not set"))?;

        let build_dir = self.build_dir.as_ref()
            .map(|p| p.clone())
            .unwrap_or_else(|| std::env::temp_dir().join("xbps-build"));

        let pkg_dir = build_dir.join(&xbps_meta.filename).with_extension("");
        let meta_dir = pkg_dir.join("meta");
        let data_dir = pkg_dir.join("data");

        fs::create_dir_all(&meta_dir).await?;
        fs::create_dir_all(&data_dir).await?;

        // Copy source files to data directory
        if let Some(source_dir) = &self.source_dir {
            self.copy_source_to_data(source_dir, &data_dir).await?;
        }

        // Write meta files
        self.write_meta_files(&meta_dir, xbps_meta).await?;

        // Create data.tar archive
        self.create_data_tar(&pkg_dir).await?;

        // Create final XBPS package
        let output = self.output_path.as_ref()
            .map(|p| p.clone())
            .unwrap_or_else(|| std::env::temp_dir().join(&xbps_meta.filename));

        self.create_xbps_package(&pkg_dir, &output).await?;

        self.output_path = Some(output);
        Ok(())
    }

    async fn extract_package(&self, package: &Package, dest: &Path) -> Result<()> {
        let compression = portable_core::Compression::new(package.metadata.compression, package.metadata.compression_level);
        let decompressed = compression.decompress(&package.data)?;
        
        let tar_path = dest.join("package.tar");
        fs::write(&tar_path, &decompressed).await?;
        
        let output = Command::new("tar")
            .args(["-xf", tar_path.to_str().unwrap(), "-C", dest.to_str().unwrap()])
            .output()
            .await
            .map_err(|e| Error::Internal(format!("Failed to extract package: {}", e)))?;

        if !output.status.success() {
            return Err(Error::Internal(format!("Tar extraction failed: {}", String::from_utf8_lossy(&output.stderr))));
        }

        Ok(())
    }

    async fn copy_source_to_data(&self, source: &Path, data: &Path) -> Result<()> {
        for entry in WalkDir::new(source) {
            let entry = entry?;
            let path = entry.path();
            let rel_path = path.strip_prefix(source)
                .map_err(|e| Error::Path(e.to_string()))?;

            if rel_path.as_os_str().is_empty() {
                continue;
            }

            let dest_path = data.join(rel_path);

            if path.is_dir() {
                fs::create_dir_all(&dest_path).await?;
            } else if path.is_file() {
                if let Some(parent) = dest_path.parent() {
                    fs::create_dir_all(parent).await?;
                }
                fs::copy(path, &dest_path).await?;
            }
        }
        Ok(())
    }

    async fn write_meta_files(&self, meta_dir: &Path, xbps_meta: &XbpsPackage) -> Result<()> {
        // Write pkgname
        fs::write(meta_dir.join("pkgname"), &xbps_meta.pkgname).await?;

        // Write version
        fs::write(meta_dir.join("version"), &xbps_meta.version).await?;

        // Write revision
        fs::write(meta_dir.join("revision"), &xbps_meta.revision).await?;

        // Write arch
        fs::write(meta_dir.join("arch"), &xbps_meta.arch).await?;

        // Write maintainer
        fs::write(meta_dir.join("maintainer"), &xbps_meta.maintainer).await?;

        // Write license
        fs::write(meta_dir.join("license"), &xbps_meta.license).await?;

        // Write short_desc
        fs::write(meta_dir.join("short_desc"), &xbps_meta.short_desc).await?;

        // Write long_desc
        fs::write(meta_dir.join("long_desc"), &xbps_meta.long_desc).await?;

        // Write homepage
        fs::write(meta_dir.join("homepage"), &xbps_meta.homepage).await?;

        // Write build_options
        fs::write(meta_dir.join("build_options"), xbps_meta.build_options.join("\n")).await?;

        // Write run_depends
        fs::write(meta_dir.join("run_depends"), xbps_meta.run_depends.join(" ")).await?;

        // Write build_depends
        fs::write(meta_dir.join("build_depends"), xbps_meta.build_depends.join(" ")).await?;

        // Write provides
        if !xbps_meta.provides.is_empty() {
            fs::write(meta_dir.join("provides"), xbps_meta.provides.join(" ")).await?;
        }

        // Write conflicts
        if !xbps_meta.conflicts.is_empty() {
            fs::write(meta_dir.join("conflicts"), xbps_meta.conflicts.join(" ")).await?;
        }

        // Write replaces
        if !xbps_meta.replaces.is_empty() {
            fs::write(meta_dir.join("replaces"), xbps_meta.replaces.join(" ")).await?;
        }

        // Write preserves
        if !xbps_meta.preserves.is_empty() {
            fs::write(meta_dir.join("preserves"), xbps_meta.preserves.join("\n")).await?;
        }

        // Write config_files
        if !xbps_meta.config_files.is_empty() {
            fs::write(meta_dir.join("config_files"), xbps_meta.config_files.join("\n")).await?;
        }

        // Write files list with metadata
        let mut files_content = String::new();
        for file in &xbps_meta.files {
            let line = format!("{} {} {} {} {} {} {} {}",
                file.path,
                file.mode,
                file.uid,
                file.gid,
                file.size,
                file.mtime,
                file.sha256,
                file.file_type,
            );
            files_content.push_str(&line);
            if let Some(target) = &file.link_target {
                files_content.push_str(&format!(" {}", target));
            }
            files_content.push('\n');
        }
        fs::write(meta_dir.join("files"), files_content).await?;

        Ok(())
    }

    async fn create_data_tar(&self, pkg_dir: &Path) -> Result<()> {
        let data_dir = pkg_dir.join("data");
        let tar_path = pkg_dir.join("data.tar");

        let output = Command::new("tar")
            .args(["-cf", tar_path.to_str().unwrap(), "-C", data_dir.to_str().unwrap(), "."])
            .output()
            .await
            .map_err(|e| Error::Internal(format!("Failed to create data.tar: {}", e)))?;

        if !output.status.success() {
            return Err(Error::Internal(format!("Tar creation failed: {}", String::from_utf8_lossy(&output.stderr))));
        }

        Ok(())
    }

    async fn create_xbps_package(&self, pkg_dir: &Path, output: &Path) -> Result<()> {
        // XBPS package is a compressed tarball of the pkg directory
        // containing meta/ and data.tar
        
        let tar_path = output.with_extension("tar");
        
        let output = Command::new("tar")
            .args(["-cf", tar_path.to_str().unwrap(), "-C", pkg_dir.to_str().unwrap(), "."])
            .output()
            .await
            .map_err(|e| Error::Internal(format!("Failed to create package tar: {}", e)))?;

        if !output.status.success() {
            return Err(Error::Internal(format!("Package tar creation failed: {}", String::from_utf8_lossy(&output.stderr))));
        }

        // Compress with gzip
        let tar_data = std::fs::read(&tar_path)?;
        let mut encoder = GzEncoder::new(Vec::new(), GzCompression::new(self.compression_level));
        encoder.write_all(&tar_data)?;
        let compressed = encoder.finish()?;
        std::fs::write(output, compressed)?;

        // Clean up
        std::fs::remove_file(&tar_path)?;

        Ok(())
    }

    /// Write final XBPS file
    pub async fn write(&self, output: &Path) -> Result<()> {
        if let Some(built_path) = &self.output_path {
            if built_path.exists() {
                fs::copy(built_path, output).await?;
                return Ok(());
            }
        }
        Err(Error::Internal("XBPS package not built. Run build() first.".into()))
    }
}

impl Default for XbpsBuilder {
    fn default() -> Self {
        Self::new()
    }
}

// Re-export XbpsPackage and XbpsFile from lib
use crate::{XbpsPackage, XbpsFile};