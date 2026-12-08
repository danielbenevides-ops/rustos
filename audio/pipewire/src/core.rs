//! PipeWire core wrapper

use pipewire::core::Core;
use pipewire::registry::Registry;
use pipewire::properties::Properties;
use std::sync::Arc;

use crate::error::{Error, Result};
use crate::registry::PipeWireRegistry;

/// RustOS PipeWire core wrapper
pub struct PipeWireCore {
    inner: Core,
    registry: Arc<PipeWireRegistry>,
}

impl PipeWireCore {
    /// Create a new core from a connected context
    pub fn new(core: Core) -> Result<Self> {
        let registry = Arc::new(PipeWireRegistry::new(core.get_registry()?));
        Ok(Self { inner: core, registry })
    }

    /// Get the underlying PipeWire core
    pub fn inner(&self) -> &Core {
        &self.inner
    }

    /// Get the registry
    pub fn registry(&self) -> &PipeWireRegistry {
        &self.registry
    }

    /// Get core ID
    pub fn id(&self) -> u32 {
        self.inner.id()
    }

    /// Create a new object on the server
    pub fn create_object(
        &self,
        factory_name: &str,
        properties: &Properties,
    ) -> Result<u32> {
        let id = self.inner.create_object(factory_name, properties, 0)?;
        Ok(id)
    }

    /// Destroy an object
    pub fn destroy_object(&self, id: u32) -> Result<()> {
        self.inner.destroy_object(id)?;
        Ok(())
    }

    /// Get core info
    pub fn info(&self) -> Result<pipewire::core::Info> {
        let info = self.inner.info()?;
        Ok(info)
    }

    /// Ping the server
    pub fn ping(&self, seq: u32) -> Result<()> {
        self.inner.ping(seq)?;
        Ok(())
    }

    /// Sync with the server
    pub fn sync(&self, seq: u32) -> Result<()> {
        self.inner.sync(seq)?;
        Ok(())
    }

    /// Add a listener for core events
    pub fn add_listener(&self) -> Result<pipewire::core::Listener> {
        let listener = self.inner.add_listener()?;
        Ok(listener)
    }
}

impl Drop for PipeWireCore {
    fn drop(&mut self) {
        // Core is dropped when context is dropped
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::PipeWireContext;

    #[test]
    fn test_core_creation() {
        let ctx = PipeWireContext::new().unwrap();
        let core = ctx.connect().unwrap();
        let pw_core = PipeWireCore::new(core);
        assert!(pw_core.is_ok());
    }
}