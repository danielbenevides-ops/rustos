//! Repository manager for handling multiple repositories.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::fs;
use portable_core::{Error, Result, Package, PackageMetadata, PackageFormat, Architecture, PackageRef, Hash, HashAlgorithm, Signature, PublicKey, PrivateKey, VerificationPolicy};
use tokio::fs;
use tokio::process::Command;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use crate::{RepositoryIndex, IndexEntry, IndexFormat, RepositoryMetadata, Channel};

/// Repository configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepositoryConfig {
    pub name: String,
    pub description: String,
    pub channel: Channel,
    pub priority: i32,
    pub url: Option<String>,
    pub local_path: Option<PathBuf>,
    pub enabled: bool,
    pub signed: bool,
    pub public_keys: Vec<String>, // Key fingerprints
    pub verification_policy: VerificationPolicy,
}

impl RepositoryConfig {
    pub fn new(name: String, channel: Channel) -> Self {
        Self {
            name,
            description: String::new(),
            channel,
            priority: 0,
            url: None,
            local_path: None,
            enabled: true,
            signed: false,
            public_keys: Vec::new(),
            verification_policy: VerificationPolicy::default(),
        }
    }

    pub fn with_url(mut self, url: String) -> Self {
        self.url = Some(url);
        self
    }

    pub fn with_local_path(mut self, path: PathBuf) -> Self {
        self.local_path = Some(path);
        self
    }

    pub fn with_priority(mut self, priority: i32) -> Self {
        self.priority = priority;
        self
    }

    pub fn with_public_key(mut self, fingerprint: String) -> Self {
        self.public_keys.push(fingerprint);
        self
    }
}

/// Remote repository
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteRepository {
    pub config: RepositoryConfig,
    pub index: RepositoryIndex,
    pub last_sync: Option<DateTime<Utc>>,
    pub last_error: Option<String>,
}

impl RemoteRepository {
    pub fn new(config: RepositoryConfig) -> Self {
        Self {
            config,
            index: RepositoryIndex::new(),
            last_sync: None,
            last_error: None,
        }
    }

    /// Update repository from remote
    pub async fn update(&mut self) -> Result<()> {
        if let Some(url) = &self.config.url {
            self.fetch_index(url).await?;
        }
        self.last_sync = Some(Utc::now());
        Ok(())
    }

    async fn fetch_index(&mut self, url: &str) -> Result<()> {
        // Download index file
        let index_url = format!("{}/index.json", url.trim_end_matches('/'));
        
        let response = reqwest::get(&index_url).await
            .map_err(|e| Error::Network(format!("Failed to fetch index: {}", e)))?;

        if !response.status().is_success() {
            return Err(Error::Network(format!("Index fetch failed: {}", response.status())));
        }

        let data = response.bytes().await
            .map_err(|e| Error::Network(format!("Failed to read index: {}", e)))?;

        // Parse index
        self.index = serde_json::from_slice(&data)
            .map_err(|e| Error::Serialization(e.into()))?;

        // Verify signature if required
        if self.config.signed {
            // Would verify signature here
        }

        Ok(())
    }

    /// Verify repository integrity
    pub fn verify(&self) -> Result<()> {
        self.index.verify(&self.config.verification_policy)
    }

    /// Find package
    pub fn find_package(&self, name: &str) -> Vec<&IndexEntry> {
        self.index.find_packages(name)
    }

    /// Get package by name and version
    pub fn get_package(&self, name: &str, version: &str) -> Option<&IndexEntry> {
        self.index.find_package_version(name, version)
    }
}

/// Repository manager
pub struct RepositoryManager {
    config_path: PathBuf,
    repositories: HashMap<String, RemoteRepository>,
    local_repos: HashMap<String, RepositoryIndex>,
    keyring: Keyring,
}

impl RepositoryManager {
    pub fn new(config_path: PathBuf) -> Self {
        Self {
            config_path,
            repositories: HashMap::new(),
            local_repos: HashMap::new(),
            keyring: Keyring::new(),
        }
    }

    /// Create a new local repository
    pub fn create_repository(&mut self, name: String, channel: Channel) -> &mut RepositoryIndex {
        let index = RepositoryIndex::with_repository(name.clone());
        self.local_repos.insert(name, index);
        self.local_repos.get_mut(&name).unwrap()
    }

