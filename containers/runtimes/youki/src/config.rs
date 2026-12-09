//! youki Configuration

use std::path::PathBuf;
use anyhow::Result;
use tracing::info;

/// Load youki configuration from file
pub fn load_config(path: &PathBuf) -> Result<crate::YoukiConfig> {
    let content = std::fs::read_to_string(path)?;
    let config: crate::YoukiConfig = toml::from_str(&content)?;
    info!("Loaded youki config from {:?}", path);
    Ok(config)
}

/// Save youki configuration to file
pub fn save_config(config: &crate::YoukiConfig, path: &PathBuf) -> Result<()> {
    let content = toml::to_string_pretty(config)?;
    std::fs::write(path, content)?;
    info!("Saved youki config to {:?}", path);
    Ok(())
}

/// Generate default youki configuration
pub fn generate_default_config() -> String {
    let config = crate::YoukiConfig::default();
    toml::to_string_pretty(&config).unwrap()
}

/// Generate youki configuration for rootless operation
pub fn generate_rootless_config() -> String {
    let mut config = crate::YoukiConfig::default();
    config.rootless = true;
    config.systemd_cgroup = false;
    config.cgroup_manager = "cgroupfs".to_string();
    toml::to_string_pretty(&config).unwrap()
}

/// Generate youki configuration for systemd cgroup
pub fn generate_systemd_config() -> String {
    let mut config = crate::YoukiConfig::default();
    config.systemd_cgroup = true;
    config.cgroup_manager = "systemd".to_string();
    toml::to_string_pretty(&config).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_default_config() {
        let config_str = generate_default_config();
        assert!(config_str.contains("youki"));
        assert!(config_str.contains("rootless"));
    }

    #[test]
    fn test_generate_rootless_config() {
        let config_str = generate_rootless_config();
        assert!(config_str.contains("rootless = true"));
        assert!(config_str.contains("systemd_cgroup = false"));
    }
}