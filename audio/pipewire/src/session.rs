//! Rust-based Session Manager (WirePlumber alternative)
//!
//! Provides device routing, policy management, and session restoration.

use pipewire::core::Core;
use pipewire::properties::Properties;
use pipewire::registry::Registry;
use pipewire::spa::pod::{Pod, PodSerializer};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::error::{Error, Result};
use crate::registry::{DeviceInfo, NodeInfo, PortInfo, RegistryEvent, PipeWireRegistry};

/// Session manager policy rules
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyRule {
    pub name: String,
    pub matches: HashMap<String, String>,
    pub actions: Vec<PolicyAction>,
    pub priority: i32,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PolicyAction {
    SetDefault,
    SetProperty { key: String, value: String },
    MoveToDevice { device: String },
    SetVolume { volume: f32 },
    SetMute { mute: bool },
    SetProfile { profile: String },
    RestoreStream,
}

/// Device routing configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceRoute {
    pub device: String,
    pub direction: RouteDirection,
    pub priority: i32,
    pub properties: HashMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RouteDirection {
    Input,
    Output,
    Both,
}

/// Session state for restoration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionState {
    pub devices: HashMap<String, DeviceState>,
    pub streams: HashMap<String, StreamState>,
    pub defaults: DefaultState,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceState {
    pub name: String,
    pub profile: String,
    pub volume: f32,
    pub mute: bool,
    pub ports: HashMap<String, PortState>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortState {
    pub volume: f32,
    pub mute: bool,
    pub latency: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamState {
    pub node_id: u32,
    pub device: String,
    pub volume: f32,
    pub mute: bool,
    pub properties: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DefaultState {
    pub default_sink: Option<String>,
    pub default_source: Option<String>,
}

/// RustOS Session Manager
pub struct SessionManager {
    core: Core,
    registry: Arc<PipeWireRegistry>,
    policies: Arc<Mutex<Vec<PolicyRule>>>,
    routes: Arc<Mutex<Vec<DeviceRoute>>>,
    state: Arc<Mutex<SessionState>>,
    running: Arc<Mutex<bool>>,
}

impl SessionManager {
    /// Create a new session manager
    pub fn new(core: Core, registry: Arc<PipeWireRegistry>) -> Result<Self> {
        let manager = Self {
            core,
            registry,
            policies: Arc::new(Mutex::new(Vec::new())),
            routes: Arc::new(Mutex::new(Vec::new())),
            state: Arc::new(Mutex::new(SessionState {
                devices: HashMap::new(),
                streams: HashMap::new(),
                defaults: DefaultState {
                    default_sink: None,
                    default_source: None,
                },
            })),
            running: Arc::new(Mutex::new(false)),
        };

        manager.setup_default_policies()?;
        manager.setup_registry_listeners()?;

        Ok(manager)
    }

    /// Set up default policies
    fn setup_default_policies(&self) -> Result<()> {
        let mut policies = self.policies.lock().unwrap();

        // Default sink policy
        policies.push(PolicyRule {
            name: "default-sink".to_string(),
            matches: HashMap::from([
                ("media.class".to_string(), "Audio/Sink".to_string()),
            ]),
            actions: vec![PolicyAction::SetDefault],
            priority: 100,
            enabled: true,
        });

        // Default source policy
        policies.push(PolicyRule {
            name: "default-source".to_string(),
            matches: HashMap::from([
                ("media.class".to_string(), "Audio/Source".to_string()),
            ]),
            actions: vec![PolicyAction::SetDefault],
            priority: 100,
            enabled: true,
        });

        // Bluetooth headset policy
        policies.push(PolicyRule {
            name: "bluetooth-headset".to_string(),
            matches: HashMap::from([
                ("device.api".to_string(), "bluez".to_string()),
                ("media.class".to_string(), "Audio/Sink".to_string()),
            ]),
            actions: vec![
                PolicyAction::SetProperty {
                    key: "session.suspend-timeout-seconds".to_string(),
                    value: "5".to_string(),
                },
            ],
            priority: 50,
            enabled: true,
        });

        // High priority for USB audio
        policies.push(PolicyRule {
            name: "usb-audio-priority".to_string(),
            matches: HashMap::from([
                ("device.bus".to_string(), "usb".to_string()),
            ]),
            actions: vec![PolicyAction::SetProperty {
                key: "priority.session".to_string(),
                value: "1000".to_string(),
            }],
            priority: 200,
            enabled: true,
        });

        // Sort by priority (highest first)
        policies.sort_by(|a, b| b.priority.cmp(&a.priority));

        Ok(())
    }

    /// Set up registry event listeners
    fn setup_registry_listeners(&self) -> Result<()> {
        let policies = self.policies.clone();
        let routes = self.routes.clone();
        let state = self.state.clone();
        let core = self.core.clone();

        self.registry.on_event(move |event| {
            match event {
                RegistryEvent::DeviceAdded(device) => {
                    Self::handle_device_added(&core, &policies, &routes, &state, &device);
                }
                RegistryEvent::NodeAdded(node) => {
                    Self::handle_node_added(&core, &policies, &state, &node);
                }
                RegistryEvent::PortAdded(port) => {
                    Self::handle_port_added(&state, &port);
                }
                RegistryEvent::DeviceRemoved(id) => {
                    Self::handle_device_removed(&state, id);
                }
                RegistryEvent::NodeRemoved(id) => {
                    Self::handle_node_removed(&state, id);
                }
                _ => {}
            }
        });

        Ok(())
    }

    /// Handle new device
    fn handle_device_added(
        core: &Core,
        policies: &Arc<Mutex<Vec<PolicyRule>>>,
        routes: &Arc<Mutex<Vec<DeviceRoute>>>,
        state: &Arc<Mutex<SessionState>>,
        device: &DeviceInfo,
    ) {
        // Apply matching policies
        for policy in policies.lock().unwrap().iter() {
            if policy.enabled && Self::matches_policy(&device.properties, &policy.matches) {
                Self::apply_policy(core, policy, device);
            }
        }

        // Apply device routes
        for route in routes.lock().unwrap().iter() {
            if Self::device_matches_route(device, route) {
                Self::apply_route(core, route, device);
            }
        }

        // Restore device state if exists
        let mut state_lock = state.lock().unwrap();
        if let Some(saved_state) = state_lock.devices.get(&device.name) {
            Self::restore_device_state(core, device, saved_state);
        } else {
            // Save initial state
            state_lock.devices.insert(device.name.clone(), DeviceState {
                name: device.name.clone(),
                profile: device.properties.get("device.profile").unwrap_or("").to_string(),
                volume: 1.0,
                mute: false,
                ports: HashMap::new(),
            });
        }
    }

    /// Handle new node
    fn handle_node_added(
        core: &Core,
        policies: &Arc<Mutex<Vec<PolicyRule>>>,
        state: &Arc<Mutex<SessionState>>,
        node: &NodeInfo,
    ) {
        for policy in policies.lock().unwrap().iter() {
            if policy.enabled && Self::matches_policy(&node.properties, &policy.matches) {
                Self::apply_policy_to_node(core, policy, node);
            }
        }

        // Restore stream state
        let mut state_lock = state.lock().unwrap();
        if let Some(stream_state) = state_lock.streams.get(&node.name) {
            Self::restore_stream_state(core, node, stream_state);
        }
    }

    /// Handle new port
    fn handle_port_added(
        state: &Arc<Mutex<SessionState>>,
        port: &PortInfo,
    ) {
        let mut state_lock = state.lock().unwrap();
        // Find device for this port
        for (_, device_state) in state_lock.devices.iter_mut() {
            device_state.ports.insert(port.name.clone(), PortState {
                volume: 1.0,
                mute: false,
                latency: 0,
            });
        }
    }

    /// Handle device removal
    fn handle_device_removed(
        state: &Arc<Mutex<SessionState>>,
        id: u32,
    ) {
        let mut state_lock = state.lock().unwrap();
        // Remove device state
        state_lock.devices.retain(|_, v| {
            // We don't have ID in state, so we'd need to match by name
            // For now, just keep all
            true
        });
    }

    /// Handle node removal
    fn handle_node_removed(
        state: &Arc<Mutex<SessionState>>,
        id: u32,
    ) {
        let mut state_lock = state.lock().unwrap();
        state_lock.streams.retain(|_, v| v.node_id != id);
    }

    /// Check if properties match policy
    fn matches_policy(props: &Properties, matches: &HashMap<String, String>) -> bool {
        for (key, expected) in matches {
            if props.get(key) != Some(expected.as_str()) {
                return false;
            }
        }
        true
    }

    /// Check if device matches route
    fn device_matches_route(device: &DeviceInfo, route: &DeviceRoute) -> bool {
        device.name == route.device
            || device.properties.get("device.name") == Some(&route.device)
    }

    /// Apply policy to device
    fn apply_policy(core: &Core, policy: &PolicyRule, device: &DeviceInfo) {
        for action in &policy.actions {
            match action {
                PolicyAction::SetDefault => {
                    // Set as default device
                    let _ = core.set_default_device(&device.name);
                }
                PolicyAction::SetProperty { key, value } => {
                    let _ = core.set_device_property(&device.name, key, value);
                }
                PolicyAction::MoveToDevice { device: target } => {
                    // Move streams to target device
                }
                _ => {}
            }
        }
    }

    /// Apply policy to node
    fn apply_policy_to_node(core: &Core, policy: &PolicyRule, node: &NodeInfo) {
        for action in &policy.actions {
            match action {
                PolicyAction::SetDefault => {
                    let _ = core.set_default_node(node.id);
                }
                PolicyAction::SetProperty { key, value } => {
                    let _ = core.set_node_property(node.id, key, value);
                }
                _ => {}
            }
        }
    }

    /// Apply route to device
    fn apply_route(core: &Core, route: &DeviceRoute, device: &DeviceInfo) {
        // Configure device routing
        let props = Properties::new().unwrap();
        props.set("route.priority", route.priority.to_string());
        for (k, v) in &route.properties {
            props.set(k, v);
        }
        let _ = core.set_device_properties(&device.name, &props);
    }

    /// Restore device state
    fn restore_device_state(core: &Core, device: &DeviceInfo, state: &DeviceState) {
        let _ = core.set_device_profile(&device.name, &state.profile);
        let _ = core.set_device_volume(&device.name, state.volume);
        let _ = core.set_device_mute(&device.name, state.mute);
    }

    /// Restore stream state
    fn restore_stream_state(core: &Core, node: &NodeInfo, state: &StreamState) {
        let _ = core.set_node_volume(node.id, state.volume);
        let _ = core.set_node_mute(node.id, state.mute);
        let _ = core.move_node_to_device(node.id, &state.device);
    }

    /// Add a policy rule
    pub fn add_policy(&self, rule: PolicyRule) {
        let mut policies = self.policies.lock().unwrap();
        policies.push(rule);
        policies.sort_by(|a, b| b.priority.cmp(&a.priority));
    }

    /// Remove a policy rule
    pub fn remove_policy(&self, name: &str) {
        self.policies.lock().unwrap().retain(|p| p.name != name);
    }

    /// Add a device route
    pub fn add_route(&self, route: DeviceRoute) {
        self.routes.lock().unwrap().push(route);
    }

    /// Save current session state
    pub fn save_state<P: AsRef<std::path::Path>>(&self, path: P) -> Result<()> {
        let state = self.state.lock().unwrap();
        let content = toml::to_string_pretty(&*state)?;
        std::fs::write(path, content)?;
        Ok(())
    }

    /// Load session state
    pub fn load_state<P: AsRef<std::path::Path>>(&self, path: P) -> Result<()> {
        let content = std::fs::read_to_string(path)?;
        let state: SessionState = toml::from_str(&content)?;
        *self.state.lock().unwrap() = state;
        Ok(())
    }

    /// Start the session manager
    pub fn start(&self) -> Result<()> {
        *self.running.lock().unwrap() = true;
        Ok(())
    }

    /// Stop the session manager
    pub fn stop(&self) {
        *self.running.lock().unwrap() = false;
    }

    /// Get current session state
    pub fn state(&self) -> SessionState {
        self.state.lock().unwrap().clone()
    }

    /// Set default sink
    pub fn set_default_sink(&self, device: &str) -> Result<()> {
        let mut state = self.state.lock().unwrap();
        state.defaults.default_sink = Some(device.to_string());
        Ok(())
    }

    /// Set default source
    pub fn set_default_source(&self, device: &str) -> Result<()> {
        let mut state = self.state.lock().unwrap();
        state.defaults.default_source = Some(device.to_string());
        Ok(())
    }
}

impl Drop for SessionManager {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_policy_rule_creation() {
        let rule = PolicyRule {
            name: "test".to_string(),
            matches: HashMap::from([("key".to_string(), "value".to_string())]),
            actions: vec![PolicyAction::SetDefault],
            priority: 100,
            enabled: true,
        };
        assert_eq!(rule.name, "test");
    }

    #[test]
    fn test_session_state_default() {
        let state = SessionState {
            devices: HashMap::new(),
            streams: HashMap::new(),
            defaults: DefaultState {
                default_sink: None,
                default_source: None,
            },
        };
        assert!(state.devices.is_empty());
    }
}