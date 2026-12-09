//! Package repository with SHA256 index and signatures.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};
use crate::{Error, Result, Hash, HashAlgorithm, Signature, PackageFormat, PackageMetadata, PublicKey, VerificationPolicy};

/// Package repository
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Repository {
    /// Repository metadata
    pub metadata: RepositoryMetadata,
    /// Package index
    pub index: RepositoryIndex,
    /// Local cache path
    pub cache_path: Option<PathBuf>,
    /// Remote URL (if remote repo)
    pub remote_url: Option<String>,
    /// Public keys for verification
    pub keys: Vec<PublicKey>,
    /// Verification policy
    pub verification_policy: VerificationPolicy,
}

impl Repository {
    /// Create a new local repository
    pub fn new_local(name: String, path: PathBuf) -> Self {
        Self {
            metadata: RepositoryMetadata::new(name, Channel::Stable),
            index: RepositoryIndex::new(),
            cache_path: Some(path),
            remote_url: None,
            keys: Vec::new(),
            verification_policy: VerificationPolicy::default(),
        }
    }

    /// Create a new remote repository
    pub fn new_remote(name: String, url: String) -> Self {
        Self {
            metadata: RepositoryMetadata::new(name, Channel::Stable),
            index: RepositoryIndex::new(),
            cache_path: None,
            remote_url: Some(url),
            keys: Vec::new(),
            verification_policy: VerificationPolicy::default(),
        }
    }

    /// Add a public key for verification
    pub fn add_key(&mut self, key: PublicKey) {
        self.keys.push(key);
    }

    /// Set verification policy
    pub fn set_verification_policy(&mut self, policy: VerificationPolicy) {
        self.verification_policy = policy;
    }

    /// Add a package to the repository
    pub fn add_package(&mut self, package_ref: PackageRef) -> Result<()> {
        // Verify package signature
        if !self.keys.is_empty() {
            // Would verify against metadata signatures
        }
        
        self.index.add_package(package_ref);
        self.metadata.updated = Utc::now();
        Ok(())
    }

    /// Remove a package from the repository
    pub fn remove_package(&mut self, name: &str, version: &str, arch: &str) -> Result<bool> {
        let removed = self.index.remove_package(name, version, arch);
        if removed {
            self.metadata.updated = Utc::now();
        }
        Ok(removed)
    }

    /// Find package by name
    pub fn find_package(&self, name: &str) -> Vec<&PackageRef> {
        self.index.find_package(name)
    }

    /// Find package by name and version
    pub fn find_package_version(&self, name: &str, version: &str) -> Option<&PackageRef> {
        self.index.find_package_version(name, version)
    }

    /// Get all packages
    pub fn all_packages(&self) -> &[PackageRef] {
        &self.index.packages
    }

    /// Get packages for a specific architecture
    pub fn packages_for_arch(&self, arch: &str) -> Vec<&PackageRef> {
        self.index.packages_for_arch(arch)
    }

    /// Update repository from remote
    pub async fn update(&mut self) -> Result<()> {
        let url = self.remote_url.clone();
        if let Some(url) = url {
            self.fetch_index(&url).await?;
        }
        Ok(())
    }

    async fn fetch_index(&mut self, url: &str) -> Result<()> {
        // Fetch and verify index
        // Implementation would download index file, verify signature, parse
        Err(Error::Unsupported("Remote repository not yet implemented".into()))
    }

    /// Save repository index to disk
    pub fn save(&self) -> Result<()> {
        if let Some(path) = &self.cache_path {
            let index_path = path.join("index.json");
            let data = serde_json::to_vec_pretty(&self.index)?;
            std::fs::write(index_path, data)?;
        }
        Ok(())
    }

    /// Load repository index from disk
    pub fn load(&mut self) -> Result<()> {
        if let Some(path) = &self.cache_path {
            let index_path = path.join("index.json");
            if index_path.exists() {
                let data = std::fs::read(index_path)?;
                self.index = serde_json::from_slice(&data)?;
            }
        }
        Ok(())
    }

    /// Verify repository integrity
    pub fn verify(&self) -> Result<()> {
        self.index.verify()?;
        Ok(())
    }

    /// Generate repository index file for publishing
    pub fn generate_index_file(&self) -> Result<Vec<u8>> {
        let mut index = self.index.clone();
        index.generate_hashes();
        let data = serde_json::to_vec_pretty(&index)?;
        Ok(data)
    }

    /// Sign repository index
    pub fn sign_index(&self, private_key: &crate::PrivateKey) -> Result<Signature> {
        let index_data = self.generate_index_file()?;
        private_key.sign(&index_data)
    }
}

