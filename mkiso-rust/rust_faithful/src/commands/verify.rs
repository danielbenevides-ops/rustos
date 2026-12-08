//! Verify command

use std::path::PathBuf;
use crate::config::Config;
use crate::error::Result;
use crate::iso::verify_iso;

pub fn execute(config: &Config, iso: &PathBuf) -> Result<()> {
    verify_iso(iso)?;
    Ok(())
}