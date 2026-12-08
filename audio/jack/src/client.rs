//! JACK client wrapper

use jack::{Client, ClientOptions, Control, Port, PortFlags, PortSpec, PortType, AudioIn, AudioOut, MidiIn, MidiOut};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::config::{JackClientConfig, ClientOption};
use crate::error::{Error, Result};
use crate::process::{ProcessHandler, ProcessScope};
use crate::port::JackPort;

/// JACK client state
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientState {
    Stopped,
    Starting,
    Running,
    Stopping,
    Error,
}

/// JACK client wrapper with lifecycle management
pub struct JackClient {
    client: Client,
    state: Arc<Mutex<ClientState>>,
    process_handler: Arc<Mutex<Option<Box<dyn ProcessHandler>>>>,
    ports: Arc<Mutex<HashMap<String, JackPort>>>,
    callbacks: Arc<Mutex<ClientCallbacks>>,
}

struct ClientCallbacks {
    on_shutdown: Option<Box<dyn Fn() + Send + Sync>>,
    on_freewheel: Option<Box<dyn Fn(bool) + Send + Sync>>,
    on_buffer_size: Option<Box<dyn Fn(u32) + Send + Sync>>,
    on_sample_rate: Option<Box<dyn Fn(u32) + Send + Sync>>,
    on_client_registration: Option<Box<dyn Fn(&str, bool) + Send + Sync>>,
    on_port_registration: Option<Box<dyn Fn(&str, bool) + Send + Sync>>,
    on_port_connect: Option<Box<dyn Fn(&str, &str, bool) + Send + Sync>>,
    on_graph_reorder: Option<Box<dyn Fn() + Send + Sync>>,
    on_xrun: Option<Box<dyn Fn() + Send + Sync>>,
}

impl Default for ClientCallbacks {
    fn default() -> Self {
        Self {
            on_shutdown: None,
            on_freewheel: None,
            on_buffer_size: None,
            on_sample_rate: None,
            on_client_registration: None,
            on_port_registration: None,
            on_port_connect: None,
            on_graph_reorder: None,
            on_xrun: None,
        }
    }
}

impl JackClient {
    /// Create a new JACK client from config
    pub fn new(config: JackClientConfig) -> Result<Self> {
        let opts = config.to_client_options();
        let server_name = config.server_name.as_deref();

        let (client, _status) = Client::new(&config.name, opts, server_name)?;

        let state = Arc::new(Mutex::new(ClientState::Stopped));
        let process_handler = Arc::new(Mutex::new(None));
        let ports = Arc::new(Mutex::new(HashMap::new()));
        let callbacks = Arc::new(Mutex::new(ClientCallbacks::default()));

        let mut wrapper = Self {
            client,
            state,
            process_handler,
            ports,
            callbacks,
        };

        wrapper.setup_callbacks()?;
        Ok(wrapper)
    }

    /// Create a simple client with defaults
    pub fn simple(name: &str) -> Result<Self> {
        let config = JackClientConfig {
            name: name.to_string(),
            server_name: None,
            options: vec![ClientOption::NoStartServer],
            ports: Vec::new(),
            metadata: HashMap::new(),
        };
        Self::new(config)
    }

    /// Set up JACK callbacks
    fn setup_callbacks(&mut self) -> Result<()> {
        let state = self.state.clone();
        let process_handler = self.process_handler.clone();
        let ports = self.ports.clone();
        let callbacks = self.callbacks.clone();

        // Shutdown callback
        self.client.set_shutdown_callback(move || {
            *state.lock().unwrap() = ClientState::Error;
            if let Some(cb) = &callbacks.lock().unwrap().on_shutdown {
                cb();
            }
        });

        // Freewheel callback
        let state_fw = state.clone();
        self.client.set_freewheel_callback(move |starting| {
            if let Some(cb) = &callbacks.lock().unwrap().on_freewheel {
                cb(starting);
            }
        });

        // Buffer size callback
        self.client.set_buffer_size_callback(move |nframes| {
            if let Some(cb) = &callbacks.lock().unwrap().on_buffer_size {
                cb(nframes);
            }
        });

        // Sample rate callback
        self.client.set_sample_rate_callback(move |nframes| {
            if let Some(cb) = &callbacks.lock().unwrap().on_sample_rate {
                cb(nframes);
            }
        });

        // Client registration callback
        self.client.set_client_registration_callback(move |name, register| {
            if let Some(cb) = &callbacks.lock().unwrap().on_client_registration {
                cb(name, register);
            }
        });

        // Port registration callback
        self.client.set_port_registration_callback(move |port_name, register| {
            if let Some(cb) = &callbacks.lock().unwrap().on_port_registration {
                cb(port_name, register);
            }
        });

        // Port connect callback
        self.client.set_port_connect_callback(move |port_a, port_b, connect| {
            if let Some(cb) = &callbacks.lock().unwrap().on_port_connect {
                cb(port_a, port_b, connect);
            }
        });

        // Graph reorder callback
        self.client.set_graph_reorder_callback(move || {
            if let Some(cb) = &callbacks.lock().unwrap().on_graph_reorder {
                cb();
            }
        });

        // XRun callback
        self.client.set_xrun_callback(move || {
            if let Some(cb) = &callbacks.lock().unwrap().on_xrun {
                cb();
            }
        });

        // Process callback
        let process_handler_cb = process_handler.clone();
        let ports_cb = ports.clone();
        self.client.set_process_callback(move |client, ps| {
            if let Some(handler) = &mut *process_handler_cb.lock().unwrap() {
                let scope = ProcessScope::new(client, ps);
                let _ = handler.process(&scope);
            }
            jack::Control::Continue
        });

        Ok(())
    }

