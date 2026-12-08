//! RustOS PipeWire Integration
//!
//! Provides Rust bindings for PipeWire and a Rust-based session manager alternative.

pub mod client;
pub mod config;
pub mod context;
pub mod core;
pub mod error;
pub mod module;
pub mod registry;
pub mod session;
pub mod stream;

pub use error::{Error, Result};
pub use pipewire::main_loop::MainLoop;
pub use pipewire::context::Context;
pub use pipewire::core::Core;
pub use pipewire::registry::Registry;
pub use pipewire::stream::Stream;
pub use spa::pod::Pod;

/// Initialize PipeWire context and main loop
pub fn init() -> Result<(MainLoop, Context)> {
    let main_loop = MainLoop::new()?;
    let context = Context::new(&main_loop)?;
    Ok((main_loop, context))
}

/// Connect to PipeWire server
pub fn connect(context: &Context) -> Result<Core> {
    let core = context.connect(None)?;
    Ok(core)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_init() {
        let result = init();
        assert!(result.is_ok());
    }
}