//! RustOS Bluetooth Audio Integration
//!
//! Provides BlueZ integration, A2DP, HFP/HSP profiles for Bluetooth audio.

pub mod bluez;
pub mod a2dp;
pub mod hfp;
pub mod hsp;
pub mod codec;
pub mod device;
pub mod error;
pub mod manager;
pub mod profile;

pub use error::{Error, Result};

/// Initialize Bluetooth audio subsystem
pub fn init() -> Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_init() {
        assert!(init().is_ok());
    }
}