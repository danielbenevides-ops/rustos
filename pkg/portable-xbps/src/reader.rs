//! XBPS reader - reads and extracts XBPS packages.

use std::path::{Path, PathBuf};
use std::fs;
use portable_core::{Error, Result, Package, PackageMetadata, PackageFormat, Architecture, Manifest, ManifestEntry, FileEntry, DirectoryEntry, SymlinkEntry, DeviceEntry, FileMode, FileType, Hash, HashAlgorithm};
use tokio::fs;
use tempfile::TempDir;
use walkdir::WalkDir;
use flate2::read::GzDecoder;
use std::io::Read;
use crate::{XbpsPackage, XbpsFile};

/// XBPS reader
pub struct XbpsReader {
    path: PathBuf,
}

impl XbpsReader {
    pub fn new(path: &PathBuf) -> Result<Self> {
        if !path.exists() {
            return Err(Error::NotFound(format!("XBPS package not found: {}", path.display())));
        }

        Ok(Self {
            path: path.clone(),
        })
    }

    /// Read package metadata
    pub fn metadata(&self) -> Result<PackageMetadata> {
        let temp_dir = TempDir::new()?;
        self.extract_to(temp_dir.path())?;

        // Read meta files
        let meta_dir = temp_dir.path().join("meta");
        if !meta_dir.exists() {
            return Err(Error::NotFound("No meta directory in XBPS package".into()));
        }

        let pkgname = fs::read_to_string(meta_dir.join("pkgname"))?.trim().to_string();
        let version = fs::read_to_string(meta_dir.join("version"))?.trim().to_string();
        let revision = fs::read_to_string(meta_dir.join("revision")).unwrap_or_else(|_| "1".to_string()).trim().to_string();
        let arch = fs::read_to_string(meta_dir.join("arch"))?.trim().to_string();
        let maintainer = fs::read_to_string(meta_dir.join("maintainer")).ok().map(|s| s.trim().to_string());
        let license = fs::read_to_string(meta_dir.join("license"))?.trim().to_string();
        let short_desc = fs::read_to_string(meta_dir.join("short_desc")).ok().map(|s| s.trim().to_string());
        let long_desc = fs::read_to_string(meta_dir.join("long_desc")).ok().map(|s| s.trim().to_string());
        let homepage = fs::read_to_string(meta_dir.join("homepage")).ok().map(|s| s.trim().to_string());

        let run_depends = fs::read_to_string(meta_dir.join("run_depends")).ok().map(|s| {
            s.split_whitespace().map(|s| s.to_string()).collect()
        }).unwrap_or_default();

        let build_depends = fs::read_to_string(meta_dir.join("build_depends")).ok().map(|s| {
            s.split_whitespace().map(|s| s.to_string()).collect()
        }).unwrap_or_default();

        let provides = fs::read_to_string(meta_dir.join("provides")).ok().map(|s| {
            s.split_whitespace().map(|s| s.to_string()).collect()
        }).unwrap_or_default();

        let conflicts = fs::read_to_string(meta_dir.join("conflicts")).ok().map(|s| {
            s.split_whitespace().map(|s| s.to_string()).collect()
        }).unwrap_or_default();

        let replaces = fs::read_to_string(meta_dir.join("replaces")).ok().map(|s| {
            s.split_whitespace().map(|s| s.to_string()).collect
        }).unwrap_or_default();

        let mut depends = std::collections::HashMap::new();
        for dep in run_depends {
            if let Some(idx) = dep.find(">=") {
                let name = &dep[..idx];
                let ver = &dep[idx+2..];
                depends.insert(name.to_string(), ver.to_string());
            } else {
                depends.insert(dep, ">=0".to_string());
            }
        }

        let mut makedepends = std::collections::HashMap::new();
        for dep in build_depends {
            if let Some(idx) = dep.find(">=") {
                let name = &dep[..idx];
                let ver = &dep[idx+2..];
                makedepends.insert(name.to_string(), ver.to_string());
            } else {
                makedepends.insert(dep, ">=0".to_string());
            }
        }

        let mut metadata = PackageMetadata::new(
            pkgname,
            version.parse().unwrap_or_else(|_| semver::Version::new(0, 0, 1)),
            PackageFormat::Xbps,
        );

        metadata.revision = revision;
        metadata.architecture = arch.parse().unwrap_or_else(|_| Architecture::host());
        metadata.maintainer = maintainer;
        metadata.license = license;
        metadata.summary = short_desc;
        metadata.description = long_desc;
        metadata.homepage = homepage;
        metadata.depends = depends;
        metadata.makedepends = makedepends;
        metadata.provides = provides;
        metadata.conflicts = conflicts;
        metadata.replaces = replaces;

        Ok(metadata)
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

    /// Extract XBPS to directory
    pub async fn extract(&self, dest: &Path) -> Result<()> {
        self.extract_to(dest)?;
        Ok(())
    }

    /// Extract to directory (internal)
    fn extract_to(&self, dest: &Path) -> Result<()> {
        // Decompress gzip
        let gz_data = std::fs::read(&self.path)?;
        let mut decoder = GzDecoder::new(&gz_data[..]);
        let mut tar_data = Vec::new();
        decoder.read_to_end(&mut tar_data)?;

        // Extract tar
        let tar_path = dest.join("package.tar");
        std::fs::write(&tar_path, tar_data)?;

        let output = std::process::Command::new("tar")
            .args(["-xf", tar_path.to_str().unwrap(), "-C", dest.to_str().unwrap()])
            .output()
            .map_err(|e| Error::Internal(format!("Failed to extract XBPS: {}", e)))?;

        if !output.status.success() {
            return Err(Error::Internal(format!("XBPS extraction failed: {}", String::from_utf8_lossy(&output.stderr))));
        }

        // Clean up
        std::fs::remove_file(&tar_path)?;

        Ok(())
    }

    /// Build manifest from extracted files
    fn build_manifest(&self, root: &Path) -> Result<Manifest> {
        let mut manifest = Manifest::new();
        let data_dir = root.join("data");

        if !data_dir.exists() {
            // Try root directly
            return self.build_manifest_from_dir(root);
        }

        self.build_manifest_from_dir(&data_dir)
    }

    fn build_manifest_from_dir(&self, root: &Path) -> Result<Manifest> {
        let mut manifest = Manifest::new();

        // Read files metadata from meta/files
        let meta_dir = root.parent().unwrap().join("meta");
        let files_meta = meta_dir.join("files");
        let mut file_meta_map = std::collections::HashMap::new();

        if files_meta.exists() {
            let content = std::fs::read_to_string(&files_meta)?;
            for line in content.lines() {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 8 {
                    let path = parts[0].to_string();
                    let mode = parts[1].parse().unwrap_or(0o644);
                    let uid = parts[2].parse().unwrap_or(0);
                    let gid = parts[3].parse().unwrap_or(0);
                    let size = parts[4].parse().unwrap_or(0);
                    let mtime = parts[5].parse().unwrap_or(0);
                    let sha256 = parts[6].to_string();
                    let file_type = parts[7].to_string();
                    let link_target = if parts.len() > 8 { Some(parts[8].to_string()) } else { None };

                    file_meta_map.insert(path, (mode, uid, gid, size, mtime, sha256, file_type, link_target));
                }
            }
        }

        for entry in WalkDir::new(root) {
            let entry = entry?;
            let path = entry.path();
            let rel_path = path.strip_prefix(root)
                .map_err(|e| Error::Path(e.to_string()))?;

            if rel_path.as_os_str().is_empty() {
                continue;
            }

            let rel_path_str = rel_path.to_string_lossy().to_string();
            let metadata = entry.metadata()?;

            let (mode, uid, gid, size, mtime, sha256, file_type, link_target) = file_meta_map.get(&rel_path_str)
                .map(|(m, u, g, s, mt, h, ft, lt)| (*m, *u, *g, *s, *mt, h.clone(), ft.clone(), lt.clone()))
                .unwrap_or_else(|| {
                    (metadata.mode() & 0o7777, metadata.uid(), metadata.gid(), metadata.len(), metadata.mtime(), String::new(), "file".to_string(), None)
                });

            let file_mode = FileMode::from_bits(mode);

            match file_type.as_str() {
                "file" => {
                    let mut file_entry = FileEntry::new(rel_path.to_path_buf(), size, file_mode);
                    file_entry.uid = uid;
                    file_entry.gid = gid;
                    file_entry.mtime = mtime;
                    if !sha256.is_empty() {
                        file_entry.hash = Some(Hash::from_hex(&sha256)?);
                    }
                    manifest.add_file(file_entry);
                }
                "dir" => {
                    let mut dir_entry = DirectoryEntry::new(rel_path.to_path_buf(), file_mode);
                    dir_entry.uid = uid;
                    dir_entry.gid = gid;
                    dir_entry.mtime = mtime;
                    manifest.add_directory(dir_entry);
                }
                "symlink" => {
                    let mut symlink_entry = SymlinkEntry::new(rel_path.to_path_buf(), 
                        PathBuf::from(link_target.unwrap_or_default()), file_mode);
                    symlink_entry.uid = uid;
                    symlink_entry.gid = gid;
                    manifest.add_symlink(symlink_entry);
                }
                "block" => {
                    let dev_entry = DeviceEntry::new(rel_path.to_path_buf(), FileType::BlockDevice, 0, 0, file_mode);
                    manifest.add_device(dev_entry);
                }
                "char" => {
                    let dev_entry = DeviceEntry::new(rel_path.to_path_buf(), FileType::CharDevice, 0, 0, file_mode);
                    manifest.add_device(dev_entry);
                }
                _ => {}
            }
        }

        Ok(manifest)
    }

    /// Verify XBPS integrity
    pub fn verify(&self) -> Result<bool> {
        let temp_dir = TempDir::new()?;
        self.extract_to(temp_dir.path())?;

        // Verify meta directory exists
        let meta_dir = temp_dir.path().join("meta");
        if !meta_dir.exists() {
            return Ok(false);
        }

        // Verify required meta files
        for file in &["pkgname", "version", "arch", "license"] {
            if !meta_dir.join(file).exists() {
                return Ok(false);
            }
        }

        Ok(true)
    }

    /// Get XBPS package metadata
    pub fn xbps_metadata(&self) -> Result<XbpsPackage> {
        let temp_dir = TempDir::new()?;
        self.extract_to(temp_dir.path())?;

        let meta_dir = temp_dir.path().join("meta");
        let pkgname = fs::read_to_string(meta_dir.join("pkgname"))?.trim().to_string();
        let version = fs::read_to_string(meta_dir.join("version"))?.trim().to_string();
        let revision = fs::read_to_string(meta_dir.join("revision")).unwrap_or_else(|_| "1".to_string()).trim().to_string();
        let arch = fs::read_to_string(meta_dir.join("arch"))?.trim().to_string();
        let maintainer = fs::read_to_string(meta_dir.join("maintainer")).ok().map(|s| s.trim().to_string());
        let license = fs::read_to_string(meta_dir.join("license"))?.trim().to_string();
        let short_desc = fs::read_to_string(meta_dir.join("short_desc")).ok().map(|s| s.trim().to_string());
        let long_desc = fs::read_to_string(meta_dir.join("long_desc")).ok().map(|s| s.trim().to_string());
        let homepage = fs::read_to_string(meta_dir.join("homepage")).ok().map(|s| s.trim().to_string());

        let run_depends = fs::read_to_string(meta_dir.join("run_depends")).ok().map(|s| {
            s.split_whitespace().map(|s| s.to_string()).collect()
        }).unwrap_or_default();

        let build_depends = fs::read_to_string(meta_dir.join("build_depends")).ok().map(|s| {
            s.split_whitespace().map(|s| s.to_string()).collect()
        }).unwrap_or_default();

        let provides = fs::read_to_string(meta_dir.join("provides")).ok().map(|s| {
            s.split_whitespace().map(|s| s.to_string()).collect()
        }).unwrap_or_default();

        let conflicts = fs::read_to_string(meta_dir.join("conflicts")).ok().map(|s| {
            s.split_whitespace().map(|s| s.to_string()).collect()
        }).unwrap_or_default();

        let replaces = fs::read_to_string(meta_dir.join("replaces")).ok().map(|s| {
            s.split_whitespace().map(|s| s.to_string()).collect()
        }).unwrap_or_default();

        let preserves = fs::read_to_string(meta_dir.join("preserves")).ok().map(|s| {
            s.lines().map(|s| s.to_string()).collect()
        }).unwrap_or_default();

        let config_files = fs::read_to_string(meta_dir.join("config_files")).ok().map(|s| {
            s.lines().map(|s| s.to_string()).collect()
        }).unwrap_or_default();

        // Read files list
        let mut files = Vec::new();
        let files_meta = meta_dir.join("files");
        if files_meta.exists() {
            let content = std::fs::read_to_string(&files_meta)?;
            for line in content.lines() {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 8 {
                    files.push(XbpsFile {
                        path: parts[0].to_string(),
                        mode: parts[1].parse().unwrap_or(0),
                        uid: parts[2].parse().unwrap_or(0),
                        gid: parts[3].parse().unwrap_or(0),
                        size: parts[4].parse().unwrap_or(0),
                        mtime: parts[5].parse().unwrap_or(0),
                        sha256: parts[6].to_string(),
                        file_type: parts[7].to_string(),
                        link_target: if parts.len() > 8 { Some(parts[8].to_string()) } else { None },
                    });
                }
            }
        }

        let size = fs::metadata(&self.path)?.len();

        Ok(XbpsPackage {
            pkgname,
            version,
            revision,
            arch,
            maintainer: maintainer.unwrap_or_default(),
            license,
            short_desc: short_desc.unwrap_or_default(),
            long_desc: long_desc.unwrap_or_default(),
            homepage: homepage.unwrap_or_default(),
            build_options: vec![],
            run_depends,
            build_depends,
            provides,
            conflicts,
            replaces,
            preserves,
            config_files,
            files,
            hash: String::new(),
            size,
            installed_size: files.iter().map(|f| f.size).sum(),
            filename: self.path.file_name().unwrap().to_string_lossy().to_string(),
        })
    }
}