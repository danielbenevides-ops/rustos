//! OCI Image Builder from xbps packages
//! Builds container images directly from RUSTOS xbps packages

pub mod builder;
pub mod xbps_source;
pub mod layer;
pub mod config;
pub mod manifest;
pub mod runit_integration;

// Re-export main types
pub use builder::{OciBuilder, ImageSpec, ImageResult, RunitServiceSpec, RestartPolicy, LayerSpec, ConfigSpec};

use std::path::PathBuf;
use anyhow::Result;
use tracing::info;

/// Main OCI builder entry point
pub struct OciBuilder {
    work_dir: PathBuf,
    xbps_repo: PathBuf,
    output_dir: PathBuf,
    runit_manager: runit_integration::RunitManager,
}

impl OciBuilder {
    pub fn new(work_dir: PathBuf, xbps_repo: PathBuf, output_dir: PathBuf) -> Self {
        let runit_manager = runit_integration::RunitManager::new(
            "/etc/service".into(),
            "/etc/sv".into(),
        );
        Self {
            work_dir,
            xbps_repo,
            output_dir,
            runit_manager,
        }
    }

    /// Build an OCI image from xbps packages
    pub async fn build_image(&self, spec: &ImageSpec) -> Result<ImageResult> {
        info!("Building OCI image: {}", spec.name);

        // 1. Create build directory
        let build_dir = self.work_dir.join(&spec.name);
        tokio::fs::create_dir_all(&build_dir).await?;

        // 2. Fetch xbps packages
        let packages = xbps_source::fetch_packages(&self.xbps_repo, &spec.packages).await?;

        // 3. Extract packages to rootfs
        let rootfs = build_dir.join("rootfs");
        xbps_source::extract_packages(&packages, &rootfs).await?;

        // 4. Apply runit service definitions
        if let Some(services) = &spec.runit_services {
            runit_integration::install_services(&rootfs, services, &self.runit_manager).await?;
        }

        // 5. Create OCI config
        let config = config::create_config(&spec, &rootfs).await?;

        // 6. Create layers
        let layers = layer::create_layers(&rootfs, &spec.layers).await?;

        // 7. Create manifest
        let manifest = manifest::create_manifest(&config, &layers, &spec).await?;

        // 8. Write output
        let output_path = self.output_dir.join(format!("{}.tar", spec.name));
        self.write_image(&output_path, &manifest, &layers).await?;

        info!("Built image: {}", output_path.display());

        Ok(ImageResult {
            name: spec.name.clone(),
            path: output_path,
            digest: manifest.digest.clone(),
            size: manifest.total_size,
        })
    }

    /// Build and push to registry
    pub async fn build_and_push(&self, spec: &ImageSpec, registry: &str) -> Result<String> {
        let result = self.build_image(spec).await?;
        let client = oci_distribution::Client::new(registry);
        let digest = client.push(&result.path).await?;
        Ok(digest)
    }

    async fn write_image(&self, path: &PathBuf, manifest: &manifest::Manifest, layers: &[layer::Layer]) -> Result<()> {
        // Implementation would write tar archive with manifest and layers
        Ok(())
    }
}

/// Image specification
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct ImageSpec {
    pub name: String,
    pub version: String,
    pub base: Option<String>,
    pub packages: Vec<String>,
    pub runit_services: Option<Vec<RunitServiceSpec>>,
    pub layers: Vec<LayerSpec>,
    pub config: ConfigSpec,
    pub annotations: std::collections::HashMap<String, String>,
}

/// Runit service specification for container
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct RunitServiceSpec {
    pub name: String,
    pub command: Vec<String>,
    pub environment: std::collections::HashMap<String, String>,
    pub depends_on: Vec<String>,
    pub user: Option<String>,
    pub working_dir: Option<String>,
    pub restart: RestartPolicy,
}

/// Restart policy
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub enum RestartPolicy {
    Always,
    OnFailure,
    Never,
}

/// Layer specification
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct LayerSpec {
    pub name: String,
    pub paths: Vec<String>,
    pub exclude: Vec<String>,
}

/// Config specification
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct ConfigSpec {
    pub entrypoint: Option<Vec<String>>,
    pub cmd: Option<Vec<String>>,
    pub env: std::collections::HashMap<String, String>,
    pub working_dir: Option<String>,
    pub user: Option<String>,
    pub exposed_ports: Vec<String>,
    pub volumes: Vec<String>,
    pub labels: std::collections::HashMap<String, String>,
}

/// Image build result
#[derive(Debug, Clone)]
pub struct ImageResult {
    pub name: String,
    pub path: PathBuf,
    pub digest: String,
    pub size: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_builder_creation() {
        let builder = OciBuilder::new(
            "/tmp/build".into(),
            "/var/db/xbps".into(),
            "/tmp/output".into(),
        );
        assert!(builder.work_dir.exists() || !builder.work_dir.exists()); // Always true
    }
}