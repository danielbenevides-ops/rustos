//! CRI-O Configuration

use std::path::PathBuf;
use anyhow::Result;
use tracing::info;

/// Load CRI-O configuration from file
pub fn load_config(path: &PathBuf) -> Result<crate::CrioConfig> {
    let content = std::fs::read_to_string(path)?;
    let config: crate::CrioConfig = toml::from_str(&content)?;
    info!("Loaded CRI-O config from {:?}", path);
    Ok(config)
}

/// Save CRI-O configuration to file
pub fn save_config(config: &crate::CrioConfig, path: &PathBuf) -> Result<()> {
    let content = toml::to_string_pretty(config)?;
    std::fs::write(path, content)?;
    info!("Saved CRI-O config to {:?}", path);
    Ok(())
}

/// Generate default CRI-O configuration file
pub fn generate_default_config() -> String {
    let config = crate::CrioConfig::default();
    toml::to_string_pretty(&config).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_default_config() {
        let config_str = generate_default_config();
        assert!(config_str.contains("crun"));
        assert!(config_str.contains("youki"));
        assert!(config_str.contains("wasmtime"));
    }
}