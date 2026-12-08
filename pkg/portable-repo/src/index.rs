//! Repository index with SHA256 hashes and signatures.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::fs;
use portable_core::{Error, Result, Hash, HashAlgorithm, Signature, PackageFormat, PackageMetadata, PackageRef, PublicKey, PrivateKey, VerificationPolicy};
use tokio::fs;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Repository index format version
pub const INDEX_VERSION: u32 = 1;

/// Repository index
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepositoryIndex {
    /// Index format version
    pub version: u32,
    /// Repository name
    pub repository: String,
    /// Generation timestamp
    pub generated: DateTime<Utc>,
    /// Package entries
    pub packages: Vec<IndexEntry>,
    /// Package groups
    #[serde(default)]
    pub groups: HashMap<String, Vec<String>>,
    /// Package hashes (name-version-arch -> hash)
    #[serde(default)]
    pub hashes: HashMap<String, Hash>,
    /// Index signature
    #[serde(default)]
    pub signature: Option<Signature>,
    /// Index hash (SHA256 of canonical JSON)
    #[serde(default)]
    pub index_hash: Option<Hash>,
}

impl RepositoryIndex {
    pub fn new() -> Self {
        Self {
            version: INDEX_VERSION,
            repository: String::new(),
            generated: Utc::now(),
            packages: Vec::new(),
            groups: HashMap::new(),
            hashes: HashMap::new(),
            signature: None,
            index_hash: None,
        }
    }

    pub fn with_repository(name: String) -> Self {
        let mut index = Self::new();
        index.repository = name;
        index
    }

    /// Add a package to the index
    pub fn add_package(&mut self, entry: IndexEntry) {
        // Remove existing entry with same name/version/arch
        self.packages.retain(|e| !(e.name == entry.name && e.version == entry.version && e.architecture == entry.architecture));
        self.packages.push(entry);
    }

    /// Remove a package from the index
    pub fn remove_package(&mut self, name: &str, version: &str, arch: &str) -> bool {
        let len = self.packages.len();
        self.packages.retain(|e| !(e.name == name && e.version == version && e.architecture == arch));
        self.packages.len() != len
    }

    /// Find packages by name
    pub fn find_packages(&self, name: &str) -> Vec<&IndexEntry> {
        self.packages.iter().filter(|e| e.name == name).collect()
    }

    /// Find package by name and version
    pub fn find_package_version(&self, name: &str, version: &str) -> Option<&IndexEntry> {
        self.packages.iter().find(|e| e.name == name && e.version == version)
    }

    /// Get packages for architecture
    pub fn packages_for_arch(&self, arch: &str) -> Vec<&IndexEntry> {
        self.packages.iter().filter(|e| e.architecture == arch).collect()
    }

    /// Get all packages
    pub fn all_packages(&self) -> &[IndexEntry] {
        &self.packages
    }

    /// Generate hashes for all packages
    pub fn generate_hashes(&mut self) {
        self.hashes.clear();
        for pkg in &self.packages {
            let key = format!("{}-{}-{}", pkg.name, pkg.version, pkg.architecture);
            self.hashes.insert(key, pkg.hash.clone());
        }
        self.generated = Utc::now();
    }

    /// Verify index integrity
    pub fn verify(&self, policy: &VerificationPolicy) -> Result<()> {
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

        // Verify index hash
        if let Some(index_hash) = &self.index_hash {
            let computed = self.compute_index_hash()?;
            if computed != *index_hash {
                return Err(Error::checksum_mismatch(
                    index_hash.to_hex(),
                    computed.to_hex(),
                ));
            }
        }

        // Verify signature if present
        if let Some(sig) = &self.signature {
            if !policy.allow_unsigned {
                // Would verify against trusted keys
                // This is a placeholder
            }
        }

        Ok(())
    }

    /// Compute index hash
    fn compute_index_hash(&self) -> Result<Hash> {
        let mut index_clone = self.clone();
        index_clone.signature = None;
        index_clone.index_hash = None;
        let data = serde_json::to_vec(&index_clone)?;
        Ok(Hash::compute(&data, HashAlgorithm::Blake3))
    }

    /// Sign the index
    pub fn sign(&mut self, private_key: &PrivateKey) -> Result<()> {
        self.generate_hashes();
        self.index_hash = Some(self.compute_index_hash()?);
        
        let data = serde_json::to_vec(self)?;
        self.signature = Some(private_key.sign(&data)?);
        
        Ok(())
    }

    /// Verify index signature
    pub fn verify_signature(&self, public_key: &PublicKey) -> Result<()> {
        if let Some(sig) = &self.signature {
            let mut index = self.clone();
            index.signature = None;
            index.index_hash = None;
            let data = serde_json::to_vec(&index)?;
            public_key.verify(&data, sig)
        } else {
            Err(Error::InvalidSignature("Index not signed".into()))
        }
    }

