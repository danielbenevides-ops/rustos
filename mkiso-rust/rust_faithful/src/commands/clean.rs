//! Clean command

use crate::config::Config;
use crate::error::Result;
use std::path::PathBuf;

pub fn execute(config: &Config, temp_dir: &Option<PathBuf>) -> Result<()> {
    let temp = temp_dir
        .clone()
        .unwrap_or_else(|| config.global.temp_dir.clone());

    if temp.exists() {
        println!("Cleaning temporary directory: {}", temp.display());
        std::fs::remove_dir_all(&temp)?;
        println!("Done!");
    } else {
        println!("Temporary directory does not exist: {}", temp.display());
    }

    Ok(())
}
