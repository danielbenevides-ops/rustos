//! Generate default configuration command

use std::fs;
use crate::config::Config;
use crate::error::Result;

/// Generate default configuration file
pub fn generate_config(_config: &Config, output: &std::path::Path) -> Result<()> {
    let default_config = Config::default();
    let toml = toml::to_string_pretty(&default_config)
        .map_err(|e| crate::error::MkisoError::Serialization(e))?;
    
    fs::write(output, toml)
        .map_err(|e| crate::error::MkisoError::Io(e))?;
    
    println!("Generated default configuration: {}", output.display());
    Ok(())
}