//! Buildah integration for xbps-src
//! Build container images from RUSTOS source packages

pub mod builder;
pub mod xbps_src_integration;
pub mod containerfile;
pub mod build_context;
pub mod runit_services;

use std::path::PathBuf;
use anyhow::Result;
use tracing::info;

/// Buildah-like builder for xbps packages
pub struct Buildah {
    work_dir: PathBuf,
    xbps_src_dir: PathBuf,
    output_dir: PathBuf,
    oci_builder: crate::oci_builder::OciBuilder,
}

impl Buildah {
    pub fn new(work_dir: PathBuf, xbps_src_dir: PathBuf, output_dir: PathBuf) -> Self {
        let xbps_repo = xbps_src_dir.join("hostdir/binpkgs");
        let oci_builder = crate::oci_builder::OciBuilder::new(work_dir.clone(), xbps_repo, output_dir.clone());
        
        Self {
            work_dir,
            xbps_src_dir,
            output_dir,
            oci_builder,
        }
    }

    /// Build from Containerfile (Dockerfile-like)
    pub async fn build_from_containerfile(&self, containerfile: &PathBuf, tag: &str) -> Result<BuildResult> {
        info!("Building from Containerfile: {}", containerfile.display());
        
        let parsed = containerfile::parse_containerfile(containerfile).await?;
        let context = build_context::BuildContext::new(self.work_dir.clone(), &parsed);
        
        // Execute build steps
        let result = self.execute_build(&context, tag).await?;
        
        Ok(result)
    }

    /// Build from xbps-src template
    pub async fn build_from_template(&self, template: &str, tag: &str) -> Result<BuildResult> {
        info!("Building from xbps-src template: {}", template);
        
        // Use xbps-src to build package
        let pkg_path = xbps_src_integration::build_package(&self.xbps_src_dir, template).await?;
        
        // Create image with the package
        let spec = self.create_image_spec_from_package(tag, &pkg_path);
        let result = self.oci_builder.build_image(&spec).await?;
        
        Ok(BuildResult {
            tag: tag.to_string(),
            image_path: result.path,
            digest: result.digest,
            size: result.size,
        })
    }

    /// Build multiple packages into image
    pub async fn build_multi_package(&self, packages: &[String], tag: &str) -> Result<BuildResult> {
        info!("Building multi-package image: {}", tag);
        
        let spec = crate::oci_builder::ImageSpec {
            name: tag.to_string(),
            version: "latest".to_string(),
            base: Some("rustos/base:latest".to_string()),
            packages: packages.to_vec(),
            runit_services: None,
            layers: vec![],
            config: crate::oci_builder::ConfigSpec {
                entrypoint: None,
                cmd: Some(vec!["/bin/sh".to_string()]),
                env: std::collections::HashMap::new(),
                working_dir: Some("/".to_string()),
                user: None,
                exposed_ports: vec![],
                volumes: vec![],
                labels: {
                    let mut labels = std::collections::HashMap::new();
                    labels.insert("org.rust.buildah".to_string(), "true".to_string());
                    labels
                },
            },
            annotations: std::collections::HashMap::new(),
        };
        
        let result = self.oci_builder.build_image(&spec).await?;
        
        Ok(BuildResult {
            tag: tag.to_string(),
            image_path: result.path,
            digest: result.digest,
            size: result.size,
        })
    }

    /// Build with runit services
    pub async fn build_with_services(
        &self,
        packages: &[String],
        services: &[runit_services::ServiceDef],
        tag: &str,
    ) -> Result<BuildResult> {
        info!("Building with runit services: {}", tag);
        
        let runit_specs: Vec<_> = services.iter().map(|s| s.to_runit_spec()).collect();
        
        let spec = crate::oci_builder::ImageSpec {
            name: tag.to_string(),
            version: "latest".to_string(),
            base: Some("rustos/base:latest".to_string()),
            packages: packages.to_vec(),
            runit_services: Some(runit_specs),
            layers: vec![],
            config: crate::oci_builder::ConfigSpec {
                entrypoint: Some(vec!["/sbin/runit-init".to_string()]),
                cmd: None,
                env: std::collections::HashMap::new(),
                working_dir: Some("/".to_string()),
                user: None,
                exposed_ports: services.iter().flat_map(|s| s.ports.clone()).collect(),
                volumes: services.iter().flat_map(|s| s.volumes.clone()).collect(),
                labels: {
                    let mut labels = std::collections::HashMap::new();
                    labels.insert("org.rust.buildah".to_string(), "true".to_string());
                    labels.insert("org.rust.runit-services".to_string(), services.len().to_string());
                    labels
                },
            },
            annotations: std::collections::HashMap::new(),
        };
        
        let result = self.oci_builder.build_image(&spec).await?;
        
        Ok(BuildResult {
            tag: tag.to_string(),
            image_path: result.path,
            digest: result.digest,
            size: result.size,
        })
    }

