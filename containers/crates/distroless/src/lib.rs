//! Distroless base images for RUSTOS containers
//! Minimal images with musl libc and busybox

pub mod base;
pub mod musl;
pub mod busybox;
pub mod static_binary;
pub mod scratch;

use std::path::PathBuf;
use anyhow::Result;
use tracing::info;

/// Distroless image builder
pub struct DistrolessBuilder {
    output_dir: PathBuf,
    oci_builder: crate::oci_builder::OciBuilder,
}

impl DistrolessBuilder {
    pub fn new(output_dir: PathBuf, work_dir: PathBuf, xbps_repo: PathBuf) -> Self {
        let oci_builder = crate::oci_builder::OciBuilder::new(work_dir, xbps_repo, output_dir.clone());
        Self {
            output_dir,
            oci_builder,
        }
    }

    /// Build base distroless image (musl + busybox + runit)
    pub async fn build_base(&self, name: &str, version: &str) -> Result<DistrolessImage> {
        info!("Building base distroless image: {}", name);

        let spec = base::create_base_spec(name, version);
        let result = self.oci_builder.build_image(&spec).await?;

        Ok(DistrolessImage {
            name: result.name,
            path: result.path,
            digest: result.digest,
            size: result.size,
            variant: DistrolessVariant::Base,
        })
    }

    /// Build musl-only image (for static binaries)
    pub async fn build_musl(&self, name: &str, version: &str) -> Result<DistrolessImage> {
        info!("Building musl distroless image: {}", name);

        let spec = musl::create_musl_spec(name, version);
        let result = self.oci_builder.build_image(&spec).await?;

        Ok(DistrolessImage {
            name: result.name,
            path: result.path,
            digest: result.digest,
            size: result.size,
            variant: DistrolessVariant::Musl,
        })
    }

    /// Build busybox image
    pub async fn build_busybox(&self, name: &str, version: &str) -> Result<DistrolessImage> {
        info!("Building busybox distroless image: {}", name);

        let spec = busybox::create_busybox_spec(name, version);
        let result = self.oci_builder.build_image(&spec).await?;

        Ok(DistrolessImage {
            name: result.name,
            path: result.path,
            digest: result.digest,
            size: result.size,
            variant: DistrolessVariant::Busybox,
        })
    }

    /// Build static binary image (scratch + single binary)
    pub async fn build_static_binary(
        &self,
        name: &str,
        version: &str,
        binary_path: &PathBuf,
        entrypoint: Vec<String>,
    ) -> Result<DistrolessImage> {
        info!("Building static binary image: {}", name);

        let spec = static_binary::create_static_binary_spec(name, version, binary_path, entrypoint);
        let result = self.oci_builder.build_image(&spec).await?;

        Ok(DistrolessImage {
            name: result.name,
            path: result.path,
            digest: result.digest,
            size: result.size,
            variant: DistrolessVariant::StaticBinary,
        })
    }

    /// Build scratch image (empty)
    pub async fn build_scratch(&self, name: &str, version: &str) -> Result<DistrolessImage> {
        info!("Building scratch image: {}", name);

        let spec = scratch::create_scratch_spec(name, version);
        let result = self.oci_builder.build_image(&spec).await?;

        Ok(DistrolessImage {
            name: result.name,
            path: result.path,
            digest: result.digest,
            size: result.size,
            variant: DistrolessVariant::Scratch,
        })
    }
}

/// Distroless image result
#[derive(Debug, Clone)]
pub struct DistrolessImage {
    pub name: String,
    pub path: PathBuf,
    pub digest: String,
    pub size: u64,
    pub variant: DistrolessVariant,
}

/// Distroless image variant
#[derive(Debug, Clone, PartialEq)]
pub enum DistrolessVariant {
    Base,
    Musl,
    Busybox,
    StaticBinary,
    Scratch,
}

/// Predefined distroless images
pub mod presets {
    use super::*;

    /// RUSTOS base image with musl, busybox, runit
    pub fn rustos_base() -> ImageSpec {
        base::create_base_spec("rustos/base", "latest")
    }

    /// RUSTOS musl image for static binaries
    pub fn rustos_musl() -> ImageSpec {
        musl::create_musl_spec("rustos/musl", "latest")
    }

    /// RUSTOS busybox image
    pub fn rustos_busybox() -> ImageSpec {
        busybox::create_busybox_spec("rustos/busybox", "latest")
    }

    /// RUSTOS scratch image
    pub fn rustos_scratch() -> ImageSpec {
        scratch::create_scratch_spec("rustos/scratch", "latest")
    }
}

/// Re-export ImageSpec from oci-builder
pub use crate::oci_builder::ImageSpec;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_variants() {
        assert_eq!(DistrolessVariant::Base, DistrolessVariant::Base);
        assert_ne!(DistrolessVariant::Base, DistrolessVariant::Musl);
    }
}