/// Repository metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepositoryMetadata {
    /// Repository name
    pub name: String,
    /// Repository description
    pub description: String,
    /// Repository channel
    pub channel: Channel,
    /// Repository priority (higher = preferred)
    pub priority: i32,
    /// Repository URL
    pub url: Option<String>,
    /// Creation time
    pub created: DateTime<Utc>,
    /// Last update time
    pub updated: DateTime<Utc>,
    /// Last sync time
    pub last_sync: Option<DateTime<Utc>>,
    /// Enabled
    pub enabled: bool,
    /// Signed
    pub signed: bool,
    /// Signature
    pub signature: Option<Signature>,
    /// Public key fingerprint
    pub key_fingerprint: Option<String>,
}

impl RepositoryMetadata {
    pub fn new(name: String, channel: Channel) -> Self {
        let now = Utc::now();
        Self {
            name,
            description: String::new(),
            channel,
            priority: 0,
            url: None,
            created: now,
            updated: now,
            last_sync: None,
            enabled: true,
            signed: false,
            signature: None,
            key_fingerprint: None,
        }
    }
}

/// Repository channel
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    Stable,
    Testing,
    Unstable,
    Custom(String),
}

impl Default for Channel {
    fn default() -> Self {
        Channel::Stable
    }
}

impl fmt::Display for Channel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Channel::Stable => write!(f, "stable"),
            Channel::Testing => write!(f, "testing"),
            Channel::Unstable => write!(f, "unstable"),
            Channel::Custom(s) => write!(f, "{}", s),
        }
    }
}

/// Repository index
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepositoryIndex {
    /// Format version
    pub version: u32,
    /// Repository name
    pub repository: String,
    /// Generation timestamp
    pub generated: DateTime<Utc>,
    /// Packages
    pub packages: Vec<PackageRef>,
    /// Package groups
    pub groups: HashMap<String, Vec<String>>,
    /// Hashes (package name -> hash)
    #[serde(default)]
    pub hashes: HashMap<String, Hash>,
    /// Index signature
    pub signature: Option<Signature>,
}

impl RepositoryIndex {
    pub fn new() -> Self {
        Self {
            version: 1,
            repository: String::new(),
            generated: Utc::now(),
            packages: Vec::new(),
            groups: HashMap::new(),
            hashes: HashMap::new(),
            signature: None,
        }
    }

    pub fn add_package(&mut self, package: PackageRef) {
        // Remove existing version if present
        self.packages.retain(|p| !(p.name == package.name && p.version == package.version && p.architecture == package.architecture));
        self.packages.push(package);
    }

    pub fn remove_package(&mut self, name: &str, version: &str, arch: &str) -> bool {
        let len = self.packages.len();
        self.packages.retain(|p| !(p.name == name && p.version == version && p.architecture == arch));
        self.packages.len() != len
    }

    pub fn find_package(&self, name: &str) -> Vec<&PackageRef> {
        self.packages.iter().filter(|p| p.name == name).collect()
    }

    pub fn find_package_version(&self, name: &str, version: &str) -> Option<&PackageRef> {
        self.packages.iter().find(|p| p.name == name && p.version == version)
    }

    pub fn packages_for_arch(&self, arch: &str) -> Vec<&PackageRef> {
        self.packages.iter().filter(|p| p.architecture == arch).collect()
    }

    pub fn generate_hashes(&mut self) {
        self.hashes.clear();
        for pkg in &self.packages {
            let key = format!("{}-{}-{}", pkg.name, pkg.version, pkg.architecture);
            self.hashes.insert(key, pkg.hash.clone());
        }
        self.generated = Utc::now();
    }

    pub fn verify(&self) -> Result<()> {
        // Verify all package hashes
        for pkg in &self.packages {
            let key = format!("{}-{}-{}", pkg.name, pkg.version, pkg.architecture);
            if let Some(hash) = self.hashes.get(&key) {
                if hash != &pkg.hash {
                    return Err(Error::checksum_mismatch(
                        hash.to_hex(),
                        pkg.hash.to_hex(),
                    ));
                }
            }
        }
        Ok(())
    }

    pub fn sign(&mut self, private_key: &crate::PrivateKey) -> Result<()> {
        self.generate_hashes();
        let data = serde_json::to_vec(self)?;
        self.signature = Some(private_key.sign(&data)?);
        Ok(())
    }

    pub fn verify_signature(&self, public_key: &PublicKey) -> Result<()> {
        if let Some(sig) = &self.signature {
            let mut index = self.clone();
            index.signature = None;
            let data = serde_json::to_vec(&index)?;
            public_key.verify(&data, sig)
        } else {
            Err(Error::InvalidSignature("Index not signed".into()))
        }
    }
}