    /// Add a remote repository
    pub fn add_repository(&mut self, config: RepositoryConfig) -> Result<()> {
        let name = config.name.clone();
        let repo = RemoteRepository::new(config);
        self.repositories.insert(name, repo);
        Ok(())
    }

    /// Remove a repository
    pub fn remove_repository(&mut self, name: &str) -> bool {
        self.repositories.remove(name).is_some() || self.local_repos.remove(name).is_some()
    }

    /// Get repository by name
    pub fn get_repository(&self, name: &str) -> Option<&RemoteRepository> {
        self.repositories.get(name)
    }

    /// Get mutable repository by name
    pub fn get_repository_mut(&mut self, name: &str) -> Option<&mut RemoteRepository> {
        self.repositories.get_mut(name)
    }

    /// Get local repository by name
    pub fn get_local_repository(&self, name: &str) -> Option<&RepositoryIndex> {
        self.local_repos.get(name)
    }

    /// Get mutable local repository by name
    pub fn get_local_repository_mut(&mut self, name: &str) -> Option<&mut RepositoryIndex> {
        self.local_repos.get_mut(name)
    }

    /// List all repositories
    pub fn list_repositories(&self) -> Vec<&RepositoryConfig> {
        self.repositories.values().map(|r| &r.config).collect()
    }

    /// List enabled repositories
    pub fn list_enabled_repositories(&self) -> Vec<&RemoteRepository> {
        self.repositories.values().filter(|r| r.config.enabled).collect()
    }

    /// Add package to local repository
    pub fn add_package_local(&mut self, repo_name: &str, entry: IndexEntry) -> Result<()> {
        let repo = self.local_repos.get_mut(repo_name)
            .ok_or_else(|| Error::NotFound(format!("Local repository not found: {}", repo_name)))?;
        repo.add_package(entry);
        Ok(())
    }

    /// Remove package from local repository
    pub fn remove_package_local(&mut self, repo_name: &str, name: &str, version: &str, arch: &str) -> Result<bool> {
        let repo = self.local_repos.get_mut(repo_name)
            .ok_or_else(|| Error::NotFound(format!("Local repository not found: {}", repo_name)))?;
        Ok(repo.remove_package(name, version, arch))
    }

    /// Find package across all repositories
    pub fn find_package(&self, name: &str) -> Vec<(String, &IndexEntry)> {
        let mut results = Vec::new();

        // Search remote repositories
        for (repo_name, repo) in &self.repositories {
            if !repo.config.enabled { continue; }
            for entry in repo.find_package(name) {
                results.push((repo_name.clone(), entry));
            }
        }

        // Search local repositories
        for (repo_name, repo) in &self.local_repos {
            for entry in repo.find_packages(name) {
                results.push((repo_name.clone(), entry));
            }
        }

        // Sort by priority and version
        results.sort_by(|a, b| {
            let repo_a = self.repositories.get(a.0).or_else(|| self.local_repos.get(a.0).map(|_| &RepositoryConfig::default()));
            let repo_b = self.repositories.get(b.0).or_else(|| self.local_repos.get(b.0).map(|_| &RepositoryConfig::default()));
            
            let priority_a = repo_a.map(|r| r.priority).unwrap_or(0);
            let priority_b = repo_b.map(|r| r.priority).unwrap_or(0);
            
            priority_b.cmp(&priority_a)
                .then_with(|| b.1.version.cmp(&a.1.version))
        });

        results
    }

    /// Get best package match (highest priority, latest version)
    pub fn get_best_package(&self, name: &str) -> Option<(String, &IndexEntry)> {
        self.find_package(name).into_iter().next()
    }

    /// Update all remote repositories
    pub async fn update_all(&mut self) -> Result<()> {
        for repo in self.repositories.values_mut() {
            if repo.config.enabled {
                if let Err(e) = repo.update().await {
                    repo.last_error = Some(e.to_string());
                } else {
                    repo.last_error = None;
                }
            }
        }
        Ok(())
    }

    /// Save configuration
    pub fn save_config(&self) -> Result<()> {
        let configs: Vec<RepositoryConfig> = self.repositories.values().map(|r| r.config.clone()).collect();
        let data = serde_json::to_vec_pretty(&configs)?;
        fs::write(&self.config_path, data).await?;
        Ok(())
    }

