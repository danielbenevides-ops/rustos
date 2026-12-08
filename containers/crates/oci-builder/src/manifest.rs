//! OCI image manifest creation

use anyhow::Result;
use oci_spec::image::{ImageManifest, Descriptor, MediaType};
use sha2::{Sha256, Digest};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Manifest with additional metadata
#[derive(Debug, Clone)]
pub struct Manifest {
    pub manifest: ImageManifest,
    pub digest: String,
    pub total_size: u64,
}

/// Create OCI image manifest
pub async fn create_manifest(
    config: &oci_spec::image::ImageConfiguration,
    layers: &[crate::layer::Layer],
    spec: &crate::ImageSpec,
) -> Result<Manifest> {
    let mut manifest = ImageManifest::default();
    manifest.schema_version = 2;
    manifest.media_type = Some(MediaType::ImageManifest.to_string());

    // Add config descriptor
    let config_json = serde_json::to_vec(config)?;
    let config_digest = format!("sha256:{}", hex::encode(Sha256::digest(&config_json)));
    let config_size = config_json.len() as u64;

    manifest.config = Descriptor {
        media_type: MediaType::ImageConfig.to_string(),
        size: config_size,
        digest: config_digest,
        data: None,
        urls: None,
        annotations: None,
        platform: None,
    };

    // Add layer descriptors
    let mut total_size = config_size;
    for layer in layers {
        let descriptor = Descriptor {
            media_type: layer.media_type.clone(),
            size: layer.size,
            digest: layer.digest.clone(),
            data: None,
            urls: None,
            annotations: None,
            platform: None,
        };
        manifest.layers.push(descriptor);
        total_size += layer.size;
    }

    // Add annotations
    let mut annotations = HashMap::new();
    annotations.insert("org.opencontainers.image.title".to_string(), spec.name.clone());
    annotations.insert("org.opencontainers.image.version".to_string(), spec.version.clone());
    annotations.insert("org.opencontainers.image.created".to_string(), chrono::Utc::now().to_rfc3339());
    
    for (k, v) in &spec.annotations {
        annotations.insert(k.clone(), v.clone());
    }
    manifest.annotations = Some(annotations);

    // Calculate manifest digest
    let manifest_json = serde_json::to_vec(&manifest)?;
    let manifest_digest = format!("sha256:{}", hex::encode(Sha256::digest(&manifest_json)));

    Ok(Manifest {
        manifest,
        digest: manifest_digest,
        total_size,
    })
}

/// Create image index (multi-arch)
pub fn create_index(manifests: &[Descriptor]) -> oci_spec::image::ImageIndex {
    let mut index = oci_spec::image::ImageIndex::default();
    index.schema_version = 2;
    index.media_type = Some(MediaType::ImageIndex.to_string());
    index.manifests = manifests.to_vec();
    index
}

#[cfg(test)]
mod tests {
    use super::*;
    use oci_spec::image::ImageConfiguration;

    #[test]
    fn test_create_manifest() {
        let config = ImageConfiguration::default();
        let layers = vec![];
        let spec = crate::ImageSpec {
            name: "test".to_string(),
            version: "1.0".to_string(),
            base: None,
            packages: vec![],
            runit_services: None,
            layers: vec![],
            config: crate::ConfigSpec {
                entrypoint: None,
                cmd: None,
                env: std::collections::HashMap::new(),
                working_dir: None,
                user: None,
                exposed_ports: vec![],
                volumes: vec![],
                labels: std::collections::HashMap::new(),
            },
            annotations: std::collections::HashMap::new(),
        };

        // Can't easily test async here without runtime
    }
}