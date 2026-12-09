//! OCI Image Builder from xbps packages
//! Creates OCI-compliant container images from Void Linux xbps packages

pub mod config;
pub mod layer;
pub mod manifest;
pub mod xbps_source;
pub mod runit_integration;

use std::path::PathBuf;
use anyhow::{Result, Context};
use tracing::{info, debug};
use chrono::Utc;
use crate::{
    config::{OciBuilderConfig, XbpsConfig, OutputConfig, BuildConfig},
    layer::{LayerManager, LayerInfo},
    manifest::{ManifestManager, ConfigInfo, LayerRef, ManifestRef},
    xbps_source::XbpsSource,
    runit_integration::{RunitService, install_service, generate_all_services},
};

/// OCI Image Builder
pub struct OciBuilder {
    config: OciBuilderConfig,
    xbps: XbpsSource,
    layer_manager: LayerManager,
    manifest_manager: ManifestManager,
}

impl OciBuilder {
    pub fn new(config: OciBuilderConfig) -> Result<Self> {
        let xbps = XbpsSource::new(config.xbps.clone())?;
        let layer_manager = LayerManager::new(
            config.build.work_dir.join("layers"),
            config.output.compression_level,
        )?;
        let manifest_manager = ManifestManager::new(config.build.work_dir.join("manifest"))?;

        Ok(Self {
            config,
            xbps,
            layer_manager,
            manifest_manager,
        })
    }

    /// Build an OCI image from packages
    pub async fn build_image(
        &self,
        image_name: &str,
        packages: Vec<String>,
        tag: Option<String>,
    ) -> Result<ImageBuildResult> {
        info!("Building OCI image: {}", image_name);

        let timestamp = Utc::now().to_rfc3339();
        let architecture = self.config.xbps.arch.split('-').next().unwrap_or("amd64");

        // Create rootfs directory
        let rootfs = self.config.build.work_dir.join("rootfs");
        std::fs::create_dir_all(&rootfs)
            .context("Failed to create rootfs directory")?;

        // Install packages
        let packages_to_install = if packages.is_empty() {
            self.config.build.default_packages.clone()
        } else {
            packages
        };

        self.xbps.install_packages(&rootfs, &packages_to_install)?;

        // Clean up
        self.xbps.remove_orphans(&rootfs)?;
        self.xbps.clean_cache(&rootfs)?;

        // Create essential directories
        for dir in &["proc", "sys", "dev", "run", "tmp"] {
            std::fs::create_dir_all(rootfs.join(dir))?;
        }
        std::fs::set_permissions(rootfs.join("tmp"), std::fs::Permissions::from_mode(0o1777))?;

        // Create minimal /etc/passwd and /etc/group
        std::fs::write(rootfs.join("etc/passwd"), "root:x:0:0:root:/root:/bin/sh\nnobody:x:65534:65534:nobody:/:/bin/false\n")?;
        std::fs::write(rootfs.join("etc/group"), "root:x:0:\nnobody:x:65534:\n")?;

        // Create resolv.conf
        std::fs::write(rootfs.join("etc/resolv.conf"), "nameserver 1.1.1.1\nnameserver 8.8.8.8\n")?;

        // Create layer
        let layer = self.layer_manager.create_layer(&rootfs, &format!("{}-layer", image_name))?;

        // Create image config
        let config = self.manifest_manager.create_config(
            architecture,
            "linux",
            vec![layer.digest.clone()],
            vec![
                "PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin".to_string(),
                "TERM=xterm".to_string(),
            ],
            vec!["/bin/sh".to_string()],
            vec!["-l".to_string()],
            "/".to_string(),
            "root".to_string(),
            Some(timestamp.clone()),
        )?;

        // Create manifest
        let layer_ref = LayerRef {
            digest: layer.digest.clone(),
            size: layer.size,
            media_type: layer.media_type.clone(),
            annotations: None,
        };

        let manifest = self.manifest_manager.create_manifest(
            &config,
            vec![layer_ref],
            Some({
                let mut annotations = std::collections::HashMap::new();
                annotations.insert("org.opencontainers.image.title".to_string(), image_name.to_string());
                annotations.insert("org.opencontainers.image.created".to_string(), timestamp);
                annotations.insert("org.opencontainers.image.vendor".to_string(), "rustos".to_string());
                annotations.insert("org.opencontainers.image.source".to_string(), "https://github.com/rustos/containers".to_string());
                annotations
            }),
        )?;

        // Create index
        let manifest_ref = ManifestRef {
            digest: manifest.digest.clone(),
            size: manifest.size,
            media_type: manifest.media_type.clone(),
            platform: Some(oci_spec::image::Platform {
                architecture: architecture.to_string(),
                os: "linux".to_string(),
                ..Default::default()
            }),
            annotations: None,
        };

        let index = self.manifest_manager.create_index(vec![manifest_ref])?;

        // Export to output directory
        self.export_image(image_name, tag.as_deref().unwrap_or("latest"), &layer, &config, &manifest, &index)?;

        info!("Image built successfully: {}", image_name);

        Ok(ImageBuildResult {
            image_name: image_name.to_string(),
            tag: tag.unwrap_or_else(|| "latest".to_string()),
            config_digest: config.digest,
            manifest_digest: manifest.digest,
            index_digest: index.digest,
            layer_digests: vec![layer.digest],
            size: layer.size + config.size + manifest.size + index.size,
        })
    }