    /// Load configuration
    pub async fn load_config(&mut self) -> Result<()> {
        if !self.config_path.exists() {
            return Ok(());
        }

        let data = fs::read(&self.config_path).await?;
        let configs: Vec<RepositoryConfig> = serde_json::from_slice(&data)?;

        for config in configs {
            let repo = RemoteRepository::new(config);
            self.repositories.insert(repo.config.name.clone(), repo);
        }

        Ok(())
    }

    /// Add public key to keyring
    pub fn add_public_key(&mut self, key: PublicKey) {
        self.keyring.add_key(key);
    }

    /// Get public key by fingerprint
    pub fn get_public_key(&self, fingerprint: &str) -> Option<&PublicKey> {
        self.keyring.get_key(fingerprint)
    }

    /// Sign local repository index
    pub fn sign_local_repository(&mut self, repo_name: &str, private_key: &PrivateKey) -> Result<()> {
        let repo = self.local_repos.get_mut(repo_name)
            .ok_or_else(|| Error::NotFound(format!("Local repository not found: {}", repo_name)))?;
        repo.sign(private_key)
    }

    /// Export repository as signed index file
    pub fn export_repository(&self, repo_name: &str, output_path: &PathBuf) -> Result<()> {
        let repo = self.local_repos.get(repo_name)
            .or_else(|| self.repositories.get(repo_name).map(|r| &r.index))
            .ok_or_else(|| Error::NotFound(format!("Repository not found: {}", repo_name)))?;

        let data = serde_json::to_vec_pretty(repo)?;
        std::fs::write(output_path, data)?;
        Ok(())
    }

    /// Import repository from index file
    pub fn import_repository(&mut self, name: String, index_path: &PathBuf) -> Result<()> {
        let data = std::fs::read(index_path)?;
        let index: RepositoryIndex = serde_json::from_slice(&data)?;
        
        if self.repositories.contains_key(&name) || self.local_repos.contains_key(&name) {
            return Err(Error::AlreadyExists(format!("Repository already exists: {}", name)));
        }

        self.local_repos.insert(name, index);
        Ok(())
    }
}

/// Keyring for managing public keys
pub struct Keyring {
    keys: HashMap<String, PublicKey>,
}

impl Keyring {
    pub fn new() -> Self {
        Self {
            keys: HashMap::new(),
        }
    }

    pub fn add_key(&mut self, key: PublicKey) {
        let fingerprint = key.fingerprint();
        self.keys.insert(fingerprint, key);
    }

    pub fn get_key(&self, fingerprint: &str) -> Option<&PublicKey> {
        self.keys.get(fingerprint)
    }

    pub fn remove_key(&mut self, fingerprint: &str) -> bool {
        self.keys.remove(fingerprint).is_some()
    }

    pub fn list_keys(&self) -> Vec<&PublicKey> {
        self.keys.values().collect()
    }
}

impl Default for Keyring {
    fn default() -> Self {
        Self::new()
    }
}

/// Repository sync status
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncStatus {
    pub repository: String,
    pub last_sync: Option<DateTime<Utc>>,
    pub package_count: usize,
    pub status: SyncState,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SyncState {
    NeverSynced,
    Syncing,
    Success,
    Failed,
}

/// Repository statistics
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepositoryStats {
    pub name: String,
    pub package_count: usize,
    pub total_size: u64,
    pub formats: HashMap<PackageFormat, usize>,
    pub architectures: HashMap<String, usize>,
    pub channels: HashMap<Channel, usize>,
    pub last_updated: Option<DateTime<Utc>>,
}

impl RepositoryStats {
    pub fn from_index(name: String, index: &RepositoryIndex) -> Self {
        let mut formats = HashMap::new();
        let mut architectures = HashMap::new();
        let mut total_size = 0u64;

        for pkg in &index.packages {
            *formats.entry(pkg.format).or_insert(0) += 1;
            *architectures.entry(pkg.architecture.clone()).or_insert(0) += 1;
            total_size += pkg.download_size;
        }

        Self {
            name,
            package_count: index.packages.len(),
            total_size,
            formats,
            architectures,
            channels: HashMap::new(),
            last_updated: Some(index.generated),
        }
    }
}