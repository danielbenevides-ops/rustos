//! Clean temporary files command

use std::fs;
use std::path::Path;
use crate::error::Result;

/// Clean temporary files
pub fn clean_temp(temp_dir: &Option<std::path::PathBuf>) -> Result<()> {
    let temp = temp_dir.clone().unwrap_or_else(|| std::env::temp_dir().join("mkiso"));
    
    if temp.exists() {
        println!("Cleaning temporary directory: {}", temp.display());
        fs::remove_dir_all(&temp)
            .map_err(|e| crate::error::MkisoError::Io(e))?;
        println!("Temporary directory cleaned");
    } else {
        println!("Temporary directory does not exist: {}", temp.display());
    }
    
    Ok(())
}