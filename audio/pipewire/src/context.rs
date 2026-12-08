//! PipeWire context management

use pipewire::context::Context;
use pipewire::main_loop::MainLoop;
use pipewire::properties::Properties;
use std::sync::Arc;

use crate::error::{Error, Result};

/// Managed PipeWire context with main loop
pub struct PipeWireContext {
    main_loop: MainLoop,
    context: Context,
    properties: Properties,
}

impl PipeWireContext {
    /// Create a new PipeWire context with main loop
    pub fn new() -> Result<Self> {
        let main_loop = MainLoop::new()?;
        let properties = Properties::new()?;
        properties.set(pipewire::keys::CONTEXT_NAME, "rustos-audio");

        let context = Context::new(&main_loop)?;
        context.load_module("libpipewire-module-rt", None, &properties)?;
        context.load_module("libpipewire-module-metadata", None, &properties)?;

        Ok(Self {
            main_loop,
            context,
            properties,
        })
    }

    /// Create context with custom properties
    pub fn with_properties(props: Properties) -> Result<Self> {
        let main_loop = MainLoop::new()?;
        let context = Context::new(&main_loop)?;
        context.load_module("libpipewire-module-rt", None, &props)?;
        context.load_module("libpipewire-module-metadata", None, &props)?;

        Ok(Self {
            main_loop,
            context,
            properties: props,
        })
    }

    /// Get the main loop
    pub fn main_loop(&self) -> &MainLoop {
        &self.main_loop
    }

    /// Get mutable reference to main loop
    pub fn main_loop_mut(&mut self) -> &mut MainLoop {
        &mut self.main_loop
    }

    /// Get the PipeWire context
    pub fn context(&self) -> &Context {
        &self.context
    }

    /// Get context properties
    pub fn properties(&self) -> &Properties {
        &self.properties
    }

    /// Connect to PipeWire server
    pub fn connect(&self) -> Result<pipewire::core::Core> {
        let core = self.context.connect(None)?;
        Ok(core)
    }

    /// Run the main loop
    pub fn run(&self) -> Result<()> {
        self.main_loop.run()?;
        Ok(())
    }

    /// Quit the main loop
    pub fn quit(&self) {
        self.main_loop.quit();
    }

    /// Add a timeout to the main loop
    pub fn add_timeout(
        &self,
        duration: std::time::Duration,
        callback: impl FnMut() -> bool + Send + 'static,
    ) -> Result<pipewire::main_loop::Timeout> {
        let timeout = self.main_loop.add_timeout(duration, callback)?;
        Ok(timeout)
    }

    /// Add an idle callback to the main loop
    pub fn add_idle(&self, callback: impl FnMut() -> bool + Send + 'static) -> Result<pipewire::main_loop::Idle> {
        let idle = self.main_loop.add_idle(callback)?;
        Ok(idle)
    }
}

impl Default for PipeWireContext {
    fn default() -> Self {
        Self::new().expect("Failed to create default PipeWire context")
    }
}

/// Shared context for multi-threaded access
pub type SharedContext = Arc<PipeWireContext>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_context_creation() {
        let ctx = PipeWireContext::new();
        assert!(ctx.is_ok());
    }
}