    /// Export image to OCI layout directory
    fn export_image(
        &self,
        image_name: &str,
        tag: &str,
        layer: &LayerInfo,
        config: &ConfigInfo,
        manifest: &ManifestInfo,
        index: &IndexInfo,
    ) -> Result<()> {
        let output_dir = self.config.output.directory.join(image_name);
        let blobs_dir = output_dir.join("blobs/sha256");

        std::fs::create_dir_all(&blobs_dir)
            .context("Failed to create output blobs directory")?;

        // Copy layer
        self.layer_manager.move_to_blobs(layer, &blobs_dir)?;

        // Copy config
        std::fs::copy(&config.path, blobs_dir.join(&config.digest[7..]))
            .context("Failed to copy config to blobs")?;

        // Copy manifest
        std::fs::copy(&manifest.path, output_dir.join("manifest.json"))
            .context("Failed to copy manifest")?;

        // Copy index
        std::fs::copy(&index.path, output_dir.join("index.json"))
            .context("Failed to copy index")?;

        // Copy oci-layout
        std::fs::copy(
            self.config.build.work_dir.join("manifest/oci-layout"),
            output_dir.join("oci-layout"),
        ).context("Failed to copy oci-layout")?;

        // Create tag reference
        let refs_dir = self.config.output.directory.join("refs/tags");
        std::fs::create_dir_all(&refs_dir)?;
        
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let tag_path = refs_dir.join(tag);
            if tag_path.exists() {
                std::fs::remove_file(&tag_path)?;
            }
            symlink(&output_dir, &tag_path)?;
        }

        Ok(())
    }

    /// Generate runit service for the builder
    pub fn generate_runit_service(&self, name: &str) -> RunitService {
        runit_integration::create_oci_builder_service(name, &self.config)
    }

    /// Install runit services
    pub async fn install_runit_services(&self) -> Result<()> {
        if !self.config.runit.enabled {
            return Ok(());
        }

        let services = generate_all_services(&self.config);
        let sv_dir = self.config.runit.sv_dir.clone();
        let service_dir = self.config.runit.service_dir.clone();

        for service in services {
            install_service(&service, &sv_dir, &service_dir).await?;
        }

        Ok(())
    }
}

/// Image build result
#[derive(Debug, Clone)]
pub struct ImageBuildResult {
    pub image_name: String,
    pub tag: String,
    pub config_digest: String,
    pub manifest_digest: String,
    pub index_digest: String,
    pub layer_digests: Vec<String>,
    pub size: u64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::OciBuilderConfig;

    #[test]
    fn test_oci_builder_config() {
        let config = OciBuilderConfig::default();
        assert_eq!(config.xbps.arch, "x86_64-musl");
        assert!(config.build.default_packages.contains(&"base-files".to_string()));
    }
}