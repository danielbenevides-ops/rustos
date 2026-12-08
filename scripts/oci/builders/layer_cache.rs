#!/usr/bin/env rust
//! Layer Caching System for xbps packages
//! Each xbps package becomes a reusable Docker layer

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::fs;
use serde::{Deserialize, Serialize};
use anyhow::{Result, Context};
use sha2::{Sha256, Digest};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayerCache {
    pub layers: HashMap<String, CachedLayer>,
    pub index: CacheIndex,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedLayer {
    pub package_name: String,
    pub package_version: String,
    pub architecture: String,
    pub digest: String,
    pub size: u64,
    pub created: String,
    pub dependencies: Vec<String>,
    pub files: Vec<LayerFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayerFile {
    pub path: String,
    pub size: u64,
    pub sha256: String,
    pub mode: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheIndex {
    pub by_package: HashMap<String, Vec<String>>,
    pub by_digest: HashMap<String, String>,
}

impl LayerCache {
    pub fn new(cache_dir: &Path) -> Result<Self> {
        let cache_file = cache_dir.join("layer_cache.json");
        if cache_file.exists() {
            let content = fs::read_to_string(&cache_file)?;
            Ok(serde_json::from_str(&content)?)
        } else {
            Ok(Self {
                layers: HashMap::new(),
                index: CacheIndex {
                    by_package: HashMap::new(),
                    by_digest: HashMap::new(),
                },
            })
        }
    }

    pub fn save(&self, cache_dir: &Path) -> Result<()> {
        let cache_file = cache_dir.join("layer_cache.json");
        let content = serde_json::to_string_pretty(self)?;
        fs::write(&cache_file, content)?;
        Ok(())
    }

    pub fn get_layer(&self, package: &str, version: &str, arch: &str) -> Option<&CachedLayer> {
        let key = format!("{}-{}-{}", package, version, arch);
        self.layers.get(&key)
    }

    pub fn add_layer(&mut self, layer: CachedLayer) {
        let key = format!("{}-{}-{}", layer.package_name, layer.package_version, layer.architecture);
        self.index.by_package
            .entry(layer.package_name.clone())
            .or_default()
            .push(key.clone());
        self.index.by_digest.insert(layer.digest.clone(), key.clone());
        self.layers.insert(key, layer);
    }

    pub fn has_layer(&self, package: &str, version: &str, arch: &str) -> bool {
        self.get_layer(package, version, arch).is_some()
    }
}

pub struct LayerBuilder {
    cache: LayerCache,
    cache_dir: PathBuf,
    xbps_cache: PathBuf,
}

impl LayerBuilder {
    pub fn new(cache_dir: PathBuf, xbps_cache: PathBuf) -> Result<Self> {
        let cache = LayerCache::new(&cache_dir)?;
        fs::create_dir_all(&cache_dir)?;
        fs::create_dir_all(&xbps_cache)?;
        Ok(Self { cache, cache_dir, xbps_cache })
    }

    pub fn build_package_layer(&mut self, package: &str, version: &str, arch: &str) -> Result<CachedLayer> {
        if let Some(existing) = self.cache.get_layer(package, version, arch) {
            println!("Layer for {}-{} ({}) already cached", package, version, arch);
            return Ok(existing.clone());
        }

        println!("Building layer for {}-{} ({})", package, version, arch);

        let layer_dir = self.cache_dir.join("layers").join(format!("{}-{}-{}", package, version, arch));
        fs::create_dir_all(&layer_dir)?;

        let destdir = layer_dir.join("destdir");
        fs::create_dir_all(&destdir)?;

        let mut cmd = Command::new("xbps-install");
        cmd.args([
            "-S", "-y", "-r", destdir.to_str().unwrap(),
            "--repository", &format!("https://repo.voidlinux.eu/current/{}", arch),
            package
        ]);
        
        let status = cmd.status().context("Failed to install package")?;
        if !status.success() {
            anyhow::bail!("xbps-install failed for {}", package);
        }

        let layer = self.create_layer_from_destdir(&destdir, package, version, arch)?;
        self.cache.add_layer(layer.clone());
        self.cache.save(&self.cache_dir)?;
        
        Ok(layer)
    }

    fn create_layer_from_destdir(&self, destdir: &Path, package: &str, version: &str, arch: &str) -> Result<CachedLayer> {
        let mut files = Vec::new();
        let mut total_size = 0u64;
        let mut hasher = Sha256::new();

        for entry in walkdir::WalkDir::new(destdir).into_iter().filter_map(|e| e.ok()) {
            if entry.file_type().is_file() {
                let path = entry.path().strip_prefix(destdir).unwrap().to_string_lossy().to_string();
                let metadata = entry.metadata()?;
                let size = metadata.len();
                total_size += size;

                let content = fs::read(entry.path())?;
                hasher.update(&content);
                let file_hash = format!("{:x}", Sha256::digest(&content));
                
                #[cfg(unix)]
                let mode = {
                    use std::os::unix::fs::MetadataExt;
                    metadata.mode()
                };
                #[cfg(not(unix))]
                let mode = 0o644;

                files.push(LayerFile {
                    path,
                    size,
                    sha256: file_hash,
                    mode,
                });
            }
        }

        let digest = format!("sha256:{:x}", hasher.finalize());
        
        let layer = CachedLayer {
            package_name: package.to_string(),
            package_version: version.to_string(),
            architecture: arch.to_string(),
            digest: digest.clone(),
            size: total_size,
            created: chrono::Utc::now().to_rfc3339(),
            dependencies: self.get_package_dependencies(package, arch)?,
            files,
        };

        self.create_tar_layer(&layer, destdir)?;
        
        Ok(layer)
    }

    fn create_tar_layer(&self, layer: &CachedLayer, destdir: &Path) -> Result<()> {
        let layer_tar = self.cache_dir.join("layers").join(format!("{}.tar", layer.digest));
        let mut cmd = Command::new("tar");
        cmd.args(["-cf", layer_tar.to_str().unwrap(), "-C", destdir.to_str().unwrap(), "."]);
        let status = cmd.status()?;
        if !status.success() {
            anyhow::bail!("Failed to create layer tarball");
        }
        
        let mut cmd = Command::new("gzip");
        cmd.args(["-f", layer_tar.to_str().unwrap()]);
        cmd.status()?;
        
        Ok(())
    }

    fn get_package_dependencies(&self, package: &str, arch: &str) -> Result<Vec<String>> {
        let mut cmd = Command::new("xbps-query");
        cmd.args(["-x", "-r", self.xbps_cache.join(arch).to_str().unwrap(), package]);
        let output = cmd.output()?;
        let deps = String::from_utf8_lossy(&output.stdout);
        Ok(deps.lines().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect())
    }

    pub fn build_multi_layer_image(&mut self, packages: &[(&str, &str)], arch: &str, output_tag: &str) -> Result<()> {
        let mut dockerfile = String::from("# Multi-layer image from xbps packages\n");
        
        for (package, version) in packages {
            let layer = self.build_package_layer(package, version, arch)?;
            dockerfile.push_str(&format!("FROM scratch AS {}-layer\n", package));
            dockerfile.push_str(&format!("ADD {}.tar.gz /\n\n", layer.digest));
        }
        
        dockerfile.push_str("FROM voidlinux/voidlinux:latest\n");
        for (package, _) in packages {
            dockerfile.push_str(&format!("COPY --from={}-layer / /\n", package));
        }
        
        let df_path = self.cache_dir.join("Dockerfile.multi");
        fs::write(&df_path, dockerfile)?;
        
        let mut cmd = Command::new("docker");
        cmd.args(["build", "-t", output_tag, "-f", df_path.to_str().unwrap(), self.cache_dir.to_str().unwrap()]);
        let status = cmd.status()?;
        if !status.success() {
            anyhow::bail!("Multi-layer build failed");
        }
        
        Ok(())
    }

    pub fn export_layer(&self, package: &str, version: &str, arch: &str, output: &Path) -> Result<()> {
        if let Some(layer) = self.cache.get_layer(package, version, arch) {
            let layer_tar = self.cache_dir.join("layers").join(format!("{}.tar.gz", layer.digest));
            fs::copy(&layer_tar, output)?;
        } else {
            anyhow::bail!("Layer not found");
        }
        Ok(())
    }

    pub fn import_layer(&mut self, package: &str, version: &str, arch: &str, input: &Path) -> Result<()> {
        let content = fs::read(input)?;
        let mut hasher = Sha256::new();
        hasher.update(&content);
        let digest = format!("sha256:{:x}", hasher.finalize());
        
        let layer_tar = self.cache_dir.join("layers").join(format!("{}.tar.gz", digest));
        fs::write(&layer_tar, content)?;
        
        let mut cmd = Command::new("tar");
        cmd.args(["-tzf", layer_tar.to_str().unwrap()]);
        let output = cmd.output()?;
        let files: Vec<String> = String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        
        let layer = CachedLayer {
            package_name: package.to_string(),
            package_version: version.to_string(),
            architecture: arch.to_string(),
            digest,
            size: content.len() as u64,
            created: chrono::Utc::now().to_rfc3339(),
            dependencies: vec![],
            files: files.into_iter().map(|path| LayerFile {
                path,
                size: 0,
                sha256: String::new(),
                mode: 0o644,
            }).collect(),
        };
        
        self.cache.add_layer(layer);
        self.cache.save(&self.cache_dir)?;
        
        Ok(())
    }
}

pub fn create_base_layers(cache_dir: &Path, arches: &[&str]) -> Result<()> {
    let base_packages = [
        ("musl", "1.2.4"),
        ("busybox", "1.36.1"),
        ("ca-certificates", "20230110"),
        ("tzdata", "2023c"),
    ];
    
    for arch in arches {
        let mut builder = LayerBuilder::new(
            cache_dir.to_path_buf(),
            PathBuf::from("/var/cache/xbps")
        )?;
        
        for (pkg, ver) in &base_packages {
            builder.build_package_layer(pkg, ver, arch)?;
        }
    }
    
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_cache_creation() {
        let dir = tempdir().unwrap();
        let cache = LayerCache::new(dir.path()).unwrap();
        assert!(cache.layers.is_empty());
    }

    #[test]
    fn test_layer_key() {
        let layer = CachedLayer {
            package_name: "test".to_string(),
            package_version: "1.0".to_string(),
            architecture: "x86_64".to_string(),
            digest: "sha256:abc".to_string(),
            size: 100,
            created: "2023-01-01".to_string(),
            dependencies: vec![],
            files: vec![],
        };
        let key = format!("{}-{}-{}", layer.package_name, layer.package_version, layer.architecture);
        assert_eq!(key, "test-1.0-x86_64");
    }
}