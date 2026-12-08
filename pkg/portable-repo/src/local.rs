//! Local repository management.

use std::collections::HashMap;
use std::path::PathBuf;
use portable_core::{Error, Result, PackageRef, PackageFormat, Architecture, Hash, HashAlgorithm, Signature, PublicKey, VerificationPolicy, Channel};
use tokio::fs;
use crate::index::{RepositoryIndex, IndexEntry};

/// Local repository
pub struct LocalRepository {
    name: String,
    path: PathBuf,
    channel: Channel,
    priority: i32,
    enabled: bool,
    index: RepositoryIndex,
    packages_dir: PathBuf,
    public_keys: Vec<PublicKey>,
    verification_policy: VerificationPolicy,
}

impl LocalRepository {
    pub fn new(name: String, path: PathBuf) -> Result<Self> {
        let packages_dir = path.join("packages");
        let index = RepositoryIndex::new(name.clone());
        
        Ok(Self {
            name,
            path,
            channel: Channel::Stable,
            priority: 0,
            enabled: true,
            index,
            packages_dir,
            public_keys: Vec::new(),
            verification_policy: VerificationPolicy::default(),
        })
    }

    pub fn with_channel(mut self, channel: Channel) -> Self {
        self.channel = channel;
        self
    }

    pub fn with_priority(mut self, priority: i32) -> Self {
        self.priority = priority;
        self
    }

    pub fn add_public_key(&mut self, key: PublicKey) {
        self.public_keys.push(key);
    }

    pub fn set_verification_policy(&mut self, policy: VerificationPolicy) {
        self.verification_policy = policy;
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn path(&self) -> &PathBuf {
        &self.path
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn channel(&self) -> Channel {
        self.channel
    }

    pub fn priority(&self) -> i32 {
        self.priority
    }

    /// Initialize repository
    pub async fn init(&mut self) -> Result<()> {
        fs::create_dir_all(&self.packages_dir).await?;
        fs::create_dir_all(&self.path).await?;
        
        // Load existing index
        self.load_index().await?;
        
        Ok(())
    }

    /// Add a package file to repository
    pub async fn add_package_file(&mut self, pkg_path: &PathBuf, package_ref: PackageRef) -> Result<()> {
        // Copy package to packages directory
        let dest = self.packages_dir.join(&package_ref.filename());
        fs::copy(pkg_path, &dest).await?;

        // Update package ref with local URL
        let mut package_ref = package_ref;
        package_ref.url = format!("file://{}", dest.display());

        // Add to index
        self.index.add_package(package_ref);

        // Save index
        self.save_index().await?;

        Ok(())
    }

    /// Remove package from repository
    pub async fn remove_package(&mut self, name: &str, version: &str, arch: &str) -> Result<bool> {
        let removed = self.index.remove_package(name, version, arch);
        
        if removed {
            // Remove package file
            let filename = format!("{}-{}-{}.portable", name, version, arch);
            let pkg_path = self.packages_dir.join(filename);
            if pkg_path.exists() {
                fs::remove_file(pkg_path).await?;
            }

            // Save index
            self.save_index().await?;
        }

        Ok(removed)
    }

    pub fn find_package(&self, name: &str) -> Vec<&PackageRef> {
        self.index.find_package(name)
            .into_iter()
            .map(|e| e.to_package_ref())
            .collect()
    }

    pub fn get_package(&self, name: &str, version: &str, arch: &str) -> Option<&PackageRef> {
        self.index.get_package(name, version, arch)
            .map(|e| e.to_package_ref())
    }

    pub async fn update(&mut self) -> Result<()> {
        // Scan packages directory for new packages
        self.scan_packages().await?;
        self.save_index().await?;
        Ok(())
    }

    async fn scan_packages(&mut self) -> Result<()> {
        let mut entries = fs::read_dir(&self.packages_dir).await?;
        
        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("portable") {
                // Try to load package metadata
                // This is simplified - would use format-specific reader
            }
        }
        
        Ok(())
    }

    async fn load_index(&mut self) -> Result<()> {
        let index_path = self.path.join("index.json");
        if index_path.exists() {
            let data = fs::read(index_path).await?;
            self.index = serde_json::from_slice(&data)?;
        }
        Ok(())
    }

    async fn save_index(&self) -> Result<()> {
        let index_path = self.path.join("index.json");
        let data = serde_json::to_vec_pretty(&self.index)?;
        fs::write(index_path, data).await?;
        Ok(())
    }

    /// Get package file path
    pub fn package_path(&self, package: &PackageRef) -> PathBuf {
        self.packages_dir.join(&package.filename())
    }

    /// Verify all packages
    pub async fn verify_all(&self) -> Result<Vec<String>> {
        let mut errors = Vec::new();
        
        for entry in self.index.entries.values() {
            let pkg_path = self.packages_dir.join(&entry.to_package_ref().filename());
            if pkg_path.exists() {
                let data = fs::read(&pkg_path).await?;
                let computed = Hash::compute(&data, HashAlgorithm::Blake3);
                if computed != entry.hash {
                    errors.push(format!("Hash mismatch for {}: expected {}, got {}", 
                        entry.name, entry.hash.to_hex(), computed.to_hex()));
                }
            } else {
                errors.push(format!("Package file missing: {}", entry.name));
            }
        }
        
        Ok(errors)
    }

    /// Export repository as portable format
    pub async fn export(&self, output: &PathBuf) -> Result<()> {
        // Create a portable repository bundle
        // This would include index and all packages
        Ok(())
    }
}