    /// Activate the client (start processing)
    pub fn activate(&mut self) -> Result<()> {
        *self.state.lock().unwrap() = ClientState::Starting;
        self.client.activate()?;
        *self.state.lock().unwrap() = ClientState::Running;
        Ok(())
    }

    /// Deactivate the client (stop processing)
    pub fn deactivate(&mut self) -> Result<()> {
        *self.state.lock().unwrap() = ClientState::Stopping;
        self.client.deactivate()?;
        *self.state.lock().unwrap() = ClientState::Stopped;
        Ok(())
    }

    /// Get current state
    pub fn state(&self) -> ClientState {
        *self.state.lock().unwrap()
    }

    /// Check if active
    pub fn is_active(&self) -> bool {
        self.client.is_active()
    }

    /// Get client name
    pub fn name(&self) -> &str {
        self.client.name()
    }

    /// Get sample rate
    pub fn sample_rate(&self) -> u32 {
        self.client.sample_rate()
    }

    /// Get buffer size
    pub fn buffer_size(&self) -> u32 {
        self.client.buffer_size()
    }

    /// Get CPU load (0.0 - 1.0)
    pub fn cpu_load(&self) -> f32 {
        self.client.cpu_load()
    }

    /// Get underlying client
    pub fn inner(&self) -> &Client {
        &self.client
    }

