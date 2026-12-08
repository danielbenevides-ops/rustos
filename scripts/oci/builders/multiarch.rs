#!/usr/bin/env rust
//! Multi-Architecture Manifest Builder
//! Creates and pushes multi-arch manifests for x86_64, aarch64, riscv64

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use serde::{Deserialize, Serialize};
use anyhow::{Result, Context};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchConfig {
    pub architecture: Architecture,
    pub variant: Option<String>,
    pub os: String,
    pub image_tag: String,
    pub platform: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Architecture {
    Amd64,
    Arm64,
    Riscv64,
    Ppc64le,
    S390x,
    ArmV7,
}

impl Architecture {
    pub fn as_str(&self) -> &str {
        match self {
            Architecture::Amd64 => "amd64",
            Architecture::Arm64 => "arm64",
            Architecture::Riscv64 => "riscv64",
            Architecture::Ppc64le => "ppc64le",
            Architecture::S390x => "s390x",
            Architecture::ArmV7 => "arm/v7",
        }
    }

    pub fn docker_platform(&self) -> &str {
        match self {
            Architecture::Amd64 => "linux/amd64",
            Architecture::Arm64 => "linux/arm64",
            Architecture::Riscv64 => "linux/riscv64",
            Architecture::Ppc64le => "linux/ppc64le",
            Architecture::S390x => "linux/s390x",
            Architecture::ArmV7 => "linux/arm/v7",
        }
    }

    pub fn void_arch(&self) -> &str {
        match self {
            Architecture::Amd64 => "x86_64",
            Architecture::Arm64 => "aarch64",
            Architecture::Riscv64 => "riscv64",
            Architecture::Ppc64le => "ppc64le",
            Architecture::S390x => "s390x",
            Architecture::ArmV7 => "armv7l",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestOptions {
    pub base_image: String,
    pub architectures: Vec<Architecture>,
    pub tags: Vec<String>,
    pub push: bool,
    pub registry: Option<String>,
    pub annotations: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildMatrix {
    pub include: Vec<ArchConfig>,
    pub exclude: Vec<ArchConfig>,
}

pub struct MultiArchBuilder {
    cache_dir: PathBuf,
}

impl MultiArchBuilder {
    pub fn new(cache_dir: PathBuf) -> Self {
        Self { cache_dir }
    }

    pub fn build_all(&self, options: ManifestOptions) -> Result<MultiArchResult> {
        let mut arch_configs = Vec::new();
        
        for arch in &options.architectures {
            for tag in &options.tags {
                let full_tag = if let Some(reg) = &options.registry {
                    format!("{}/{}:{}-{}", reg, options.base_image, tag, arch.as_str())
                } else {
                    format!("{}:{}-{}", options.base_image, tag, arch.as_str())
                };
                
                arch_configs.push(ArchConfig {
                    architecture: *arch,
                    variant: None,
                    os: "linux".to_string(),
                    image_tag: full_tag,
                    platform: arch.docker_platform().to_string(),
                });
            }
        }

        let results = self.build_parallel(&arch_configs)?;
        let manifest = self.create_manifest(&results, &options)?;
        
        if options.push {
            self.push_manifest(&manifest)?;
        }

        Ok(MultiArchResult {
            manifest_digest: manifest.digest,
            images: results,
            manifest: manifest,
        })
    }

    fn build_parallel(&self, configs: &[ArchConfig]) -> Result<Vec<BuildResult>> {
        let mut handles = Vec::new();
        
        for config in configs {
            let cache_dir = self.cache_dir.clone();
            let config = config.clone();
            
            let handle = std::thread::spawn(move || {
                Self::build_single_arch(&cache_dir, &config)
            });
            handles.push(handle);
        }

        let mut results = Vec::new();
        for handle in handles {
            results.push(handle.join().unwrap()?);
        }
        
        Ok(results)
    }

    fn build_single_arch(cache_dir: &Path, config: &ArchConfig) -> Result<BuildResult> {
        let dockerfile = cache_dir.join(format!("Dockerfile.{}", config.architecture.as_str()));
        
        let mut cmd = Command::new("docker");
        cmd.args([
            "buildx", "build",
            "--platform", &config.platform,
            "--tag", &config.image_tag,
            "--file", dockerfile.to_str().unwrap(),
            "--load",
            cache_dir.to_str().unwrap()
        ]);

        let start = std::time::Instant::now();
        let output = cmd.output().context("Failed to run docker buildx")?;
        let duration = start.elapsed().as_secs();

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            anyhow::bail!("Build failed for {}: {}", config.architecture.as_str(), stderr);
        }

        let digest = Self::get_image_digest(&config.image_tag)?;
        let size = Self::get_image_size(&config.image_tag)?;

        Ok(BuildResult {
            config: config.clone(),
            digest,
            size,
            build_time: duration,
            success: true,
            error: None,
        })
    }

    fn get_image_digest(image: &str) -> Result<String> {
        let output = Command::new("docker")
            .args(["inspect", "--format", "{{.Id}}", image])
            .output()?;
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }

    fn get_image_size(image: &str) -> Result<u64> {
        let output = Command::new("docker")
            .args(["inspect", "--format", "{{.Size}}", image])
            .output()?;
        Ok(String::from_utf8_lossy(&output.stdout).trim().parse()?)
    }

    fn create_manifest(&self, results: &[BuildResult], options: &ManifestOptions) -> Result<ManifestInfo> {
        let primary_tag = &results[0].config.image_tag;
        let manifest_tag = primary_tag.rsplit_once('-').map(|(b, _)| b).unwrap_or(primary_tag);
        
        let mut cmd = Command::new("docker");
        cmd.args(["manifest", "create", manifest_tag]);
        for result in results {
            cmd.arg(&result.config.image_tag);
        }
        
        let output = cmd.output().context("Failed to create manifest")?;
        if !output.status.success() {
            anyhow::bail!("Manifest create failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        for result in results {
            let mut annotate = Command::new("docker");
            annotate.args([
                "manifest", "annotate",
                manifest_tag,
                &result.config.image_tag,
                "--arch", result.config.architecture.as_str(),
                "--os", &result.config.os,
            ]);
            if let Some(variant) = &result.config.variant {
                annotate.args(["--variant", variant]);
            }
            let output = annotate.output()?;
            if !output.status.success() {
                anyhow::bail!("Manifest annotate failed: {}", String::from_utf8_lossy(&output.stderr));
            }
        }

        let digest = self.get_manifest_digest(manifest_tag)?;
        
        Ok(ManifestInfo {
            tag: manifest_tag.to_string(),
            digest,
            images: results.iter().map(|r| r.config.image_tag.clone()).collect(),
            annotations: options.annotations.clone(),
        })
    }

    fn get_manifest_digest(tag: &str) -> Result<String> {
        let output = Command::new("docker")
            .args(["manifest", "inspect", tag])
            .output()?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let manifest: serde_json::Value = serde_json::from_str(&stdout)?;
        Ok(manifest["manifests"][0]["digest"].as_str().unwrap_or("").to_string())
    }

    fn push_manifest(&self, manifest: &ManifestInfo) -> Result<()> {
        let mut cmd = Command::new("docker");
        cmd.args(["manifest", "push", &manifest.tag]);
        let output = cmd.output().context("Failed to push manifest")?;
        if !output.status.success() {
            anyhow::bail!("Manifest push failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn build_with_buildx(&self, options: ManifestOptions) -> Result<MultiArchResult> {
        let platforms: Vec<String> = options.architectures.iter()
            .map(|a| a.docker_platform().to_string())
            .collect();
        
        let tags: Vec<String> = options.tags.iter()
            .map(|t| {
                if let Some(reg) = &options.registry {
                    format!("{}/{}:{}", reg, options.base_image, t)
                } else {
                    format!("{}:{}", options.base_image, t)
                }
            })
            .collect();

        let mut cmd = Command::new("docker");
        cmd.args(["buildx", "create", "--name", "rustos-builder", "--use"]);
        cmd.output()?;

        let mut cmd = Command::new("docker");
        cmd.args([
            "buildx", "build",
            "--platform", &platforms.join(","),
        ]);
        
        for tag in &tags {
            cmd.args(["-t", tag]);
        }
        
        if options.push {
            cmd.arg("--push");
        } else {
            cmd.arg("--load");
        }
        
        cmd.args([
            "--file", self.cache_dir.join("Dockerfile.multiarch").to_str().unwrap(),
            self.cache_dir.to_str().unwrap()
        ]);

        let output = cmd.output().context("Failed to run docker buildx")?;
        if !output.status.success() {
            anyhow::bail!("Buildx failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(MultiArchResult {
            manifest_digest: String::new(),
            images: vec![],
            manifest: ManifestInfo {
                tag: tags[0].clone(),
                digest: String::new(),
                images: tags,
                annotations: options.annotations,
            },
        })
    }

    pub fn inspect_manifest(&self, image: &str) -> Result<ManifestInspect> {
        let output = Command::new("docker")
            .args(["manifest", "inspect", image])
            .output()?;
        
        let stdout = String::from_utf8_lossy(&output.stdout);
        let manifest: serde_json::Value = serde_json::from_str(&stdout)?;
        
        let mut platforms = Vec::new();
        if let Some(manifests) = manifest["manifests"].as_array() {
            for m in manifests {
                platforms.push(PlatformInfo {
                    architecture: m["platform"]["architecture"].as_str().unwrap_or("").to_string(),
                    os: m["platform"]["os"].as_str().unwrap_or("").to_string(),
                    variant: m["platform"]["variant"].as_str().map(|s| s.to_string()),
                    digest: m["digest"].as_str().unwrap_or("").to_string(),
                });
            }
        }

        Ok(ManifestInspect {
            image: image.to_string(),
            media_type: manifest["mediaType"].as_str().unwrap_or("").to_string(),
            platforms,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildResult {
    pub config: ArchConfig,
    pub digest: String,
    pub size: u64,
    pub build_time: u64,
    pub success: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestInfo {
    pub tag: String,
    pub digest: String,
    pub images: Vec<String>,
    pub annotations: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultiArchResult {
    pub manifest_digest: String,
    pub images: Vec<BuildResult>,
    pub manifest: ManifestInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestInspect {
    pub image: String,
    pub media_type: String,
    pub platforms: Vec<PlatformInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlatformInfo {
    pub architecture: String,
    pub os: String,
    pub variant: Option<String>,
    pub digest: String,
}

pub fn generate_multiarch_dockerfile(template: &str, arches: &[Architecture], output: &Path) -> Result<()> {
    let mut df = String::new();
    
    df.push_str("# Multi-arch Dockerfile generated by rustos oci-builder\n");
    df.push_str("# Build stages for each architecture\n\n");
    
    for arch in arches {
        let base = match arch {
            Architecture::Amd64 => "voidlinux/voidlinux:latest",
            Architecture::Arm64 => "voidlinux/voidlinux-aarch64:latest",
            Architecture::Riscv64 => "voidlinux/voidlinux-riscv64:latest",
            _ => "voidlinux/voidlinux:latest",
        };
        
        df.push_str(&format!("FROM {} AS builder-{}\n", base, arch.as_str()));
        df.push_str(&format!("ARG TARGETARCH={}\n", arch.as_str()));
        df.push_str("WORKDIR /build\n");
        df.push_str("COPY . .\n");
        df.push_str(&template);
        df.push_str("\n\n");
    }
    
    df.push_str("# Runtime stage - will be selected by buildx based on platform\n");
    df.push_str("FROM voidlinux/voidlinux:latest AS runtime\n");
    df.push_str("ARG TARGETARCH\n");
    df.push_str("COPY --from=builder-${TARGETARCH} /usr/local /usr/local\n");
    df.push_str("COPY --from=builder-${TARGETARCH} /etc /etc\n");
    
    std::fs::write(output, df)?;
    Ok(())
}

pub fn create_buildx_builder(name: &str) -> Result<()> {
    let mut cmd = Command::new("docker");
    cmd.args(["buildx", "create", "--name", name, "--use", "--bootstrap"]);
    let output = cmd.output()?;
    if !output.status.success() {
        anyhow::bail!("Failed to create buildx builder: {}", String::from_utf8_lossy(&output.stderr));
    }
    Ok(())
}

pub fn list_buildx_builders() -> Result<Vec<BuildxBuilder>> {
    let output = Command::new("docker")
        .args(["buildx", "ls", "--format", "json"])
        .output()?;
    
    let stdout = String::from_utf8_lossy(&output.stdout);
    let builders: Vec<BuildxBuilder> = serde_json::from_str(&stdout)?;
    Ok(builders)
}

#[derive(Debug, Deserialize)]
pub struct BuildxBuilder {
    pub name: String,
    pub driver: String,
    pub endpoint: String,
    pub status: String,
    pub platforms: Vec<String>,
    pub nodes: Vec<BuildxNode>,
}

#[derive(Debug, Deserialize)]
pub struct BuildxNode {
    pub name: String,
    pub endpoint: String,
    pub status: String,
    pub platforms: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_architecture_strings() {
        assert_eq!(Architecture::Amd64.as_str(), "amd64");
        assert_eq!(Architecture::Arm64.as_str(), "arm64");
        assert_eq!(Architecture::Riscv64.as_str(), "riscv64");
    }

    #[test]
    fn test_docker_platform() {
        assert_eq!(Architecture::Amd64.docker_platform(), "linux/amd64");
        assert_eq!(Architecture::Arm64.docker_platform(), "linux/arm64");
    }

    #[test]
    fn test_void_arch() {
        assert_eq!(Architecture::Amd64.void_arch(), "x86_64");
        assert_eq!(Architecture::Arm64.void_arch(), "aarch64");
    }
}