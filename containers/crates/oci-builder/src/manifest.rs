//! OCI Manifest Management

use std::path::PathBuf;
use anyhow::{Result, Context};
use tracing::{info, debug};
use serde::{Deserialize, Serialize};
use sha2::{Sha256, Digest};
use oci_spec::image::{ImageManifest, ImageIndex, ImageConfiguration, Descriptor, Platform};

/// Manifest manager for OCI images
pub struct ManifestManager {
    work_dir: PathBuf,
}

impl ManifestManager {
    pub fn new(work_dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&work_dir)
            .context("Failed to create manifest work directory")?;

        Ok(Self { work_dir })
    }

    /// Create image configuration
    pub fn create_config(
        &self,
        architecture: &str,
        os: &str,
        rootfs_diff_ids: Vec<String>,
        env: Vec<String>,
        entrypoint: Vec<String>,
        cmd: Vec<String>,
        working_dir: String,
        user: String,
        created: Option<String>,
    ) -> Result<ConfigInfo> {
        info!("Creating image configuration");

        let created = created.unwrap_or_else(|| {
            chrono::Utc::now().to_rfc3339()
        });

        let config = ImageConfiguration {
            created: Some(created.parse().unwrap()),
            architecture: architecture.to_string(),
            os: os.to_string(),
            config: oci_spec::image::ImageConfigurationConfig {
                env: Some(env),
                entrypoint: Some(entrypoint),
                cmd: Some(cmd),
                working_dir: Some(working_dir),
                user: Some(user),
                ..Default::default()
            },
            rootfs: oci_spec::image::RootFS {
                type_: "layers".to_string(),
                diff_ids: rootfs_diff_ids,
            },
            history: vec![
                oci_spec::image::History {
                    created: Some(chrono::DateTime::parse_from_rfc3339(&created).unwrap()),
                    created_by: Some("rustos-oci-builder".to_string()),
                    comment: Some("Created by rustos OCI builder".to_string()),
                    ..Default::default()
                }
            ],
            ..Default::default()
        };

        // Serialize to JSON
        let config_json = serde_json::to_vec_pretty(&config)
            .context("Failed to serialize image config")?;

        // Calculate digest
        let mut hasher = Sha256::new();
        hasher.update(&config_json);
        let digest = format!("sha256:{:x}", hasher.finalize());
        
        let size = config_json.len() as u64;

        // Write config to file
        let config_path = self.work_dir.join(&digest[7..]);
        std::fs::write(&config_path, &config_json)
            .context("Failed to write image config")?;

        debug!("Created image config: {} (size: {})", digest, size);

        Ok(ConfigInfo {
            digest,
            size,
            path: config_path,
            media_type: "application/vnd.oci.image.config.v1+json".to_string(),
            config,
        })
    }

    /// Create image manifest
    pub fn create_manifest(
        &self,
        config: &ConfigInfo,
        layers: Vec<LayerRef>,
        annotations: Option<std::collections::HashMap<String, String>>,
    ) -> Result<ManifestInfo> {
        info!("Creating image manifest");

        let mut manifest = ImageManifest {
            schema_version: 2,
            media_type: Some("application/vnd.oci.image.manifest.v1+json".to_string()),
            config: Descriptor {
                media_type: config.media_type.clone(),
                size: config.size,
                digest: config.digest.clone(),
                ..Default::default()
            },
            layers: layers.into_iter().map(|l| l.into()).collect(),
            ..Default::default()
        };

        if let Some(annotations) = annotations {
            manifest.annotations = Some(annotations);
        }

        // Serialize to JSON
        let manifest_json = serde_json::to_vec_pretty(&manifest)
            .context("Failed to serialize manifest")?;

        // Calculate digest
        let mut hasher = Sha256::new();
        hasher.update(&manifest_json);
        let digest = format!("sha256:{:x}", hasher.finalize());
        
        let size = manifest_json.len() as u64;

        // Write manifest to file
        let manifest_path = self.work_dir.join("manifest.json");
        std::fs::write(&manifest_path, &manifest_json)
            .context("Failed to write manifest")?;

        debug!("Created image manifest: {} (size: {})", digest, size);

        Ok(ManifestInfo {
            digest,
            size,
            path: manifest_path,
            media_type: "application/vnd.oci.image.manifest.v1+json".to_string(),
            manifest,
        })
    }

    /// Create image index (multi-platform)
    pub fn create_index(
        &self,
        manifests: Vec<ManifestRef>,
    ) -> Result<IndexInfo> {
        info!("Creating image index");

        let index = ImageIndex {
            schema_version: 2,
            media_type: Some("application/vnd.oci.image.index.v1+json".to_string()),
            manifests: manifests.into_iter().map(|m| m.into()).collect(),
            ..Default::default()
        };

        // Serialize to JSON
        let index_json = serde_json::to_vec_pretty(&index)
            .context("Failed to serialize index")?;

        // Calculate digest
        let mut hasher = Sha256::new();
        hasher.update(&index_json);
        let digest = format!("sha256:{:x}", hasher.finalize());
        
        let size = index_json.len() as u64;

        // Write index to file
        let index_path = self.work_dir.join("index.json");
        std::fs::write(&index_path, &index_json)
            .context("Failed to write index")?;

        // Create oci-layout
        let layout = serde_json::json!({
            "imageLayoutVersion": "1.0.0"
        });
        let layout_path = self.work_dir.join("oci-layout");
        std::fs::write(&layout_path, serde_json::to_vec_pretty(&layout)?)
            .context("Failed to write oci-layout")?;

        debug!("Created image index: {} (size: {})", digest, size);

        Ok(IndexInfo {
            digest,
            size,
            path: index_path,
            media_type: "application/vnd.oci.image.index.v1+json".to_string(),
            index,
        })
    }
}

