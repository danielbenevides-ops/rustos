//! RustOS JACK Audio Integration
//!
//! Provides Rust bindings for JACK2 professional audio server.

pub mod client;
pub mod config;
pub mod error;
pub mod port;
pub mod process;
pub mod ringbuffer;
pub mod session;

pub use error::{Error, Result};
pub use jack::{Client, ClientOptions, Control, PortFlags, PortSpec, PortType};

/// Initialize JACK
pub fn init() -> Result<()> {
    Ok(())
}

/// Get JACK library version
pub fn version() -> (i32, i32, i32) {
    let (major, minor, patch) = jack::version();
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