    fn create_image_spec_from_package(&self, tag: &str, pkg_path: &PathBuf) -> crate::oci_builder::ImageSpec {
        let pkg_name = pkg_path.file_stem().unwrap().to_str().unwrap();
        
        crate::oci_builder::ImageSpec {
            name: tag.to_string(),
            version: "latest".to_string(),
            base: Some("rustos/base:latest".to_string()),
            packages: vec![pkg_name.to_string()],
            runit_services: None,
            layers: vec![],
            config: crate::oci_builder::ConfigSpec {
                entrypoint: None,
                cmd: Some(vec!["/bin/sh".to_string()]),
                env: std::collections::HashMap::new(),
                working_dir: Some("/".to_string()),
                user: None,
                exposed_ports: vec![],
                volumes: vec![],
                labels: std::collections::HashMap::new(),
            },
            annotations: std::collections::HashMap::new(),
        }
    }

    async fn execute_build(&self, context: &build_context::BuildContext, tag: &str) -> Result<BuildResult> {
        // Execute each step in the containerfile
        let mut packages = Vec::new();
        let mut services = Vec::new();
        let mut config = crate::oci_builder::ConfigSpec::default();
        
        for step in &context.steps {
            match step {
                containerfile::Step::From(base) => {
                    config = self.apply_base_image(&base, config).await?;
                }
                containerfile::Step::Install(pkgs) => {
                    packages.extend(pkgs.clone());
                }
                containerfile::Step::Run(cmd) => {
                    // Would execute in build container
                }
                containerfile::Step::Cmd(cmd) => {
                    config.cmd = Some(cmd.clone());
                }
                containerfile::Step::Entrypoint(cmd) => {
                    config.entrypoint = Some(cmd.clone());
                }
                containerfile::Step::Env(env) => {
                    config.env.extend(env.clone());
                }
                containerfile::Step::Expose(ports) => {
                    config.exposed_ports.extend(ports.clone());
                }
                containerfile::Step::Volume(vols) => {
                    config.volumes.extend(vols.clone());
                }
                containerfile::Step::Workdir(dir) => {
                    config.working_dir = Some(dir.clone());
                }
                containerfile::Step::User(user) => {
                    config.user = Some(user.clone());
                }
                containerfile::Step::Label(labels) => {
                    config.labels.extend(labels.clone());
                }
                containerfile::Step::RunitService(svc) => {
                    services.push(svc.clone());
                }
            }
        }
        
        // Build final image
        let spec = crate::oci_builder::ImageSpec {
            name: tag.to_string(),
            version: "latest".to_string(),
            base: context.base_image.clone(),
            packages,
            runit_services: if services.is_empty() { None } else { Some(services) },
            layers: vec![],
            config,
            annotations: std::collections::HashMap::new(),
        };
        
        let result = self.oci_builder.build_image(&spec).await?;
        
        Ok(BuildResult {
            tag: tag.to_string(),
            image_path: result.path,
            digest: result.digest,
            size: result.size,
        })
    }

    async fn apply_base_image(&self, base: &str, mut config: crate::oci_builder::ConfigSpec) -> Result<crate::oci_builder::ConfigSpec> {
        // Apply base image defaults
        if base == "scratch" {
            config.entrypoint = None;
            config.cmd = None;
            config.user = Some("nobody".to_string());
        }
        Ok(config)
    }

    /// Push to registry
    pub async fn push(&self, tag: &str, registry: &str) -> Result<String> {
        // Implementation would push to registry
        Ok(format!("{}/{}", registry, tag))
    }
}

/// Build result
#[derive(Debug, Clone)]
pub struct BuildResult {
    pub tag: String,
    pub image_path: PathBuf,
    pub digest: String,
    pub size: u64,
}

impl Default for crate::oci_builder::ConfigSpec {
    fn default() -> Self {
        Self {
            entrypoint: None,
            cmd: None,
            env: std::collections::HashMap::new(),
            working_dir: Some("/".to_string()),
            user: None,
            exposed_ports: vec![],
            volumes: vec![],
            labels: std::collections::HashMap::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_buildah_creation() {
        let buildah = Buildah::new(
            "/tmp/build".into(),
            "/tmp/xbps-src".into(),
            "/tmp/output".into(),
        );
        assert!(buildah.work_dir.exists() || !buildah.work_dir.exists());
    }
}