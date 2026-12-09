//! OCI Builder Configuration

use std::path::PathBuf;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use crate::oci_builder::config::{OciBuilderConfig, XbpsConfig, OutputConfig, BuildConfig, RunitConfig};

impl Default for OciBuilderConfig {
    fn default() -> Self {
        Self {
            xbps: XbpsConfig {
                arch: "x86_64-musl".to_string(),
                repository: "https://repo-default.voidlinux.org/current".to_string(),
                cachedir: "/var/cache/xbps".into(),
                keysdir: "/var/db/xbps/keys".into(),
            },
            output: OutputConfig {
                directory: "/var/lib/containers/storage/oci-images".into(),
                format: crate::oci_builder::config::ImageFormat::Oci,
                compress: true,
                compression_level: 3,
            },
            build: BuildConfig {
                work_dir: "/var/tmp/oci-build".into(),
                default_packages: vec![
                    "base-files".to_string(),
                    "busybox".to_string(),
                    "musl".to_string(),
                    "ca-certificates".to_string(),
                    "tzdata".to_string(),
                ],
                timeout: 3600,
                parallel: 4,
            },
            runit: RunitConfig {
                enabled: true,
                sv_dir: "/etc/runit/sv".into(),
                service_dir: "/run/runit/service".into(),
            },
        }
    }
}

/// Load OCI builder configuration from file
pub fn load_config(path: &PathBuf) -> Result<OciBuilderConfig> {
    let content = std::fs::read_to_string(path)?;
    let config: OciBuilderConfig = toml::from_str(&content)?;
    Ok(config)
}

/// Save OCI builder configuration to file
pub fn save_config(config: &OciBuilderConfig, path: &PathBuf) -> Result<()> {
    let content = toml::to_string_pretty(config)?;
    std::fs::write(path, content)?;
    Ok(())
}

/// Generate default OCI builder configuration
pub fn generate_default_config() -> String {
    let config = OciBuilderConfig::default();
    toml::to_string_pretty(&config).unwrap()
}