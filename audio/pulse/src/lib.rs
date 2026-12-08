//! RustOS PulseAudio Integration
//!
//! Provides Rust bindings for PulseAudio and PipeWire-Pulse compatibility module.

pub mod client;
pub mod config;
pub mod context;
pub mod error;
pub mod mainloop;
pub mod sample;
pub mod stream;
pub mod volume;

pub use error::{Error, Result};
pub use libpulse_binding::context::Context;
pub use libpulse_binding::mainloop::Mainloop;
pub use libpulse_binding::sample::SampleSpec;
pub use libpulse_binding::volume::Volume;

/// Initialize PulseAudio
pub fn init() -> Result<()> {
    Ok(())
}

/// Get PulseAudio library version
pub fn version() -> String {
    libpulse_binding::version::get_library_version().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_init() {
        assert!(init().is_ok());
    }
}