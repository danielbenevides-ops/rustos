//! OCI Builder Configuration

use std::path::PathBuf;
use anyhow::Result;
use tracing::info;

/// OCI Builder configuration
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct OciBuilderConfig {
    pub xbps: XbpsConfig,
    pub output: OutputConfig,
    pub build: BuildConfig,
    pub runit: RunitConfig,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct XbpsConfig {
    pub arch: String,
    pub repository: String,
    pub cachedir: PathBuf,
    pub keysdir: PathBuf,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct OutputConfig {
    pub directory: PathBuf,
    pub format: ImageFormat,
    pub compress: bool,
    pub compression_level: u32,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub enum ImageFormat {
    Oci,
    Docker,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct BuildConfig {
    pub work_dir: PathBuf,
    pub default_packages: Vec<String>,
    pub timeout: u64,
    pub parallel: usize,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct RunitConfig {
    pub enabled: bool,
    pub sv_dir: PathBuf,
    pub service_dir: PathBuf,
}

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
                format: ImageFormat::Oci,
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
    info!("Loaded OCI builder config from {:?}", path);
    Ok(config)
}

/// Save OCI builder configuration to file
pub fn save_config(config: &OciBuilderConfig, path: &PathBuf) -> Result<()> {
    let content = toml::to_string_pretty(config)?;
    std::fs::write(path, content)?;
    info!("Saved OCI builder config to {:?}", path);
    Ok(())
}

/// Generate default OCI builder configuration
pub fn generate_default_config() -> String {
    let config = OciBuilderConfig::default();
    toml::to_string_pretty(&config).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = OciBuilderConfig::default();
        assert_eq!(config.xbps.arch, "x86_64-musl");
        assert!(config.build.default_packages.contains(&"base-files".to_string()));
    }
}