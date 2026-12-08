//! CRI-O Image Manager

use std::path::PathBuf;
use std::collections::HashMap;
use anyhow::{Result, Context};
use tracing::{info, warn, debug};
use oci_distribution::{Client, RegistryOperation};
use oci_spec::image::{ImageManifest, ImageIndex, ImageConfiguration};

/// Image manager for CRI-O
pub struct ImageManager {
    config: crate::config::ImageConfig,
    client: Client,
    local_images: HashMap<String, ImageInfo>,
}

#[derive(Debug, Clone)]
pub struct ImageInfo {
    pub id: String,
    pub repo_tags: Vec<String>,
    pub repo_digests: Vec<String>,
    pub size: u64,
    pub created: u64,
    pub architecture: String,
    pub os: String,
}

impl ImageManager {
    pub fn new(config: &crate::config::ImageConfig) -> Result<Self> {
        let client = Client::new(
            oci_distribution::client::ClientConfig {
                protocol: oci_distribution::client::ClientProtocol::Https,
                ..Default::default()
            },
        );

        Ok(Self {
            config: config.clone(),
            client,
            local_images: HashMap::new(),
        })
    }

    /// Pull an image from a registry
    pub async fn pull_image(&mut self, image: &str, auth: Option<&str>) -> Result<ImageInfo> {
        info!("Pulling image: {}", image);

        // Parse image reference
        let (registry, repository, reference) = self.parse_image_reference(image)?;

        // Build auth if provided
        let auth_config = auth.map(|a| oci_distribution::secrets::RegistryAuth::Basic(
            oci_distribution::secrets::BasicAuth {
                username: "".to_string(),
                password: a.to_string(),
            }
        ));

        // Pull manifest
        let manifest = self.client
            .pull(&registry, &repository, &reference, auth_config.as_ref())
            .await
            .context("Failed to pull image manifest")?;

        // TODO: Pull layers and assemble image

        let image_info = ImageInfo {
            id: format!("sha256:{}", uuid::Uuid::new_v4().simple()),
            repo_tags: vec![image.to_string()],
            repo_digests: vec![format!("{}@sha256:{}", image, uuid::Uuid::new_v4().simple())],
            size: 0, // Would calculate from layers
            created: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
            architecture: "amd64".to_string(),
            os: "linux".to_string(),
        };

        self.local_images.insert(image.to_string(), image_info.clone());

        info!("Image pulled: {}", image);
        Ok(image_info)
    }

    /// List local images
    pub fn list_images(&self) -> Vec<&ImageInfo> {
        self.local_images.values().collect()
    }

    /// Get image by name or ID
    pub fn get_image(&self, name: &str) -> Option<&ImageInfo> {
        self.local_images.get(name)
    }

    /// Remove an image
    pub fn remove_image(&mut self, name: &str) -> Result<()> {
        info!("Removing image: {}", name);
        
        if self.local_images.remove(name).is_none() {
            return Err(anyhow::anyhow!("Image not found: {}", name));
        }

        // TODO: Remove layers from storage

        Ok(())
    }

    /// Get image manifest
    pub async fn get_manifest(&self, image: &str) -> Result<ImageManifest> {
        let (registry, repository, reference) = self.parse_image_reference(image)?;

        let manifest = self.client
            .pull(&registry, &repository, &reference, None)
            .await
            .context("Failed to get image manifest")?;

        Ok(manifest)
    }

    /// Parse image reference into registry, repository, and reference
    fn parse_image_reference(&self, image: &str) -> Result<(String, String, String)> {
        // Handle different formats:
        // - registry/repository:tag
        // - registry/repository@digest
        // - repository:tag (implicit docker.io)
        
        let parts: Vec<&str> = image.split('/').collect();
        
        if parts.len() >= 2 && (parts[0].contains('.') || parts[0].contains(':')) {
            // Has explicit registry
            let registry = parts[0].to_string();
            let rest = parts[1..].join("/");
            
            if let Some(at_idx) = rest.find('@') {
                let repository = rest[..at_idx].to_string();
                let reference = rest[at_idx+1..].to_string();
                Ok((registry, repository, reference))
            } else if let Some(colon_idx) = rest.rfind(':') {
                let repository = rest[..colon_idx].to_string();
                let reference = rest[colon_idx+1..].to_string();
                Ok((registry, repository, reference))
            } else {
                Ok((registry, rest, "latest".to_string()))
            }
        } else {
            // Implicit docker.io
            let rest = image;
            
            if let Some(at_idx) = rest.find('@') {
                let repository = rest[..at_idx].to_string();
                let reference = rest[at_idx+1..].to_string();
                Ok(("docker.io".to_string(), repository, reference))
            } else if let Some(colon_idx) = rest.rfind(':') {
                let repository = rest[..colon_idx].to_string();
                let reference = rest[colon_idx+1..].to_string();
                Ok(("docker.io".to_string(), repository, reference))
            } else {
                Ok(("docker.io".to_string(), rest.to_string(), "latest".to_string()))
            }
        }
    }

    /// Check if image exists locally
    pub fn image_exists(&self, image: &str) -> bool {
        self.local_images.contains_key(image)
    }

    /// Get pause image
    pub fn get_pause_image(&self) -> &str {
        &self.config.pause_image
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_image_reference() {
        let config = crate::config::ImageConfig::default();
        let manager = ImageManager::new(&config).unwrap();

        // Test with explicit registry
        let (registry, repo, reference) = manager.parse_image_reference("docker.io/library/nginx:latest").unwrap();
        assert_eq!(registry, "docker.io");
        assert_eq!(repo, "library/nginx");
        assert_eq!(reference, "latest");

        // Test with implicit registry
        let (registry, repo, reference) = manager.parse_image_reference("nginx:latest").unwrap();
        assert_eq!(registry, "docker.io");
        assert_eq!(repo, "nginx");
        assert_eq!(reference, "latest");

        // Test with digest
        let (registry, repo, reference) = manager.parse_image_reference("docker.io/library/nginx@sha256:abc123").unwrap();
        assert_eq!(registry, "docker.io");
        assert_eq!(repo, "library/nginx");
        assert_eq!(reference, "sha256:abc123");
    }
}