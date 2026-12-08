//! PipeWire registry wrapper for device/node management

use pipewire::registry::{Registry, RegistryListener};
use pipewire::properties::Properties;
use pipewire::spa::pod::Pod;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::error::{Error, Result};

/// Device information from registry
#[derive(Debug, Clone)]
pub struct DeviceInfo {
    pub id: u32,
    pub name: String,
    pub description: String,
    pub properties: Properties,
    pub params: Vec<ParamInfo>,
}

/// Node information from registry
#[derive(Debug, Clone)]
pub struct NodeInfo {
    pub id: u32,
    pub name: String,
    pub media_class: String,
    pub properties: Properties,
    pub params: Vec<ParamInfo>,
}

/// Port information from registry
#[derive(Debug, Clone)]
pub struct PortInfo {
    pub id: u32,
    pub node_id: u32,
    pub name: String,
    pub direction: PortDirection,
    pub properties: Properties,
    pub params: Vec<ParamInfo>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PortDirection {
    Input,
    Output,
}

/// Parameter information
#[derive(Debug, Clone)]
pub struct ParamInfo {
    pub id: u32,
    pub type_: String,
    pub flags: u32,
    pub pod: Option<Pod>,
}

/// Registry event types
#[derive(Debug, Clone)]
pub enum RegistryEvent {
    GlobalAdded {
        id: u32,
        type_: String,
        version: u32,
        properties: Properties,
    },
    GlobalRemoved {
        id: u32,
    },
    DeviceAdded(DeviceInfo),
    DeviceRemoved(u32),
    NodeAdded(NodeInfo),
    NodeRemoved(u32),
    PortAdded(PortInfo),
    PortRemoved(u32),
}

/// Callback type for registry events
pub type RegistryCallback = Box<dyn Fn(RegistryEvent) + Send + Sync>;

/// PipeWire registry wrapper with event handling
pub struct PipeWireRegistry {
    inner: Registry,
    devices: Arc<Mutex<HashMap<u32, DeviceInfo>>>,
    nodes: Arc<Mutex<HashMap<u32, NodeInfo>>>,
    ports: Arc<Mutex<HashMap<u32, PortInfo>>>,
    callbacks: Arc<Mutex<Vec<RegistryCallback>>>,
}

impl PipeWireRegistry {
    /// Create a new registry wrapper
    pub fn new(registry: Registry) -> Self {
        let devices = Arc::new(Mutex::new(HashMap::new()));
        let nodes = Arc::new(Mutex::new(HashMap::new()));
        let ports = Arc::new(Mutex::new(HashMap::new()));
        let callbacks = Arc::new(Mutex::new(Vec::new()));

        let mut wrapper = Self {
            inner: registry,
            devices: devices.clone(),
            nodes: nodes.clone(),
            ports: ports.clone(),
            callbacks: callbacks.clone(),
        };

        wrapper.setup_listener();
        wrapper
    }