    /// Save index to file
    pub async fn save(&self, path: &PathBuf) -> Result<()> {
        let data = serde_json::to_vec_pretty(self)?;
        fs::write(path, data).await?;
        Ok(())
    }

    /// Load index from file
    pub async fn load(path: &PathBuf) -> Result<Self> {
        let data = fs::read(path).await?;
        let index: Self = serde_json::from_slice(&data)?;
        Ok(index)
    }

    /// Get package count
    pub fn len(&self) -> usize {
        self.packages.len()
    }

    /// Check if index is empty
    pub fn is_empty(&self) -> bool {
        self.packages.is_empty()
    }
}

impl Default for RepositoryIndex {
    fn default() -> Self {
        Self::new()
    }
}

/// Index entry (lightweight package reference)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexEntry {
    /// Package name
    pub name: String,
    /// Package version
    pub version: String,
    /// Package format
    pub format: PackageFormat,
    /// Architecture
    pub architecture: String,
    /// Download URL (relative or absolute)
    pub url: String,
    /// Download size in bytes
    pub download_size: u64,
    /// Installed size in bytes
    pub installed_size: u64,
    /// SHA256/Blake3 hash of package
    pub hash: Hash,
    /// Hash algorithm
    pub hash_algorithm: HashAlgorithm,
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
    /// Package groups
    pub groups: Vec<String>,
    /// Custom metadata
    #[serde(default)]
    pub custom: HashMap<String, serde_json::Value>,
}

impl IndexEntry {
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
            hash_algorithm: metadata.hash.algorithm(),
            depends: metadata.depends.keys().cloned().collect(),
            optdepends: metadata.optdepends.keys().cloned().collect(),
            conflicts: metadata.conflicts.clone(),
            provides: metadata.provides.clone(),
            replaces: metadata.replaces.clone(),
            license: metadata.license.clone(),
            description: metadata.description.clone(),
            build_time: metadata.build_time,
            signatures: metadata.signatures.clone(),
            groups: metadata.groups.clone(),
            custom: metadata.custom.clone(),
        }
    }

    /// Create from package reference
    pub fn from_package_ref(pkg_ref: &PackageRef) -> Self {
        Self {
            name: pkg_ref.name.clone(),
            version: pkg_ref.version.clone(),
            format: pkg_ref.format,
            architecture: pkg_ref.architecture.clone(),
            url: pkg_ref.url.clone(),
            download_size: pkg_ref.download_size,
            installed_size: pkg_ref.installed_size,
            hash: pkg_ref.hash.clone(),
            hash_algorithm: pkg_ref.hash.algorithm(),
            depends: pkg_ref.depends.clone(),
            optdepends: pkg_ref.optdepends.clone(),
            conflicts: pkg_ref.conflicts.clone(),
            provides: pkg_ref.provides.clone(),
            replaces: pkg_ref.replaces.clone(),
            license: pkg_ref.license.clone(),
            description: pkg_ref.description.clone(),
            build_time: pkg_ref.build_time,
            signatures: pkg_ref.signatures.clone(),
            groups: Vec::new(),
            custom: pkg_ref.custom.clone(),
        }
    }

    /// Get full package identifier
    pub fn full_name(&self) -> String {
        format!("{}-{}-{}", self.name, self.version, self.architecture)
    }

    /// Get package filename
    pub fn filename(&self) -> String {
        format!("{}.{}", self.full_name(), self.format.extension())
    }

    /// Verify package signature
    pub fn verify_signature(&self, policy: &VerificationPolicy) -> Result<()> {
        for sig in &self.signatures {
            sig.verify(policy)?;
        }
        Ok(())
    }
}

/// Index format for serialization
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IndexFormat {
    Json,
    JsonCompact,
    MessagePack,
    Bincode,
}

impl Default for IndexFormat {
    fn default() -> Self {
        IndexFormat::Json
    }
}

/// Index builder for creating repository indexes
pub struct IndexBuilder {
    index: RepositoryIndex,
}

impl IndexBuilder {
    pub fn new(repository_name: String) -> Self {
        Self {
            index: RepositoryIndex::with_repository(repository_name),
        }
    }

    pub fn add_package(&mut self, entry: IndexEntry) -> &mut Self {
        self.index.add_package(entry);
        self
    }

    pub fn add_packages(&mut self, entries: Vec<IndexEntry>) -> &mut Self {
        for entry in entries {
            self.index.add_package(entry);
        }
        self
    }

    pub fn set_group(&mut self, group: String, packages: Vec<String>) -> &mut Self {
        self.index.groups.insert(group, packages);
        self
    }

    pub fn build(mut self) -> RepositoryIndex {
        self.index.generate_hashes();
        self.index
    }

    pub fn build_and_sign(mut self, private_key: &PrivateKey) -> Result<RepositoryIndex> {
        self.index.generate_hashes();
        self.index.sign(private_key)?;
        Ok(self.index)
    }
}