//! Mirror management for repository synchronization.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::fs;
use portable_core::{Error, Result, Hash, HashAlgorithm};
use tokio::fs;
use tokio::process::Command;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use crate::{RepositoryIndex, RepositoryConfig, RemoteRepository};

/// Mirror configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MirrorConfig {
    pub name: String,
    pub source_url: String,
    pub local_path: PathBuf,
    pub enabled: bool,
    pub sync_interval: u64, // seconds
    pub max_bandwidth: Option<u64>, // bytes/sec
    pub include_patterns: Vec<String>,
    pub exclude_patterns: Vec<String>,
    pub verify_signatures: bool,
    pub prune_old: bool,
    pub prune_keep_versions: usize,
}

impl MirrorConfig {
    pub fn new(name: String, source_url: String, local_path: PathBuf) -> Self {
        Self {
            name,
            source_url,
            local_path,
            enabled: true,
            sync_interval: 3600, // 1 hour
            max_bandwidth: None,
            include_patterns: vec!["*".to_string()],
            exclude_patterns: vec![],
            verify_signatures: true,
            prune_old: false,
            prune_keep_versions: 3,
        }
    }
}

/// Mirror status
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MirrorStatus {
    pub name: String,
    pub last_sync: Option<DateTime<Utc>>,
    pub next_sync: Option<DateTime<Utc>>,
    pub status: MirrorState,
    pub packages_synced: usize,
    pub bytes_synced: u64,
    pub error: Option<String>,
    pub progress: Option<SyncProgress>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MirrorState {
    Idle,
    Syncing,
    Success,
    Failed,
    Disabled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncProgress {
    pub current_package: String,
    pub packages_total: usize,
    pub packages_done: usize,
    pub bytes_total: u64,
    pub bytes_done: u64,
    pub started_at: DateTime<Utc>,
}

/// Mirror manager
pub struct MirrorManager {
    mirrors: HashMap<String, MirrorConfig>,
    statuses: HashMap<String, MirrorStatus>,
    sync_handles: HashMap<String, tokio::task::JoinHandle<()>>,
}

impl MirrorManager {
    pub fn new() -> Self {
        Self {
            mirrors: HashMap::new(),
            statuses: HashMap::new(),
            sync_handles: HashMap::new(),
        }
    }

    /// Add a mirror
    pub fn add_mirror(&mut self, config: MirrorConfig) {
        let name = config.name.clone();
        self.statuses.insert(name.clone(), MirrorStatus {
            name: name.clone(),
            last_sync: None,
            next_sync: None,
            status: MirrorState::Idle,
            packages_synced: 0,
            bytes_synced: 0,
            error: None,
            progress: None,
        });
        self.mirrors.insert(name, config);
    }

    /// Remove a mirror
    pub fn remove_mirror(&mut self, name: &str) -> bool {
        self.mirrors.remove(name).is_some()
    }

    /// Get mirror config
    pub fn get_mirror(&self, name: &str) -> Option<&MirrorConfig> {
        self.mirrors.get(name)
    }

    /// Get mirror status
    pub fn get_status(&self, name: &str) -> Option<&MirrorStatus> {
        self.statuses.get(name)
    }

    /// List all mirrors
    pub fn list_mirrors(&self) -> Vec<&MirrorConfig> {
        self.mirrors.values().collect()
    }

    /// List enabled mirrors
    pub fn list_enabled_mirrors(&self) -> Vec<&MirrorConfig> {
        self.mirrors.values().filter(|m| m.enabled).collect()
    }

    /// Sync a mirror
    pub async fn sync_mirror(&mut self, name: &str) -> Result<()> {
        let config = self.mirrors.get(name)
            .ok_or_else(|| Error::NotFound(format!("Mirror not found: {}", name)))?
            .clone();

        let mut status = self.statuses.get_mut(name)
            .ok_or_else(|| Error::Internal("Status not found".into()))?;

        status.status = MirrorState::Syncing;
        status.error = None;
        status.progress = Some(SyncProgress {
            current_package: String::new(),
            packages_total: 0,
            packages_done: 0,
            bytes_total: 0,
            bytes_done: 0,
            started_at: Utc::now(),
        });

        // Perform sync
        let result = self.perform_sync(&config).await;

        match result {
            Ok((packages, bytes)) => {
                status.status = MirrorState::Success;
                status.last_sync = Some(Utc::now());
                status.packages_synced = packages;
                status.bytes_synced = bytes;
                status.progress = None;
            }
            Err(e) => {
                status.status = MirrorState::Failed;
                status.error = Some(e.to_string());
                status.progress = None;
                return Err(e);
            }
        }

        Ok(())
    }

    /// Perform the actual sync
    async fn perform_sync(&self, config: &MirrorConfig) -> Result<(usize, u64)> {
        // Create local directory
        fs::create_dir_all(&config.local_path).await?;

        // Fetch remote index
        let index_url = format!("{}/index.json", config.source_url.trim_end_matches('/'));
        
        let response = reqwest::get(&index_url).await
            .map_err(|e| Error::Network(format!("Failed to fetch index: {}", e)))?;

        if !response.status().is_success() {
            return Err(Error::Network(format!("Index fetch failed: {}", response.status())));
        }

        let index_data = response.bytes().await
            .map_err(|e| Error::Network(format!("Failed to read index: {}", e)))?;

        let remote_index: RepositoryIndex = serde_json::from_slice(&index_data)
            .map_err(|e| Error::Serialization(e.into()))?;

        // Load local index if exists
        let local_index_path = config.local_path.join("index.json");
        let local_index = if local_index_path.exists() {
            let data = fs::read(&local_index_path).await?;
            Some(serde_json::from_slice::<RepositoryIndex>(&data)?)
        } else {
            None
        };

        // Determine packages to download
        let mut packages_to_download = Vec::new();
        let mut total_bytes = 0u64;

        for entry in &remote_index.packages {
            // Check include/exclude patterns
            if !self.matches_patterns(&entry.name, &config.include_patterns, &config.exclude_patterns) {
                continue;
            }

            // Check if already have this version
            let has_package = local_index.as_ref()
                .map(|idx| idx.packages.iter().any(|e| 
                    e.name == entry.name && e.version == entry.version && e.architecture == entry.architecture
                ))
                .unwrap_or(false);

            if !has_package {
                packages_to_download.push(entry);
                total_bytes += entry.download_size;
            }
        }

        // Download packages
        let mut downloaded = 0;
        let mut downloaded_bytes = 0u64;

        for entry in packages_to_download {
            let package_url = format!("{}/{}", config.source_url.trim_end_matches('/'), entry.url);
            let dest_path = config.local_path.join("packages").join(&entry.filename);
            
            fs::create_dir_all(dest_path.parent().unwrap()).await?;

            // Download with progress
            let response = reqwest::get(&package_url).await
                .map_err(|e| Error::Network(format!("Failed to download {}: {}", entry.filename, e)))?;

            if !response.status().is_success() {
                return Err(Error::Network(format!("Download failed for {}: {}", entry.filename, response.status())));
            }

            let content = response.bytes().await
                .map_err(|e| Error::Network(format!("Failed to read package: {}", e)))?;

            // Verify hash
            let computed_hash = Hash::compute(&content, entry.hash_algorithm);
            if computed_hash != entry.hash {
                return Err(Error::checksum_mismatch(
                    entry.hash.to_hex(),
                    computed_hash.to_hex(),
                ));
            }

            fs::write(&dest_path, &content).await?;
            downloaded += 1;
            downloaded_bytes += content.len() as u64;
        }

        // Save updated index
        fs::write(&local_index_path, index_data).await?;

        // Prune old versions if enabled
        if config.prune_old {
            self.prune_old_packages(config, &remote_index).await?;
        }

        Ok((downloaded, downloaded_bytes))
    }

    fn matches_patterns(&self, name: &str, include: &[String], exclude: &[String]) -> bool {
        // Check exclude patterns first
        for pattern in exclude {
            if Self::match_pattern(name, pattern) {
                return false;
            }
        }

        // Check include patterns
        for pattern in include {
            if Self::match_pattern(name, pattern) {
                return true;
            }
        }

        false
    }

    fn match_pattern(name: &str, pattern: &str) -> bool {
        if pattern == "*" {
            return true;
        }
        // Simple glob matching
        if pattern.ends_with('*') {
            let prefix = &pattern[..pattern.len()-1];
            return name.starts_with(prefix);
        }
        if pattern.starts_with('*') {
            let suffix = &pattern[1..];
            return name.ends_with(suffix);
        }
        name == pattern
    }

    async fn prune_old_packages(&self, config: &MirrorConfig, index: &RepositoryIndex) -> Result<()> {
        // Group packages by name
        let mut by_name: HashMap<String, Vec<&crate::IndexEntry>> = HashMap::new();
        for entry in &index.packages {
            by_name.entry(entry.name.clone()).or_default().push(entry);
        }

        for (name, mut entries) in by_name {
            // Sort by version (newest first)
            entries.sort_by(|a, b| b.version.cmp(&a.version));

            // Keep only the latest N versions
            if entries.len() > config.prune_keep_versions {
                for entry in entries.iter().skip(config.prune_keep_versions) {
                    let pkg_path = config.local_path.join("packages").join(&entry.filename);
                    if pkg_path.exists() {
                        fs::remove_file(pkg_path).await?;
                    }
                }
            }
        }

        Ok(())
    }

    /// Start automatic sync for all enabled mirrors
    pub fn start_auto_sync(&mut self) {
        for (name, config) in &self.mirrors {
            if config.enabled {
                let name = name.clone();
                let interval = config.sync_interval;
                
                // This would start a background task
                // For now, just mark as available
            }
        }
    }

    /// Stop all auto sync tasks
    pub fn stop_auto_sync(&mut self) {
        for handle in self.sync_handles.values() {
            handle.abort();
        }
        self.sync_handles.clear();
    }

    /// Get sync statistics
    pub fn get_stats(&self) -> MirrorStats {
        let mut total_mirrors = 0;
        let mut enabled_mirrors = 0;
        let mut synced_mirrors = 0;
        let mut failed_mirrors = 0;
        let mut total_packages = 0;
        let mut total_bytes = 0u64;

        for status in self.statuses.values() {
            total_mirrors += 1;
            if let Some(config) = self.mirrors.get(&status.name) {
                if config.enabled {
                    enabled_mirrors += 1;
                }
            }
            match status.status {
                MirrorState::Success => synced_mirrors += 1,
                MirrorState::Failed => failed_mirrors += 1,
                _ => {}
            }
            total_packages += status.packages_synced;
            total_bytes += status.bytes_synced;
        }

        MirrorStats {
            total_mirrors,
            enabled_mirrors,
            synced_mirrors,
            failed_mirrors,
            total_packages_synced: total_packages,
            total_bytes_synced: total_bytes,
        }
    }
}

/// Mirror statistics
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MirrorStats {
    pub total_mirrors: usize,
    pub enabled_mirrors: usize,
    pub synced_mirrors: usize,
    pub failed_mirrors: usize,
    pub total_packages_synced: usize,
    pub total_bytes_synced: u64,
}

impl Default for MirrorManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Mirror client for downloading packages from mirrors
pub struct MirrorClient {
    mirrors: Vec<MirrorConfig>,
    current_mirror: usize,
}

impl MirrorClient {
    pub fn new(mirrors: Vec<MirrorConfig>) -> Self {
        Self {
            mirrors,
            current_mirror: 0,
        }
    }

    /// Download a package trying mirrors in order
    pub async fn download_package(&mut self, filename: &str, expected_hash: &Hash) -> Result<Vec<u8>> {
        for (i, mirror) in self.mirrors.iter().enumerate() {
            if !mirror.enabled {
                continue;
            }

            let url = format!("{}/packages/{}", mirror.source_url.trim_end_matches('/'), filename);
            
            match self.try_download(&url, expected_hash).await {
                Ok(data) => {
                    self.current_mirror = i;
                    return Ok(data);
                }
                Err(e) => {
                    eprintln!("Mirror {} failed: {}", mirror.name, e);
                    continue;
                }
            }
        }

        Err(Error::Network("All mirrors failed".into()))
    }

    async fn try_download(&self, url: &str, expected_hash: &Hash) -> Result<Vec<u8>> {
        let response = reqwest::get(url).await
            .map_err(|e| Error::Network(format!("Download failed: {}", e)))?;

        if !response.status().is_success() {
            return Err(Error::Network(format!("HTTP error: {}", response.status())));
        }

        let data = response.bytes().await
            .map_err(|e| Error::Network(format!("Read failed: {}", e)))?;

        let computed = Hash::compute(&data, expected_hash.algorithm());
        if computed != *expected_hash {
            return Err(Error::checksum_mismatch(
                expected_hash.to_hex(),
                computed.to_hex(),
            ));
        }

        Ok(data.to_vec())
    }

    /// Get current mirror
    pub fn current_mirror(&self) -> Option<&MirrorConfig> {
        self.mirrors.get(self.current_mirror)
    }

    /// Rotate to next mirror
    pub fn rotate_mirror(&mut self) {
        self.current_mirror = (self.current_mirror + 1) % self.mirrors.len();
    }
}