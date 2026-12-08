//! Generate config command

use std::path::PathBuf;
use crate::config::Config;
use crate::error::Result;

pub fn execute(config: &Config, output: &PathBuf) -> Result<()> {
    let toml = toml::to_string_pretty(config)
        .map_err(|e| crate::error::MkisoError::Config(format!("Failed to serialize config: {}", e)))?;
    
    std::fs::write(output, toml)
        .map_err(|e| crate::error::MkisoError::Io(e))?;
    
    println!("Configuration written to: {}", output.display());
    Ok(())
}