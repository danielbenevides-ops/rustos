//! Repository synchronization.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use portable_core::{Error, Result, PackageRef, Hash, HashAlgorithm};
use tokio::fs;
use tokio::sync::Semaphore;
use crate::{LocalRepository, RemoteRepository};
use crate::index::RepositoryIndex;

/// Repository syncer
pub struct RepositorySyncer {
    max_parallel: usize,
    timeout: std::time::Duration,
    verify_hashes: bool,
    delete_missing: bool,
}

impl RepositorySyncer {
    pub fn new() -> Self {
        Self {
            max_parallel: 4,
            timeout: std::time::Duration::from_secs(300),
            verify_hashes: true,
            delete_missing: false,
        }
    }

    pub fn with_max_parallel(mut self, max: usize) -> Self {
        self.max_parallel = max;
        self
    }

    pub fn with_timeout(mut self, timeout: std::time::Duration) -> Self {
        self.timeout = timeout;
        self
    }

    pub fn with_verify_hashes(mut self, verify: bool) -> Self {
        self.verify_hashes = verify;
        self
    }

    pub fn with_delete_missing(mut self, delete: bool) -> Self {
        self.delete_missing = delete;
        self
    }

    /// Sync remote to local
    pub async fn sync_remote_to_local(
        &self,
        remote: &RemoteRepository,
        local: &mut LocalRepository,
    ) -> Result<SyncResult> {
        let remote_index = remote.index.as_ref()
            .ok_or_else(|| Error::Repository("Remote index not loaded".into()))?;

        let mut result = SyncResult::new();
        let semaphore = Arc::new(Semaphore::new(self.max_parallel));

        // Find packages to add/update
        for remote_entry in remote_index.entries.values() {
            let remote_pkg = remote_entry.to_package_ref();
            
            let local_entry = local.index.get_package(&remote_pkg.name, &remote_pkg.version, &remote_pkg.architecture);
            
            let should_download = match local_entry {
                Some(local_pkg) => {
                    // Check if versions differ
                    local_pkg.hash != remote_pkg.hash
                }
                None => true,
            };

            if should_download {
                let permit = semaphore.clone().acquire_owned().await.unwrap();
                let remote = remote.clone();
                let local_path = local.package_path(&remote_pkg);
                let verify = self.verify_hashes;
                
                tokio::spawn(async move {
                    let _permit = permit;
                    let download_result = tokio::time::timeout(
                        std::time::Duration::from_secs(300),
                        remote.download_package(&remote_pkg, &local_path)
                    ).await;

                    match download_result {
                        Ok(Ok(_)) => {
                            if verify {
                                // Verify hash
                                if let Ok(data) = tokio::fs::read(&local_path).await {
                                    let computed = Hash::compute(&data, HashAlgorithm::Blake3);
                                    if computed != remote_pkg.hash {
                                        eprintln!("Hash mismatch for {}", remote_pkg.name);
                                        return Err(portable_core::Error::checksum_mismatch(
                                            remote_pkg.hash.to_hex(),
                                            computed.to_hex(),
                                        ));
                                    }
                                }
                            }
                            Ok(())
                        }
                        Ok(Err(e)) => Err(e),
                        Err(_) => Err(portable_core::Error::Timeout("Download timeout".into())),
                    }
                });
                
                result.downloaded.push(remote_pkg.name.clone());
            }
        }

        // Handle missing packages if delete_missing
        if self.delete_missing {
            let remote_names: std::collections::HashSet<_> = remote_index.entries.keys().collect();
            
            for local_entry in local.index.entries.values() {
                let key = format!("{}-{}-{}", local_entry.name, local_entry.version, local_entry.architecture);
                if !remote_names.contains(&key) {
                    local.remove_package(&local_entry.name, &local_entry.version, &local_entry.architecture).await?;
                    result.removed.push(local_entry.name.clone());
                }
            }
        }

        // Save local index
        local.save_index().await?;

        Ok(result)
    }

    /// Sync local to remote (push)
    pub async fn sync_local_to_remote(
        &self,
        local: &LocalRepository,
        remote: &mut RemoteRepository,
    ) -> Result<SyncResult> {
        // This would require remote write access
        // For now, just return empty result
        Ok(SyncResult::new())
    }

    /// Mirror repository (download all packages)
    pub async fn mirror(
        &self,
        remote: &RemoteRepository,
        local: &mut LocalRepository,
    ) -> Result<SyncResult> {
        let remote_index = remote.index.as_ref()
            .ok_or_else(|| Error::Repository("Remote index not loaded".into()))?;

        let mut result = SyncResult::new();
        let semaphore = Arc::new(Semaphore::new(self.max_parallel));

        for remote_entry in remote_index.entries.values() {
            let remote_pkg = remote_entry.to_package_ref();
            
            let permit = semaphore.clone().acquire_owned().await.unwrap();
            let remote = remote.clone();
            let local_path = local.package_path(&remote_pkg);
            let verify = self.verify_hashes;
            
            tokio::spawn(async move {
                let _permit = permit;
                if !local_path.exists() {
                    let download_result = tokio::time::timeout(
                        std::time::Duration::from_secs(300),
                        remote.download_package(&remote_pkg, &local_path)
                    ).await;

                    match download_result {
                        Ok(Ok(_)) => {
                            if verify {
                                if let Ok(data) = tokio::fs::read(&local_path).await {
                                    let computed = Hash::compute(&data, HashAlgorithm::Blake3);
                                    if computed != remote_pkg.hash {
                                        eprintln!("Hash mismatch for {}", remote_pkg.name);
                                    }
                                }
                            }
                            Ok(())
                        }
                        Ok(Err(e)) => Err(e),
                        Err(_) => Err(portable_core::Error::Timeout("Download timeout".into())),
                    }
                } else {
                    Ok(())
                }
            });
            
            result.downloaded.push(remote_pkg.name.clone());
        }

        local.save_index().await?;
        Ok(result)
    }
}

/// Sync result
#[derive(Debug, Clone, Default)]
pub struct SyncResult {
    pub downloaded: Vec<String>,
    pub updated: Vec<String>,
    pub removed: Vec<String>,
    pub failed: Vec<(String, String)>,
    pub skipped: Vec<String>,
}

impl SyncResult {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn total_changes(&self) -> usize {
        self.downloaded.len() + self.updated.len() + self.removed.len()
    }

    pub fn is_empty(&self) -> bool {
        self.total_changes() == 0 && self.failed.is_empty()
    }
}

/// Incremental sync state
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SyncState {
    pub last_sync: chrono::DateTime<chrono::Utc>,
    pub remote_hash: String,
    pub local_hashes: HashMap<String, String>,
    pub processed: Vec<String>,
}

impl SyncState {
    pub fn new() -> Self {
        Self {
            last_sync: chrono::Utc::now(),
            remote_hash: String::new(),
            local_hashes: HashMap::new(),
            processed: Vec::new(),
        }
    }

    pub fn save(&self, path: &PathBuf) -> Result<()> {
        let data = serde_json::to_vec_pretty(self)?;
        std::fs::write(path, data)?;
        Ok(())
    }

    pub fn load(path: &PathBuf) -> Result<Self> {
        let data = std::fs::read(path)?;
        serde_json::from_slice(&data)
            .map_err(|e| Error::Serialization(e))
    }
}