    /// Set process handler
    pub fn set_process_handler<H: ProcessHandler + 'static>(&mut self, handler: H) {
        *self.process_handler.lock().unwrap() = Some(Box::new(handler));
    }

    /// Register an audio input port
    pub fn register_audio_input(&self, name: &str) -> Result<JackPort> {
        let spec = AudioIn::default();
        let port = self.client.register_port(name, spec)?;
        let jack_port = JackPort::new(port, name.to_string(), crate::port::PortType::Audio, crate::port::PortDirection::Input);
        self.ports.lock().unwrap().insert(name.to_string(), jack_port.clone());
        Ok(jack_port)
    }

    /// Register an audio output port
    pub fn register_audio_output(&self, name: &str) -> Result<JackPort> {
        let spec = AudioOut::default();
        let port = self.client.register_port(name, spec)?;
        let jack_port = JackPort::new(port, name.to_string(), crate::port::PortType::Audio, crate::port::PortDirection::Output);
        self.ports.lock().unwrap().insert(name.to_string(), jack_port.clone());
        Ok(jack_port)
    }

    /// Register a MIDI input port
    pub fn register_midi_input(&self, name: &str) -> Result<JackPort> {
        let spec = MidiIn::default();
        let port = self.client.register_port(name, spec)?;
        let jack_port = JackPort::new(port, name.to_string(), crate::port::PortType::Midi, crate::port::PortDirection::Input);
        self.ports.lock().unwrap().insert(name.to_string(), jack_port.clone());
        Ok(jack_port)
    }

    /// Register a MIDI output port
    pub fn register_midi_output(&self, name: &str) -> Result<JackPort> {
        let spec = MidiOut::default();
        let port = self.client.register_port(name, spec)?;
        let jack_port = JackPort::new(port, name.to_string(), crate::port::PortType::Midi, crate::port::PortDirection::Output);
        self.ports.lock().unwrap().insert(name.to_string(), jack_port.clone());
        Ok(jack_port)
    }

    /// Unregister a port
    pub fn unregister_port(&self, name: &str) -> Result<()> {
        if let Some(port) = self.ports.lock().unwrap().remove(name) {
            self.client.unregister_port(port.inner())?;
        }
        Ok(())
    }

    /// Get port by name
    pub fn port(&self, name: &str) -> Option<JackPort> {
        self.ports.lock().unwrap().get(name).cloned()
    }

    /// Get all ports
    pub fn ports(&self) -> Vec<JackPort> {
        self.ports.lock().unwrap().values().cloned().collect()
    }

    /// Connect two ports
    pub fn connect(&self, source: &str, destination: &str) -> Result<()> {
        self.client.connect_ports(source, destination)?;
        Ok(())
    }

    /// Disconnect two ports
    pub fn disconnect(&self, source: &str, destination: &str) -> Result<()> {
        self.client.disconnect_ports(source, destination)?;
        Ok(())
    }

    /// Get all connections for a port
    pub fn connections(&self, port: &str) -> Result<Vec<String>> {
        let port_obj = self.client.port_by_name(port)
            .ok_or_else(|| Error::Port(format!("Port not found: {}", port)))?;
        let connections = port_obj.get_connections()?;
        Ok(connections.iter().map(|s| s.to_string()).collect())
    }

    /// Set shutdown callback
    pub fn set_shutdown_callback<F>(&mut self, callback: F)
    where
        F: Fn() + Send + Sync + 'static,
    {
        self.callbacks.lock().unwrap().on_shutdown = Some(Box::new(callback));
    }

    /// Set freewheel callback
    pub fn set_freewheel_callback<F>(&mut self, callback: F)
    where
        F: Fn(bool) + Send + Sync + 'static,
    {
        self.callbacks.lock().unwrap().on_freewheel = Some(Box::new(callback));
    }

    /// Set buffer size callback
    pub fn set_buffer_size_callback<F>(&mut self, callback: F)
    where
        F: Fn(u32) + Send + Sync + 'static,
    {
        self.callbacks.lock().unwrap().on_buffer_size = Some(Box::new(callback));
    }

    /// Set sample rate callback
    pub fn set_sample_rate_callback<F>(&mut self, callback: F)
    where
        F: Fn(u32) + Send + Sync + 'static,
    {
        self.callbacks.lock().unwrap().on_sample_rate = Some(Box::new(callback));
    }

    /// Set client registration callback
    pub fn set_client_registration_callback<F>(&mut self, callback: F)
    where
        F: Fn(&str, bool) + Send + Sync + 'static,
    {
        self.callbacks.lock().unwrap().on_client_registration = Some(Box::new(callback));
    }

    /// Set port registration callback
    pub fn set_port_registration_callback<F>(&mut self, callback: F)
    where
        F: Fn(&str, bool) + Send + Sync + 'static,
    {
        self.callbacks.lock().unwrap().on_port_registration = Some(Box::new(callback));
    }

    /// Set port connect callback
    pub fn set_port_connect_callback<F>(&mut self, callback: F)
    where
        F: Fn(&str, &str, bool) + Send + Sync + 'static,
    {
        self.callbacks.lock().unwrap().on_port_connect = Some(Box::new(callback));
    }

    /// Set graph reorder callback
    pub fn set_graph_reorder_callback<F>(&mut self, callback: F)
    where
        F: Fn() + Send + Sync + 'static,
    {
        self.callbacks.lock().unwrap().on_graph_reorder = Some(Box::new(callback));
    }

    /// Set xrun callback
    pub fn set_xrun_callback<F>(&mut self, callback: F)
    where
        F: Fn() + Send + Sync + 'static,
    {
        self.callbacks.lock().unwrap().on_xrun = Some(Box::new(callback));
    }

    /// Get all client names
    pub fn client_names(&self) -> Vec<String> {
        self.client.get_client_names()
    }

    /// Get all port names
    pub fn port_names(&self) -> Vec<String> {
        self.client.get_port_names()
    }

    /// Port by name
    pub fn port_by_name(&self, name: &str) -> Option<jack::Port> {
        self.client.port_by_name(name)
    }

    /// Request freewheel mode
    pub fn set_freewheel(&self, onoff: bool) -> Result<()> {
        self.client.set_freewheel(onoff)?;
        Ok(())
    }

    /// Activate client with auto-connect
    pub fn activate_auto(&mut self) -> Result<()> {
        self.activate()?;

        // Auto-connect ports based on metadata or naming conventions
        // This would be customizable

        Ok(())
    }
}

impl Drop for JackClient {
    fn drop(&mut self) {
        let _ = self.deactivate();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_client_creation() {
        let client = JackClient::simple("test");
        // Would need JACK server running
        // assert!(client.is_ok());
    }
}