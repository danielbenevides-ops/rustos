//! Verify command

use crate::config::Config;
use crate::error::Result;
use crate::iso::verify_iso;
use std::path::PathBuf;

pub fn execute(config: &Config, iso: &PathBuf) -> Result<()> {
    verify_iso(iso)?;
    Ok(())
}
