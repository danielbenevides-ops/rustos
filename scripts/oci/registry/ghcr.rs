#!/usr/bin/env rust
//! GitHub Container Registry (GHCR) Push Module
//! Handles authentication, tagging, and pushing to ghcr.io

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use serde::{Deserialize, Serialize};
use anyhow::{Result, Context};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GhcrOptions {
    pub image: String,
    pub owner: String,
    pub repo: Option<String>,
    pub tags: Vec<String>,
    pub token: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub use_docker_credential_helper: bool,
    pub registry: String,
    pub annotations: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GhcrAuth {
    pub token: String,
    pub username: String,
    pub expires_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GhcrRepository {
    pub name: String,
    pub owner: String,
    pub visibility: String,
    pub description: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GhcrPackageVersion {
    pub id: u64,
    pub name: String,
    pub version: String,
    pub container_metadata: GhcrContainerMetadata,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GhcrContainerMetadata {
    pub id: u64,
    pub tag: GhcrTag,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GhcrTag {
    pub name: String,
    pub digest: String,
    pub size: u64,
}

pub struct GhcrClient {
    cache_dir: PathBuf,
}

impl GhcrClient {
    pub fn new(cache_dir: PathBuf) -> Self {
        Self { cache_dir }
    }

    pub fn authenticate(&self, options: &GhcrOptions) -> Result<GhcrAuth> {
        let token = options.token.clone()
            .or_else(|| std::env::var("GHCR_TOKEN").ok())
            .or_else(|| std::env::var("GITHUB_TOKEN").ok())
            .context("No GHCR token provided. Set GHCR_TOKEN or GITHUB_TOKEN env var, or pass --token")?;

        if options.use_docker_credential_helper {
            self.login_with_docker(&token, options.username.as_deref())?;
        } else {
            self.login_direct(&token, options.username.as_deref())?;
        }

        Ok(GhcrAuth {
            token,
            username: options.username.clone().unwrap_or_else(|| "oauth2".to_string()),
            expires_at: None,
        })
    }

    fn login_direct(&self, token: &str, username: Option<&str>) -> Result<()> {
        let user = username.unwrap_or("oauth2");
        let mut cmd = Command::new("docker");
        cmd.args(["login", "ghcr.io", "-u", user, "--password-stdin"]);
        cmd.stdin(std::process::Stdio::piped());
        
        let mut child = cmd.spawn().context("Failed to spawn docker login")?;
        {
            use std::io::Write;
            if let Some(stdin) = child.stdin.as_mut() {
                stdin.write_all(token.as_bytes())?;
            }
        }
        let output = child.wait_with_output()?;
        
        if !output.status.success() {
            anyhow::bail!("Docker login failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    fn login_with_docker(&self, token: &str, username: Option<&str>) -> Result<()> {
        let config_dir = dirs::home_dir().unwrap_or_else(|| PathBuf::from(".")).join(".docker");
        let config_file = config_dir.join("config.json");
        
        let user = username.unwrap_or("oauth2");
        let auth = base64::encode(format!("{}:{}", user, token));
        
        let config = serde_json::json!({
            "auths": {
                "ghcr.io": {
                    "auth": auth
                }
            },
            "credHelpers": {
                "ghcr.io": "ghcr"
            }
        });
        
        std::fs::create_dir_all(&config_dir)?;
        std::fs::write(&config_file, serde_json::to_string_pretty(&config)?)?;
        Ok(())
    }

    pub fn tag_image(&self, source_image: &str, options: &GhcrOptions) -> Result<Vec<String>> {
        let repo = options.repo.clone().unwrap_or_else(|| {
            source_image.split('/').last().unwrap_or("app").to_string()
        });
        
        let mut tagged = Vec::new();
        let base_tag = format!("{}/{}/{}", options.registry, options.owner, repo);
        
        for tag in &options.tags {
            let full_tag = format!("{}:{}", base_tag, tag);
            let mut cmd = Command::new("docker");
            cmd.args(["tag", source_image, &full_tag]);
            let output = cmd.output().context("Failed to tag image")?;
            if !output.status.success() {
                anyhow::bail!("Tag failed: {}", String::from_utf8_lossy(&output.stderr));
            }
            tagged.push(full_tag);
        }
        
        if options.tags.is_empty() {
            let full_tag = format!("{}:latest", base_tag);
            let mut cmd = Command::new("docker");
            cmd.args(["tag", source_image, &full_tag]);
            let output = cmd.output().context("Failed to tag image")?;
            if !output.status.success() {
                anyhow::bail!("Tag failed: {}", String::from_utf8_lossy(&output.stderr));
            }
            tagged.push(full_tag);
        }
        
        Ok(tagged)
    }

    pub fn push_images(&self, tags: &[String]) -> Result<Vec<PushResult>> {
        let mut results = Vec::new();
        
        for tag in tags {
            let result = self.push_single(tag)?;
            results.push(result);
        }
        
        Ok(results)
    }

    fn push_single(&self, tag: &str) -> Result<PushResult> {
        let mut cmd = Command::new("docker");
        cmd.args(["push", tag]);
        
        let start = std::time::Instant::now();
        let output = cmd.output().context("Failed to push image")?;
        let duration = start.elapsed().as_secs();
        
        if !output.status.success() {
            return Ok(PushResult {
                tag: tag.to_string(),
                success: false,
                digest: None,
                size: None,
                duration,
                error: Some(String::from_utf8_lossy(&output.stderr).to_string()),
            });
        }
        
        let stdout = String::from_utf8_lossy(&output.stdout);
        let digest = stdout.lines()
            .find(|l| l.contains("digest:"))
            .and_then(|l| l.split("digest:").nth(1))
            .map(|s| s.trim().to_string());
        
        let size = stdout.lines()
            .find(|l| l.contains("Size:"))
            .and_then(|l| l.split("Size:").nth(1))
            .and_then(|s| s.trim().parse().ok());
        
        Ok(PushResult {
            tag: tag.to_string(),
            success: true,
            digest,
            size,
            duration,
            error: None,
        })
    }

    pub fn push_manifest(&self, base_tag: &str, tags: &[String]) -> Result<()> {
        let manifest_tag = base_tag.split(':').next().unwrap_or(base_tag);
        
        let mut cmd = Command::new("docker");
        cmd.args(["manifest", "create", manifest_tag]);
        for tag in tags {
            cmd.arg(tag);
        }
        let output = cmd.output().context("Failed to create manifest")?;
        if !output.status.success() {
            anyhow::bail!("Manifest create failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        
        for tag in tags {
            let arch = if tag.contains("-arm64") || tag.contains("-aarch64") {
                "arm64"
            } else if tag.contains("-riscv64") {
                "riscv64"
            } else {
                "amd64"
            };
            
            let mut cmd = Command::new("docker");
            cmd.args(["manifest", "annotate", manifest_tag, tag, "--arch", arch, "--os", "linux"]);
            let output = cmd.output()?;
            if !output.status.success() {
                anyhow::bail!("Manifest annotate failed: {}", String::from_utf8_lossy(&output.stderr));
            }
        }
        
        let mut cmd = Command::new("docker");
        cmd.args(["manifest", "push", manifest_tag]);
        let output = cmd.output().context("Failed to push manifest")?;
        if !output.status.success() {
            anyhow::bail!("Manifest push failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        
        Ok(())
    }

    pub fn create_repository(&self, token: &str, owner: &str, repo: &str, visibility: &str, description: Option<&str>) -> Result<GhcrRepository> {
        let mut cmd = Command::new("gh");
        cmd.args([
            "api", "--method", "POST",
            "-H", "Accept: application/vnd.github+json",
            "/user/packages",
            "-f", &format!("name={}", repo),
            "-f", &format!("package_type=container"),
            "-f", &format!("visibility={}", visibility),
        ]);
        
        if let Some(desc) = description {
            cmd.args(["-f", &format!("description={}", desc)]);
        }
        
        cmd.env("GH_TOKEN", token);
        
        let output = cmd.output().context("Failed to create repository")?;
        if !output.status.success() {
            anyhow::bail!("Repo creation failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        
        let repo_info: GhcrRepository = serde_json::from_str(&String::from_utf8_lossy(&output.stdout))?;
        Ok(repo_info)
    }

    pub fn list_package_versions(&self, token: &str, owner: &str, repo: &str) -> Result<Vec<GhcrPackageVersion>> {
        let mut cmd = Command::new("gh");
        cmd.args([
            "api",
            "-H", "Accept: application/vnd.github+json",
            &format!("/users/{}/packages/container/{}/versions", owner, repo),
        ]);
        cmd.env("GH_TOKEN", token);
        
        let output = cmd.output().context("Failed to list versions")?;
        if !output.status.success() {
            anyhow::bail!("List versions failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        
        let versions: Vec<GhcrPackageVersion> = serde_json::from_str(&String::from_utf8_lossy(&output.stdout))?;
        Ok(versions)
    }

    pub fn delete_package_version(&self, token: &str, owner: &str, repo: &str, version_id: u64) -> Result<()> {
        let mut cmd = Command::new("gh");
        cmd.args([
            "api", "--method", "DELETE",
            "-H", "Accept: application/vnd.github+json",
            &format!("/users/{}/packages/container/{}/versions/{}", owner, repo, version_id),
        ]);
        cmd.env("GH_TOKEN", token);
        
        let output = cmd.output().context("Failed to delete version")?;
        if !output.status.success() {
            anyhow::bail!("Delete failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn cleanup_old_versions(&self, token: &str, owner: &str, repo: &str, keep: usize) -> Result<usize> {
        let versions = self.list_package_versions(token, owner, repo)?;
        let mut deleted = 0;
        
        for version in versions.iter().skip(keep) {
            self.delete_package_version(token, owner, repo, version.id)?;
            deleted += 1;
        }
        
        Ok(deleted)
    }

    pub fn attach_sbom(&self, tag: &str, sbom_path: &Path) -> Result<()> {
        let mut cmd = Command::new("docker");
        cmd.args(["buildx", "imagetools", "create", "-t", &format!("{}-sbom", tag), sbom_path.to_str().unwrap()]);
        let output = cmd.output().context("Failed to attach SBOM")?;
        if !output.status.success() {
            anyhow::bail!("SBOM attachment failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn sign_and_push(&self, image: &str, keyless: bool, key_path: Option<&Path>) -> Result<()> {
        let mut cmd = Command::new("cosign");
        cmd.args(["sign"]);
        if keyless {
            cmd.args(["--yes"]);
        } else if let Some(key) = key_path {
            cmd.args(["--key", key.to_str().unwrap()]);
        }
        cmd.arg(image);
        let output = cmd.output().context("Failed to sign image")?;
        if !output.status.success() {
            anyhow::bail!("Signing failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        
        let mut cmd = Command::new("docker");
        cmd.args(["push", image]);
        let output = cmd.output().context("Failed to push signed image")?;
        if !output.status.success() {
            anyhow::bail!("Push signed failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }
}

#[derive(Debug, Serialize)]
pub struct PushResult {
    pub tag: String,
    pub success: bool,
    pub digest: Option<String>,
    pub size: Option<u64>,
    pub duration: u64,
    pub error: Option<String>,
}

pub struct GhcrWorkflow {
    client: GhcrClient,
}

impl GhcrWorkflow {
    pub fn new(cache_dir: PathBuf) -> Self {
        Self { client: GhcrClient::new(cache_dir) }
    }

    pub fn full_push(&self, options: GhcrOptions) -> Result<Vec<PushResult>> {
        self.client.authenticate(&options)?;
        let tagged = self.client.tag_image(&options.image, &options)?;
        let results = self.client.push_images(&tagged)?;
        
        if options.tags.len() > 1 {
            let base_tag = format!("{}/{}/{}", options.registry, options.owner, options.repo.unwrap_or_default());
            self.client.push_manifest(&base_tag, &tagged)?;
        }
        
        Ok(results)
    }

    pub fn release_workflow(&self, image: &str, owner: &str, repo: &str, version: &str, token: &str) -> Result<Vec<PushResult>> {
        let options = GhcrOptions {
            image: image.to_string(),
            owner: owner.to_string(),
            repo: Some(repo.to_string()),
            tags: vec![version.to_string(), "latest".to_string()],
            token: Some(token.to_string()),
            username: None,
            password: None,
            use_docker_credential_helper: true,
            registry: "ghcr.io".to_string(),
            annotations: {
                let mut m = HashMap::new();
                m.insert("org.opencontainers.image.version".to_string(), version.to_string());
                m.insert("org.opencontainers.image.created".to_string(), chrono::Utc::now().to_rfc3339());
                m
            },
        };
        
        self.full_push(options)
    }

    pub fn nightly_workflow(&self, image: &str, owner: &str, repo: &str, token: &str) -> Result<Vec<PushResult>> {
        let date = chrono::Utc::now().format("%Y%m%d").to_string();
        let options = GhcrOptions {
            image: image.to_string(),
            owner: owner.to_string(),
            repo: Some(repo.to_string()),
            tags: vec![format!("nightly-{}", date), "nightly".to_string()],
            token: Some(token.to_string()),
            username: None,
            password: None,
            use_docker_credential_helper: true,
            registry: "ghcr.io".to_string(),
            annotations: {
                let mut m = HashMap::new();
                m.insert("org.opencontainers.image.version".to_string(), format!("nightly-{}", date));
                m.insert("org.opencontainers.image.created".to_string(), chrono::Utc::now().to_rfc3339());
                m
            },
        };
        
        self.full_push(options)
    }

    pub fn multiarch_workflow(&self, images: &[(&str, &str)], owner: &str, repo: &str, version: &str, token: &str) -> Result<Vec<PushResult>> {
        let mut all_tags = Vec::new();
        
        for (arch_image, arch) in images {
            let options = GhcrOptions {
                image: arch_image.to_string(),
                owner: owner.to_string(),
                repo: Some(repo.to_string()),
                tags: vec![format!("{}-{}", version, arch)],
                token: Some(token.to_string()),
                username: None,
                password: None,
                use_docker_credential_helper: true,
                registry: "ghcr.io".to_string(),
                annotations: HashMap::new(),
            };
            
            self.client.authenticate(&options)?;
            let tagged = self.client.tag_image(arch_image, &options)?;
            let results = self.client.push_images(&tagged)?;
            all_tags.extend(tagged);
        }
        
        let base_tag = format!("ghcr.io/{}/{}", owner, repo);
        self.client.push_manifest(&format!("{}:{}", base_tag, version), &all_tags)?;
        
        Ok(vec![])
    }
}

pub fn create_github_action_workflow() -> String {
    r#"name: Build and Push to GHCR

on:
  push:
    branches: [main]
    tags: ['v*']
  pull_request:
    branches: [main]
  schedule:
    - cron: '0 2 * * *'
  workflow_dispatch:

env:
  REGISTRY: ghcr.io
  IMAGE_NAME: ${{ github.repository }}

jobs:
  build:
    runs-on: ubuntu-latest
    permissions:
      contents: read
      packages: write
      attestations: write
      id-token: write
    strategy:
      matrix:
        arch: [amd64, arm64]
        include:
          - arch: amd64
            platform: linux/amd64
          - arch: arm64
            platform: linux/arm64
    steps:
      - name: Checkout repository
        uses: actions/checkout@v4

      - name: Set up Docker Buildx
        uses: docker/setup-buildx-action@v3

      - name: Log in to GHCR
        uses: docker/login-action@v3
        with:
          registry: ${{ env.REGISTRY }}
          username: ${{ github.actor }}
          password: ${{ secrets.GITHUB_TOKEN }}

      - name: Extract metadata
        id: meta
        uses: docker/metadata-action@v5
        with:
          images: ${{ env.REGISTRY }}/${{ env.IMAGE_NAME }}
          tags: |
            type=ref,event=branch
            type=ref,event=pr
            type=semver,pattern={{version}}
            type=semver,pattern={{major}}.{{minor}}
            type=sha
            type=raw,value=latest,enable={{is_default_branch}}

      - name: Build and push
        uses: docker/build-push-action@v5
        with:
          context: .
          platforms: ${{ matrix.platform }}
          push: true
          tags: ${{ steps.meta.outputs.tags }}
          labels: ${{ steps.meta.outputs.labels }}
          cache-from: type=gha
          cache-to: type=gha,mode=max
          provenance: true
          sbom: true
          cosign: true

      - name: Create multi-arch manifest
        if: matrix.arch == 'amd64'
        run: |
          docker manifest create ${{ env.REGISTRY }}/${{ env.IMAGE_NAME }}:${{ steps.meta.outputs.tags }} \
            ${{ env.REGISTRY }}/${{ env.IMAGE_NAME }}:${{ steps.meta.outputs.tags }}-amd64 \
            ${{ env.REGISTRY }}/${{ env.IMAGE_NAME }}:${{ steps.meta.outputs.tags }}-arm64
          docker manifest push ${{ env.REGISTRY }}/${{ env.IMAGE_NAME }}:${{ steps.meta.outputs.tags }}

  sign:
    needs: build
    runs-on: ubuntu-latest
    permissions:
      packages: write
      id-token: write
    steps:
      - name: Sign images with cosign
        uses: sigstore/cosign-installer@v3
      - name: Sign all tags
        run: |
          cosign sign --yes ${{ env.REGISTRY }}/${{ env.IMAGE_NAME }}@${{ needs.build.outputs.digest }}

  scan:
    needs: build
    runs-on: ubuntu-latest
    permissions:
      contents: read
      security-events: write
    steps:
      - name: Run Trivy vulnerability scanner
        uses: aquasecurity/trivy-action@master
        with:
          image-ref: ${{ env.REGISTRY }}/${{ env.IMAGE_NAME }}:${{ needs.build.outputs.tags }}
          format: sarif
          output: trivy-results.sarif
          severity: CRITICAL,HIGH

      - name: Upload Trivy results to GitHub Security
        uses: github/codeql-action/upload-sarif@v3
        with:
          sarif_file: trivy-results.sarif
"#.to_string()
}

pub fn create_ghcr_docker_config() -> String {
    r#"{
  "auths": {
    "ghcr.io": {
      "auth": ""
    }
  },
  "credHelpers": {
    "ghcr.io": "ghcr"
  },
  "credsStore": "desktop"
}"#.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ghcr_options() {
        let opts = GhcrOptions {
            image: "myapp:latest".to_string(),
            owner: "myorg".to_string(),
            repo: Some("myapp".to_string()),
            tags: vec!["v1.0.0".to_string(), "latest".to_string()],
            token: None,
            username: None,
            password: None,
            use_docker_credential_helper: true,
            registry: "ghcr.io".to_string(),
            annotations: HashMap::new(),
        };
        assert_eq!(opts.owner, "myorg");
        assert_eq!(opts.tags.len(), 2);
    }

    #[test]
    fn test_workflow_generation() {
        let workflow = create_github_action_workflow();
        assert!(workflow.contains("ghcr.io"));
        assert!(workflow.contains("cosign"));
        assert!(workflow.contains("trivy"));
    }
}