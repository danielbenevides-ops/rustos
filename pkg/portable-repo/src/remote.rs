//! Remote repository client.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;
use portable_core::{Error, Result, PackageRef, PackageFormat, Architecture, Hash, HashAlgorithm, Signature, PublicKey, VerificationPolicy, Channel};
use tokio::fs;
use reqwest::Client;
use async_trait::async_trait;
use crate::index::{RepositoryIndex, IndexEntry, IndexFile};

/// Remote repository
pub struct RemoteRepository {
    name: String,
    base_url: String,
    channel: Channel,
    priority: i32,
    enabled: bool,
    client: Client,
    cache_dir: PathBuf,
    index: Option<RepositoryIndex>,
    public_keys: Vec<PublicKey>,
    verification_policy: VerificationPolicy,
}

impl RemoteRepository {
    pub fn new(name: String, base_url: String) -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .unwrap();

        Self {
            name,
            base_url,
            channel: Channel::Stable,
            priority: 0,
            enabled: true,
            client,
            cache_dir: dirs::cache_dir()
                .unwrap_or_else(|| PathBuf::from("/tmp"))
                .join("portable/repo/remote"),
            index: None,
            public_keys: Vec::new(),
            verification_policy: VerificationPolicy::default(),
        }
    }

    pub fn with_channel(mut self, channel: Channel) -> Self {
        self.channel = channel;
        self
    }

    pub fn with_priority(mut self, priority: i32) -> Self {
        self.priority = priority;
        self
    }

    pub fn with_cache_dir(mut self, cache_dir: PathBuf) -> Self {
        self.cache_dir = cache_dir;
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

    /// Update repository index
    pub async fn update(&mut self) -> Result<()> {
        // Download index file
        let index_url = format!("{}/index.json", self.base_url.trim_end_matches('/'));
        
        let response = self.client.get(&index_url).send().await
            .map_err(|e| Error::Network(format!("Failed to download index: {}", e)))?;

        if !response.status().is_success() {
            return Err(Error::Repository(format!("HTTP error: {}", response.status())));
        }

        let data = response.bytes().await
            .map_err(|e| Error::Network(format!("Failed to read index: {}", e)))?;

        // Parse index
        let index_file: IndexFile = serde_json::from_slice(&data)
            .map_err(|e| Error::Serialization(e))?;

        // Verify index signature
        if let Some(sig) = &index_file.header.signature {
            if !self.public_keys.is_empty() {
                let mut verified = false;
                for key in &self.public_keys {
                    if key.verify(&data, sig).is_ok() {
                        verified = true;
                        break;
                    }
                }
                if !verified {
                    return Err(Error::SignatureVerification("Index signature verification failed".into()));
                }
            }
        }

        // Convert to repository index
        let mut index = RepositoryIndex::new(self.name.clone());
        for entry in index_file.entries {
            index.add_package(entry.to_package_ref());
        }
        index.metadata = crate::index::IndexMetadata {
            name: self.name.clone(),
            description: String::new(),
            priority: self.priority,
            channel: self.channel.to_string(),
            signed: index_file.header.signature.is_some(),
            signature: index_file.header.signature,
            public_key_fingerprint: None,
            min_client_version: "1.0.0".to_string(),
        };

        // Cache index
        self.cache_index(&index).await?;

        self.index = Some(index);
        Ok(())
    }

    async fn cache_index(&self, index: &RepositoryIndex) -> Result<()> {
        fs::create_dir_all(&self.cache_dir).await?;
        let cache_path = self.cache_dir.join(format!("{}.index.json", self.name));
        let data = serde_json::to_vec_pretty(index)?;
        fs::write(cache_path, data).await?;
        Ok(())
    }

    pub fn find_package(&self, name: &str) -> Vec<&PackageRef> {
        if let Some(index) = &self.index {
            index.find_package(name)
                .into_iter()
                .map(|e| e.to_package_ref())
                .collect()
        } else {
            Vec::new()
        }
    }

    pub fn get_package(&self, name: &str, version: &str, arch: &str) -> Option<&PackageRef> {
        if let Some(index) = &self.index {
            index.get_package(name, version, arch)
                .map(|e| e.to_package_ref())
        } else {
            None
        }
    }

    /// Download a package
    pub async fn download_package(&self, package: &PackageRef, dest: &PathBuf) -> Result<()> {
        let response = self.client.get(&package.url).send().await
            .map_err(|e| Error::Network(format!("Failed to download package: {}", e)))?;

        if !response.status().is_success() {
            return Err(Error::Repository(format!("HTTP error: {}", response.status())));
        }

        let data = response.bytes().await
            .map_err(|e| Error::Network(format!("Failed to read package: {}", e)))?;

        // Verify hash
        let computed = Hash::compute(&data, HashAlgorithm::Blake3);
        if computed != package.hash {
            return Err(Error::checksum_mismatch(package.hash.to_hex(), computed.to_hex()));
        }

        // Write to destination
        fs::write(dest, data).await?;
        Ok(())
    }

    /// Load cached index
    pub async fn load_cache(&mut self) -> Result<()> {
        let cache_path = self.cache_dir.join(format!("{}.index.json", self.name));
        if cache_path.exists() {
            let data = fs::read(cache_path).await?;
            let index = serde_json::from_slice(&data)?;
            self.index = Some(index);
        }
        Ok(())
    }
}

#[async_trait]
trait Repository: Send + Sync {
    fn name(&self) -> &str;
    fn enabled(&self) -> bool;
    fn find_package(&self, name: &str) -> Vec<&PackageRef>;
    fn get_package(&self, name: &str, version: &str, arch: &str) -> Option<&PackageRef>;
    async fn update(&mut self) -> Result<()>;
}