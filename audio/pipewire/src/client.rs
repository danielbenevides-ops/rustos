//! PipeWire client wrapper

use pipewire::client::Client;
use pipewire::properties::Properties;
use std::collections::HashMap;

use crate::error::{Error, Result};

/// RustOS PipeWire client wrapper
pub struct PipeWireClient {
    inner: Client,
    properties: Properties,
}

impl PipeWireClient {
    /// Create a new PipeWire client
    pub fn new(name: &str) -> Result<Self> {
        let properties = Properties::new()?;
        properties.set(pipewire::keys::APP_NAME, name);
        properties.set(pipewire::keys::MEDIA_TYPE, "Audio");
        properties.set(pipewire::keys::MEDIA_CATEGORY, "Capture");

        let inner = Client::new(properties.clone())?;
        Ok(Self { inner, properties })
    }

    /// Create client with custom properties
    pub fn with_properties(props: HashMap<String, String>) -> Result<Self> {
        let properties = Properties::new()?;
        for (k, v) in props {
            properties.set(k.as_str(), v.as_str());
        }
        let inner = Client::new(properties.clone())?;
        Ok(Self { inner, properties })
    }

    /// Get the underlying PipeWire client
    pub fn inner(&self) -> &Client {
        &self.inner
    }

    /// Get mutable reference to inner client
    pub fn inner_mut(&mut self) -> &mut Client {
        &mut self.inner
    }

    /// Connect to PipeWire server
    pub fn connect(&self) -> Result<()> {
        self.inner.connect()?;
        Ok(())
    }

    /// Disconnect from PipeWire server
    pub fn disconnect(&self) -> Result<()> {
        self.inner.disconnect()?;
        Ok(())
    }

    /// Get client ID
    pub fn id(&self) -> u32 {
        self.inner.id()
    }

    /// Get client properties
    pub fn properties(&self) -> &Properties {
        &self.properties
    }

    /// Update client properties
    pub fn update_properties(&mut self, props: HashMap<String, String>) -> Result<()> {
        for (k, v) in props {
            self.properties.set(k.as_str(), v.as_str());
        }
        self.inner.update_properties(&self.properties)?;
        Ok(())
    }
}

impl Drop for PipeWireClient {
    fn drop(&mut self) {
        let _ = self.disconnect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_client_creation() {
        let client = PipeWireClient::new("test-client");
        assert!(client.is_ok());
    }
}