    /// Set up registry listener
    fn setup_listener(&mut self) {
        let devices = self.devices.clone();
        let nodes = self.nodes.clone();
        let ports = self.ports.clone();
        let callbacks = self.callbacks.clone();

        let _listener = self.inner.add_listener_local()
            .global(move |id, permissions, type_, version, props| {
                let props = Properties::from_raw(props).unwrap_or_default();

                // Notify callbacks
                let event = RegistryEvent::GlobalAdded {
                    id,
                    type_: type_.to_string(),
                    version,
                    properties: props.clone(),
                };
                for cb in callbacks.lock().unwrap().iter() {
                    cb(event.clone());
                }

                // Track devices, nodes, ports
                match type_ {
                    "device" => {
                        let info = DeviceInfo {
                            id,
                            name: props.get(pipewire::keys::DEVICE_NAME).unwrap_or("").to_string(),
                            description: props.get(pipewire::keys::DEVICE_DESCRIPTION).unwrap_or("").to_string(),
                            properties: props.clone(),
                            params: Vec::new(),
                        };
                        devices.lock().unwrap().insert(id, info.clone());
                        for cb in callbacks.lock().unwrap().iter() {
                            cb(RegistryEvent::DeviceAdded(info));
                        }
                    }
                    "node" => {
                        let info = NodeInfo {
                            id,
                            name: props.get(pipewire::keys::NODE_NAME).unwrap_or("").to_string(),
                            media_class: props.get(pipewire::keys::MEDIA_CLASS).unwrap_or("").to_string(),
                            properties: props.clone(),
                            params: Vec::new(),
                        };
                        nodes.lock().unwrap().insert(id, info.clone());
                        for cb in callbacks.lock().unwrap().iter() {
                            cb(RegistryEvent::NodeAdded(info));
                        }
                    }
                    "port" => {
                        let direction = if props.get(pipewire::keys::PORT_DIRECTION) == Some("in") {
                            PortDirection::Input
                        } else {
                            PortDirection::Output
                        };
                        let info = PortInfo {
                            id,
                            node_id: props.get(pipewire::keys::NODE_ID).and_then(|s| s.parse().ok()).unwrap_or(0),
                            name: props.get(pipewire::keys::PORT_NAME).unwrap_or("").to_string(),
                            direction,
                            properties: props.clone(),
                            params: Vec::new(),
                        };
                        ports.lock().unwrap().insert(id, info.clone());
                        for cb in callbacks.lock().unwrap().iter() {
                            cb(RegistryEvent::PortAdded(info));
                        }
                    }
                    _ => {}
                }
            })
            .global_remove(move |id| {
                // Notify callbacks
                let event = RegistryEvent::GlobalRemoved { id };
                for cb in callbacks.lock().unwrap().iter() {
                    cb(event.clone());
                }

                // Remove from tracking
                if devices.lock().unwrap().remove(&id).is_some() {
                    for cb in callbacks.lock().unwrap().iter() {
                        cb(RegistryEvent::DeviceRemoved(id));
                    }
                }
                if nodes.lock().unwrap().remove(&id).is_some() {
                    for cb in callbacks.lock().unwrap().iter() {
                        cb(RegistryEvent::NodeRemoved(id));
                    }
                }
                if ports.lock().unwrap().remove(&id).is_some() {
                    for cb in callbacks.lock().unwrap().iter() {
                        cb(RegistryEvent::PortRemoved(id));
                    }
                }
            })
            .register();
    }

    /// Register a callback for registry events
    pub fn on_event<F>(&self, callback: F)
    where
        F: Fn(RegistryEvent) + Send + Sync + 'static,
    {
        self.callbacks.lock().unwrap().push(Box::new(callback));
    }

    /// Get all devices
    pub fn devices(&self) -> Vec<DeviceInfo> {
        self.devices.lock().unwrap().values().cloned().collect()
    }

    /// Get device by ID
    pub fn device(&self, id: u32) -> Option<DeviceInfo> {
        self.devices.lock().unwrap().get(&id).cloned()
    }

    /// Get all nodes
    pub fn nodes(&self) -> Vec<NodeInfo> {
        self.nodes.lock().unwrap().values().cloned().collect()
    }

    /// Get node by ID
    pub fn node(&self, id: u32) -> Option<NodeInfo> {
        self.nodes.lock().unwrap().get(&id).cloned()
    }

    /// Get nodes by media class
    pub fn nodes_by_media_class(&self, media_class: &str) -> Vec<NodeInfo> {
        self.nodes
            .lock()
            .unwrap()
            .values()
            .filter(|n| n.media_class == media_class)
            .cloned()
            .collect()
    }

    /// Get all ports
    pub fn ports(&self) -> Vec<PortInfo> {
        self.ports.lock().unwrap().values().cloned().collect()
    }

    /// Get port by ID
    pub fn port(&self, id: u32) -> Option<PortInfo> {
        self.ports.lock().unwrap().get(&id).cloned()
    }

    /// Get ports for a node
    pub fn ports_for_node(&self, node_id: u32) -> Vec<PortInfo> {
        self.ports
            .lock()
            .unwrap()
            .values()
            .filter(|p| p.node_id == node_id)
            .cloned()
            .collect()
    }

    /// Get the underlying registry
    pub fn inner(&self) -> &Registry {
        &self.inner
    }

    /// Bind to a global object
    pub fn bind(&self, id: u32, type_: &str, version: u32) -> Result<pipewire::proxy::Proxy> {
        let proxy = self.inner.bind(id, type_, version)?;
        Ok(proxy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::PipeWireContext;

    #[test]
    fn test_registry_creation() {
        let ctx = PipeWireContext::new().unwrap();
        let core = ctx.connect().unwrap();
        let registry = core.get_registry().unwrap();
        let pw_registry = PipeWireRegistry::new(registry);
        assert!(pw_registry.devices().is_empty());
    }
}