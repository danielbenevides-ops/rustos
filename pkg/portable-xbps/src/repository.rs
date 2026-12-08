//! XBPS repository management.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::fs;
use portable_core::{Error, Result, Hash, HashAlgorithm};
use tokio::fs;
use tokio::process::Command;
use crate::{XbpsIndexEntry, XbpsPackage};

/// XBPS repository
pub struct XbpsRepository {
    path: PathBuf,
    index: XbpsIndex,
}

impl XbpsRepository {
    /// Create a new XBPS repository
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            index: XbpsIndex::new(),
        }
    }

    /// Open existing repository
    pub fn open(path: PathBuf) -> Result<Self> {
        let mut repo = Self::new(path);
        repo.load_index()?;
        Ok(repo)
    }

    /// Initialize repository structure
    pub async fn init(&self) -> Result<()> {
        fs::create_dir_all(&self.path).await?;
        fs::create_dir_all(self.path.join("packages")).await?;
        
        // Create empty index
        self.index.save(&self.path).await?;
        
        Ok(())
    }

    /// Add a package to the repository
    pub async fn add_package(&mut self, package_path: &Path) -> Result<()> {
        let filename = package_path.file_name()
            .ok_or_else(|| Error::InvalidFormat("Invalid package filename".into()))?
            .to_string_lossy().to_string();

        // Copy package to repo
        let dest = self.path.join("packages").join(&filename);
        fs::copy(package_path, &dest).await?;

        // Read package metadata
        let reader = crate::XbpsReader::new(&dest)?;
        let xbps_meta = reader.xbps_metadata()?;

        // Add to index
        let entry = XbpsIndexEntry {
            pkgname: xbps_meta.pkgname,
            version: xbps_meta.version,
            revision: xbps_meta.revision,
            arch: xbps_meta.arch,
            filename,
            size: xbps_meta.size,
            sha256: self.compute_sha256(&dest).await?,
            build_time: chrono::Utc::now().timestamp(),
            depends: xbps_meta.run_depends,
            provides: xbps_meta.provides,
            conflicts: xbps_meta.conflicts,
            replaces: xbps_meta.replaces,
        };

        self.index.add_entry(entry);
        self.index.save(&self.path).await?;

        Ok(())
    }

    /// Remove a package from the repository
    pub async fn remove_package(&mut self, pkgname: &str, version: &str, arch: &str) -> Result<bool> {
        let removed = self.index.remove_package(pkgname, version, arch);
        if removed {
            // Remove package file
            let filename = format!("{}-{}_{}.xbps", pkgname, version, arch);
            let pkg_path = self.path.join("packages").join(&filename);
            if pkg_path.exists() {
                fs::remove_file(pkg_path).await?;
            }
            self.index.save(&self.path).await?;
        }
        Ok(removed)
    }

    /// Get package index entry
    pub fn get_package(&self, pkgname: &str, version: &str, arch: &str) -> Option<&XbpsIndexEntry> {
        self.index.get_package(pkgname, version, arch)
    }

    /// Find packages by name
    pub fn find_packages(&self, pkgname: &str) -> Vec<&XbpsIndexEntry> {
        self.index.find_packages(pkgname)
    }

    /// Get all packages
    pub fn all_packages(&self) -> &[XbpsIndexEntry] {
        &self.index.entries
    }

    /// Update repository index
    pub async fn update_index(&mut self) -> Result<()> {
        // Re-scan packages directory
        let packages_dir = self.path.join("packages");
        if !packages_dir.exists() {
            return Ok(());
        }

        let mut new_index = XbpsIndex::new();

        for entry in fs::read_dir(&packages_dir).await? {
            let entry = entry?;
            if entry.file_type().await?.is_file() {
                let path = entry.path();
                if path.extension().and_then(|s| s.to_str()) == Some("xbps") {
                    if let Ok(reader) = crate::XbpsReader::new(&path) {
                        if let Ok(xbps_meta) = reader.xbps_metadata() {
                            let entry = XbpsIndexEntry {
                                pkgname: xbps_meta.pkgname,
                                version: xbps_meta.version,
                                revision: xbps_meta.revision,
                                arch: xbps_meta.arch,
                                filename: entry.file_name().to_string_lossy().to_string(),
                                size: xbps_meta.size,
                                sha256: self.compute_sha256(&path).await.unwrap_or_default(),
                                build_time: chrono::Utc::now().timestamp(),
                                depends: xbps_meta.run_depends,
                                provides: xbps_meta.provides,
                                conflicts: xbps_meta.conflicts,
                                replaces: xbps_meta.replaces,
                            };
                            new_index.add_entry(entry);
                        }
                    }
                }
            }
        }

        self.index = new_index;
        self.index.save(&self.path).await?;
        Ok(())
    }

    /// Sign repository index
    pub async fn sign_index(&self, gpg_key: &str) -> Result<()> {
        let index_path = self.path.join("index.xbps");
        let output = Command::new("gpg")
            .args(["--detach-sign", "--armor", "--local-user", gpg_key, index_path.to_str().unwrap()])
            .output()
            .await
            .map_err(|e| Error::Internal(format!("Failed to sign index: {}", e)))?;

        if !output.status.success() {
            return Err(Error::Internal(format!("GPG sign failed: {}", String::from_utf8_lossy(&output.stderr))));
        }

        Ok(())
    }

    /// Verify repository index signature
    pub async fn verify_index(&self) -> Result<bool> {
        let index_path = self.path.join("index.xbps");
        let sig_path = self.path.join("index.xbps.asc");

        if !sig_path.exists() {
            return Ok(false);
        }

        let output = Command::new("gpg")
            .args(["--verify", sig_path.to_str().unwrap(), index_path.to_str().unwrap()])
            .output()
            .await
            .map_err(|e| Error::Internal(format!("Failed to verify index: {}", e)))?;

        Ok(output.status.success())
    }

    async fn compute_sha256(&self, path: &Path) -> Result<String> {
        let data = fs::read(path).await?;
        let hash = Hash::compute(&data, HashAlgorithm::Sha256);
        Ok(hash.to_hex())
    }

    fn load_index(&mut self) -> Result<()> {
        let index_path = self.path.join("index.xbps");
        if index_path.exists() {
            let data = std::fs::read(&index_path)?;
            self.index = serde_json::from_slice(&data)?;
        }
        Ok(())
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// XBPS repository index
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct XbpsIndex {
    pub version: u32,
    pub entries: Vec<XbpsIndexEntry>,
    pub generated: i64,
}

impl XbpsIndex {
    pub fn new() -> Self {
        Self {
            version: 1,
            entries: Vec::new(),
            generated: chrono::Utc::now().timestamp(),
        }
    }

    pub fn add_entry(&mut self, entry: XbpsIndexEntry) {
        // Remove existing entry with same name/version/arch
        self.entries.retain(|e| !(e.pkgname == entry.pkgname && e.version == entry.version && e.arch == entry.arch));
        self.entries.push(entry);
    }

    pub fn remove_package(&mut self, pkgname: &str, version: &str, arch: &str) -> bool {
        let len = self.entries.len();
        self.entries.retain(|e| !(e.pkgname == pkgname && e.version == version && e.arch == arch));
        self.entries.len() != len
    }

    pub fn get_package(&self, pkgname: &str, version: &str, arch: &str) -> Option<&XbpsIndexEntry> {
        self.entries.iter().find(|e| e.pkgname == pkgname && e.version == version && e.arch == arch)
    }

    pub fn find_packages(&self, pkgname: &str) -> Vec<&XbpsIndexEntry> {
        self.entries.iter().filter(|e| e.pkgname == pkgname).collect()
    }

    pub async fn save(&self, repo_path: &Path) -> Result<()> {
        let index_path = repo_path.join("index.xbps");
        let data = serde_json::to_vec_pretty(self)?;
        fs::write(&index_path, data).await?;
        Ok(())
    }
}

impl Default for XbpsIndex {
    fn default() -> Self {
        Self::new()
    }
}

/// XBPS package manager for installing/removing packages
pub struct XbpsPackageManager {
    root_dir: PathBuf,
    repositories: Vec<XbpsRepository>,
    config: XbpsConfig,
}

#[derive(Debug, Clone)]
pub struct XbpsConfig {
    pub root_dir: PathBuf,
    pub db_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub repositories: Vec<String>,
    pub ignore_pkgs: Vec<String>,
    pub ignore_deps: Vec<String>,
}

impl Default for XbpsConfig {
    fn default() -> Self {
        Self {
            root_dir: PathBuf::from("/"),
            db_dir: PathBuf::from("/var/db/xbps"),
            cache_dir: PathBuf::from("/var/cache/xbps"),
            repositories: Vec::new(),
            ignore_pkgs: Vec::new(),
            ignore_deps: Vec::new(),
        }
    }
}

impl XbpsPackageManager {
    pub fn new(config: XbpsConfig) -> Result<Self> {
        let mut repos = Vec::new();
        for repo_url in &config.repositories {
            let repo = XbpsRepository::open(PathBuf::from(repo_url))?;
            repos.push(repo);
        }

        Ok(Self {
            root_dir: config.root_dir.clone(),
            repositories: repos,
            config,
        })
    }

    pub async fn install(&mut self, pkgname: &str) -> Result<()> {
        // Find package in repositories
        let mut candidates = Vec::new();
        for repo in &self.repositories {
            for entry in repo.find_packages(pkgname) {
                candidates.push((repo, entry));
            }
        }

        if candidates.is_empty() {
            return Err(Error::NotFound(format!("Package not found: {}", pkgname)));
        }

        // Sort by version (highest first)
        candidates.sort_by(|a, b| b.1.version.cmp(&a.1.version));

        // Install highest version
        let (repo, entry) = &candidates[0];
        self.install_package(entry, repo).await
    }

    async fn install_package(&self, entry: &XbpsIndexEntry, repo: &XbpsRepository) -> Result<()> {
        let pkg_path = repo.path().join("packages").join(&entry.filename);
        
        // Verify hash
        let computed = self.compute_file_hash(&pkg_path).await?;
        if computed != entry.sha256 {
            return Err(Error::ChecksumMismatch(entry.sha256.clone(), computed));
        }

        // Extract and install
        let temp_dir = tempfile::TempDir::new()?;
        let reader = crate::XbpsReader::new(&pkg_path)?;
        reader.extract(temp_dir.path()).await?;

        // Copy files to root
        let data_dir = temp_dir.path().join("data");
        if data_dir.exists() {
            portable_core::util::copy_dir_all(&data_dir, &self.root_dir)?;
        }

        // Register in local database
        self.register_package(entry).await?;

        Ok(())
    }

    async fn register_package(&self, entry: &XbpsIndexEntry) -> Result<()> {
        let db_dir = self.config.db_dir.join("packages");
        fs::create_dir_all(&db_dir).await?;
        
        let pkg_db = db_dir.join(format!("{}-{}", entry.pkgname, entry.version));
        fs::create_dir_all(&pkg_db).await?;

        // Write package metadata
        let meta = serde_json::to_string_pretty(entry)?;
        fs::write(pkg_db.join("metadata.json"), meta).await?;

        Ok(())
    }

    pub async fn remove(&mut self, pkgname: &str) -> Result<()> {
        // Find installed package
        let db_dir = self.config.db_dir.join("packages");
        let pkg_db = db_dir.join(format!("{}-*", pkgname));
        
        // Remove files (would need to track installed files)
        // For now, just remove database entry
        if pkg_db.exists() {
            fs::remove_dir_all(&pkg_db).await?;
        }

        Ok(())
    }

    pub async fn query(&self, pkgname: &str) -> Result<Vec<XbpsIndexEntry>> {
        let mut results = Vec::new();
        for repo in &self.repositories {
            for entry in repo.find_packages(pkgname) {
                results.push(entry.clone());
            }
        }
        Ok(results)
    }

    async fn compute_file_hash(&self, path: &Path) -> Result<String> {
        let data = fs::read(path).await?;
        let hash = Hash::compute(&data, HashAlgorithm::Sha256);
        Ok(hash.to_hex())
    }
}