/// Configuration information
#[derive(Debug, Clone)]
pub struct ConfigInfo {
    pub digest: String,
    pub size: u64,
    pub path: PathBuf,
    pub media_type: String,
    pub config: ImageConfiguration,
}

/// Manifest information
#[derive(Debug, Clone)]
pub struct ManifestInfo {
    pub digest: String,
    pub size: u64,
    pub path: PathBuf,
    pub media_type: String,
    pub manifest: ImageManifest,
}

/// Index information
#[derive(Debug, Clone)]
pub struct IndexInfo {
    pub digest: String,
    pub size: u64,
    pub path: PathBuf,
    pub media_type: String,
    pub index: ImageIndex,
}

/// Layer reference for manifest
#[derive(Debug, Clone)]
pub struct LayerRef {
    pub digest: String,
    pub size: u64,
    pub media_type: String,
    pub annotations: Option<std::collections::HashMap<String, String>>,
}

impl From<LayerRef> for Descriptor {
    fn from(layer: LayerRef) -> Self {
        Descriptor {
            media_type: layer.media_type,
            size: layer.size,
            digest: layer.digest,
            annotations: layer.annotations,
            ..Default::default()
        }
    }
}

/// Manifest reference for index
#[derive(Debug, Clone)]
pub struct ManifestRef {
    pub digest: String,
    pub size: u64,
    pub media_type: String,
    pub platform: Option<Platform>,
    pub annotations: Option<std::collections::HashMap<String, String>>,
}

impl From<ManifestRef> for Descriptor {
    fn from(manifest: ManifestRef) -> Self {
        Descriptor {
            media_type: manifest.media_type,
            size: manifest.size,
            digest: manifest.digest,
            platform: manifest.platform,
            annotations: manifest.annotations,
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_create_config() {
        let temp_dir = TempDir::new().unwrap();
        let work_dir = temp_dir.path().join("work");
        
        let manager = ManifestManager::new(work_dir).unwrap();
        let config = manager.create_config(
            "amd64",
            "linux",
            vec!["sha256:abc123".to_string()],
            vec!["PATH=/usr/bin".to_string()],
            vec!["/bin/sh".to_string()],
            vec!["-l".to_string()],
            "/".to_string(),
            "root".to_string(),
            None,
        ).unwrap();

        assert!(config.digest.starts_with("sha256:"));
        assert_eq!(config.config.architecture, "amd64");
        assert_eq!(config.config.os, "linux");
    }
}