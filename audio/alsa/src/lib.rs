//! RustOS ALSA Integration
//!
//! Provides Rust bindings for ALSA, UCM configuration, and HDA codec support.

pub mod config;
pub mod device;
pub mod error;
pub mod hda;
pub mod mixer;
pub mod pcm;
pub mod seq;
pub mod ucm;

pub use alsa::{Direction, ValueOr};
pub use error::{Error, Result};

/// Initialize ALSA subsystem
pub fn init() -> Result<()> {
    // ALSA doesn't require explicit initialization
    Ok(())
}

/// Get ALSA library version
pub fn version() -> (i32, i32, i32) {
    let (major, minor, patch) = alsa::version();
    (major, minor, patch)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_init() {
        assert!(init().is_ok());
    }

    #[test]
    fn test_version() {
        let (major, minor, patch) = version();
        assert!(major > 0);
    }
}