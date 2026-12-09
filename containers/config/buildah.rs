//! Buildah Configuration

use std::path::PathBuf;
use anyhow::Result;
use serde::{Deserialize, Serialize};

/// Buildah configuration
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct BuildahConfig {
    pub xbps_src_dir: PathBuf,
    pub xbps_arch: String,
    pub buildah_format: String,
    pub output_registry: String,
    pub containerfile_dir: PathBuf,
    pub default_base_image: String,
    pub push_by_default: bool,
}

impl Default for BuildahConfig {
    fn default() -> Self {
        Self {
            xbps_src_dir: "/home/user/void-packages".into(),
            xbps_arch: "x86_64-musl".to_string(),
            buildah_format: "oci".to_string(),
            output_registry: "localhost:5000".to_string(),
            containerfile_dir: "/home/user/containerfiles".into(),
            default_base_image: "rustos/distroless-musl-busybox:latest".to_string(),
            push_by_default: false,
        }
    }
}

/// Load Buildah configuration from file
pub fn load_config(path: &PathBuf) -> Result<BuildahConfig> {
    let content = std::fs::read_to_string(path)?;
    let config: BuildahConfig = toml::from_str(&content)?;
    Ok(config)
}

/// Save Buildah configuration to file
pub fn save_config(config: &BuildahConfig, path: &PathBuf) -> Result<()> {
    let content = toml::to_string_pretty(config)?;
    std::fs::write(path, content)?;
    Ok(())
}

/// Generate default Buildah configuration
pub fn generate_default_config() -> String {
    let config = BuildahConfig::default();
    toml::to_string_pretty(&config).unwrap()
}