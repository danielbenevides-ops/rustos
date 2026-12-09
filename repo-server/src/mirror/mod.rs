use crate::config::{MirrorConfig, MirrorEntry};
use crate::error::{RepoError, Result};
use crate::repository::Repository;
use reqwest::Client;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;
use tokio::time::{interval, Duration};
use tracing::{info, warn, error};

pub struct MirrorManager {
    pub config: MirrorConfig,
    client: Client,
    repository: Arc<Repository>,
    running: Arc<RwLock<bool>>,
}

impl MirrorManager {
    pub fn new(config: MirrorConfig, repository: Arc<Repository>) -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(300))
            .build()
            .expect("Failed to create HTTP client");
        
        Self {
            config,
            client,
            repository,
            running: Arc::new(RwLock::new(false)),
        }
    }

    pub async fn start(&self) -> Result<()> {
        if !self.config.enabled {
            info!("Mirror sync is disabled");
            return Ok(());
        }

        *self.running.write().await = true;
        
        let mut interval = interval(Duration::from_secs(self.config.sync_interval));
        
        while *self.running.read().await {
            interval.tick().await;
            
            if let Err(e) = self.sync_all().await {
                error!("Mirror sync failed: {}", e);
            }
        }
        
        Ok(())
    }

    pub async fn stop(&self) {
        *self.running.write().await = false;
    }

    pub async fn sync_all(&self) -> Result<()> {
        let mut mirrors = self.config.mirrors.clone();
        mirrors.sort_by_key(|m| m.priority);
        
        for mirror in mirrors {
            info!("Syncing from mirror: {} ({})", mirror.name, mirror.url);
            
            match self.sync_mirror(&mirror).await {
                Ok(_) => {
                    info!("Successfully synced from {}", mirror.name);
                    break;
                }
                Err(e) => {
                    warn!("Failed to sync from {}: {}", mirror.name, e);
                    continue;
                }
            }
        }
        
        Ok(())
    }

    async fn sync_mirror(&self, mirror: &MirrorEntry) -> Result<()> {
        match mirror.protocol.as_str() {
            "https" | "http" => self.sync_http(mirror).await,
            "rsync" => self.sync_rsync(mirror).await,
            _ => Err(RepoError::MirrorSync(format!("Unsupported protocol: {}", mirror.protocol))),
        }
    }

    async fn sync_http(&self, mirror: &MirrorEntry) -> Result<()> {
        let base_url = mirror.url.trim_end_matches('/');
        
        for arch in &self.repository.architectures {
            for comp in &self.repository.components {
                let index_url = format!("{}/{}/{}/repodata.json.zst", base_url, arch, comp);
                
                let response = self.client.get(&index_url).send().await?;
                
                if !response.status().is_success() {
                    continue;
                }
                
                let data = response.bytes().await?;
                let decompressed = zstd::decode_all(&data[..])?;
                let remote_index: crate::repository::RepositoryIndex = serde_json::from_slice(&decompressed)?;
                
                let local_index = self.repository.load_index(arch, comp).await.unwrap_or_default();
                
                for (name, packages) in remote_index.packages {
                    for remote_pkg in packages {
                        let needs_download = local_index.packages.get(&name)
                            .map(|local| local.iter().all(|p| p.version != remote_pkg.version || p.checksum != remote_pkg.checksum))
                            .unwrap_or(true);
                        
                        if needs_download {
                            self.download_package(&base_url, &remote_pkg, arch, comp).await?;
                        }
                    }
                }
            }
        }
        
        Ok(())
    }

    async fn download_package(&self, base_url: &str, pkg: &crate::repository::Package, arch: &str, comp: &str) -> Result<()> {
        let filename = format!("{}-{}-{}.xbps", pkg.name, pkg.version, arch);
        let url = format!("{}/{}/{}/{}", base_url, arch, comp, filename);
        
        let response = self.client.get(&url).send().await?;
        
        if !response.status().is_success() {
            return Err(RepoError::MirrorSync(format!("Failed to download {}: {}", filename, response.status())));
        }
        
        let data = response.bytes().await?;
        let dest_dir = self.repository.root_path.join(arch).join(comp);
        tokio::fs::create_dir_all(&dest_dir).await?;
        
        let dest_path = dest_dir.join(&filename);
        tokio::fs::write(&dest_path, data).await?;
        
        Ok(())
    }

    async fn sync_rsync(&self, mirror: &MirrorEntry) -> Result<()> {
        let output = tokio::process::Command::new("rsync")
            .args([
                "-avz",
                "--progress",
                "--bwlimit=100000",
                &mirror.url,
                self.repository.root_path.to_str().unwrap(),
            ])
            .output()
            .await?;
        
        if !output.status.success() {
            return Err(RepoError::MirrorSync(
                String::from_utf8_lossy(&output.stderr).to_string()
            ));
        }
        
        for arch in &self.repository.architectures {
            for comp in &self.repository.components {
                self.repository.update_index(arch, comp).await?;
            }
        }
        
        Ok(())
    }

    pub async fn trigger_sync(&self) -> Result<()> {
        self.sync_all().await
    }
}

impl Default for crate::repository::RepositoryIndex {
    fn default() -> Self {
        Self {
            packages: std::collections::HashMap::new(),
            last_updated: chrono::Utc::now(),
            version: "1.0".to_string(),
            architecture: "x86_64".to_string(),
            component: "base".to_string(),
        }
    }
}