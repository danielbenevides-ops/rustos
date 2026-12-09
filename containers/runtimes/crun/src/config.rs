//! crun Configuration

use std::path::PathBuf;
use anyhow::Result;
use tracing::info;

/// Load crun configuration from file
pub fn load_config(path: &PathBuf) -> Result<crate::CrunConfig> {
    let content = std::fs::read_to_string(path)?;
    let config: crate::CrunConfig = toml::from_str(&content)?;
    info!("Loaded crun config from {:?}", path);
    Ok(config)
}

/// Save crun configuration to file
pub fn save_config(config: &crate::CrunConfig, path: &PathBuf) -> Result<()> {
    let content = toml::to_string_pretty(config)?;
    std::fs::write(path, content)?;
    info!("Saved crun config to {:?}", path);
    Ok(())
}

/// Generate default crun configuration
pub fn generate_default_config() -> String {
    let config = crate::CrunConfig::default();
    toml::to_string_pretty(&config).unwrap()
}

/// Generate crun configuration for rootless operation
pub fn generate_rootless_config() -> String {
    let mut config = crate::CrunConfig::default();
    config.rootless = true;
    config.systemd_cgroup = false;
    config.no_new_keyring = true;
    config.cgroup_manager = "cgroupfs".to_string();
    toml::to_string_pretty(&config).unwrap()
}

/// Generate crun configuration for systemd cgroup
pub fn generate_systemd_config() -> String {
    let mut config = crate::CrunConfig::default();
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
        assert!(config_str.contains("crun"));
        assert!(config_str.contains("rootless"));
    }

    #[test]
    fn test_generate_rootless_config() {
        let config_str = generate_rootless_config();
        assert!(config_str.contains("rootless = true"));
        assert!(config_str.contains("systemd_cgroup = false"));
    }
}