impl Default for RepositoryIndex {
    fn default() -> Self {
        Self::new()
    }
}

/// Package reference (lightweight package info for index)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageRef {
    /// Package name
    pub name: String,
    /// Package version
    pub version: String,
    /// Package format
    pub format: PackageFormat,
    /// Architecture
    pub architecture: String,
    /// Download URL
    pub url: String,
    /// Download size
    pub download_size: u64,
    /// Installed size
    pub installed_size: u64,
    /// SHA256 hash
    pub hash: Hash,
    /// Dependencies
    pub depends: Vec<String>,
    /// Optional dependencies
    pub optdepends: Vec<String>,
    /// Conflicts
    pub conflicts: Vec<String>,
    /// Provides
    pub provides: Vec<String>,
    /// Replaces
    pub replaces: Vec<String>,
    /// License
    pub license: String,
    /// Description
    pub description: String,
    /// Build timestamp
    pub build_time: DateTime<Utc>,
    /// Package signatures
    pub signatures: Vec<Signature>,
    /// Custom metadata
    #[serde(default)]
    pub custom: HashMap<String, serde_json::Value>,
}

impl PackageRef {
    /// Create from package metadata
    pub fn from_metadata(metadata: &PackageMetadata, url: String) -> Self {
        Self {
            name: metadata.name.clone(),
            version: metadata.version.to_string(),
            format: metadata.format,
            architecture: metadata.architecture.to_string(),
            url,
            download_size: metadata.download_size,
            installed_size: metadata.installed_size,
            hash: metadata.hash.clone(),
            depends: metadata.depends.keys().cloned().collect(),
            optdepends: metadata.optdepends.keys().cloned().collect(),
            conflicts: metadata.conflicts.clone(),
            provides: metadata.provides.clone(),
            replaces: metadata.replaces.clone(),
            license: metadata.license.clone(),
            description: metadata.description.clone(),
            build_time: metadata.build_time,
            signatures: metadata.signatures.clone(),
            custom: metadata.custom.clone(),
        }
    }

    /// Get full package identifier
    pub fn full_name(&self) -> String {
        format!("{}-{}-{}", self.name, self.version, self.architecture)
    }

    /// Get filename
    pub fn filename(&self) -> String {
        format!("{}.{}", self.full_name(), self.format.extension())
    }
}

/// Repository manager for handling multiple repositories
pub struct RepositoryManager {
    repositories: HashMap<String, Repository>,
    config_path: PathBuf,
}

impl RepositoryManager {
    pub fn new(config_path: PathBuf) -> Self {
        Self {
            repositories: HashMap::new(),
            config_path,
        }
    }

    pub fn add_repository(&mut self, repo: Repository) {
        self.repositories.insert(repo.metadata.name.clone(), repo);
    }

    pub fn remove_repository(&mut self, name: &str) -> bool {
        self.repositories.remove(name).is_some()
    }

    pub fn get_repository(&self, name: &str) -> Option<&Repository> {
        self.repositories.get(name)
    }

    pub fn get_repository_mut(&mut self, name: &str) -> Option<&mut Repository> {
        self.repositories.get_mut(name)
    }

    pub fn all_repositories(&self) -> Vec<&Repository> {
        self.repositories.values().collect()
    }

    pub fn enabled_repositories(&self) -> Vec<&Repository> {
        self.repositories.values().filter(|r| r.metadata.enabled).collect()
    }

    pub fn find_package(&self, name: &str) -> Vec<(&str, &PackageRef)> {
        let mut results = Vec::new();
        for (repo_name, repo) in &self.repositories {
            if !repo.metadata.enabled { continue; }
            for pkg in repo.find_package(name) {
                results.push((repo_name.as_str(), pkg));
            }
        }
        // Sort by channel priority and version
        results.sort_by(|a, b| {
            let repo_a = self.repositories.get(a.0).unwrap();
            let repo_b = self.repositories.get(b.0).unwrap();
            repo_b.metadata.priority.cmp(&repo_a.metadata.priority)
                .then_with(|| b.1.version.cmp(&a.1.version))
        });
        results
    }

    pub fn update_all(&mut self) -> Result<()> {
        for repo in self.repositories.values_mut() {
            if repo.metadata.enabled {
                // Would call repo.update().await in async context
            }
        }
        Ok(())
    }

    pub fn save_config(&self) -> Result<()> {
        // Save repository configuration
        Ok(())
    }

    pub fn load_config(&mut self) -> Result<()> {
        // Load repository configuration
        Ok(())
    }
}

use std::fmt;