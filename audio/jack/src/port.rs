//! JACK port wrapper

use jack::{Port, PortFlags, PortType, AudioIn, AudioOut, MidiIn, MidiOut};
use std::sync::Arc;

use crate::error::{Error, Result};

/// Port type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortType {
    Audio,
    Midi,
    Cv,
}

/// Port direction
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortDirection {
    Input,
    Output,
}

/// JACK port wrapper
#[derive(Clone)]
pub struct JackPort {
    port: Port,
    name: String,
    port_type: PortType,
    direction: PortDirection,
    aliases: Arc<std::sync::Mutex<Vec<String>>>,
    metadata: Arc<std::sync::Mutex<std::collections::HashMap<String, String>>>,
}

impl JackPort {
    /// Create new port wrapper
    pub fn new(port: Port, name: String, port_type: PortType, direction: PortDirection) -> Self {
        Self {
            port,
            name,
            port_type,
            direction,
            aliases: Arc::new(std::sync::Mutex::new(Vec::new())),
            metadata: Arc::new(std::sync::Mutex::new(std::collections::HashMap::new())),
        }
    }

    /// Get port name
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Get short name (without client prefix)
    pub fn short_name(&self) -> &str {
        self.name.split(':').next().unwrap_or(&self.name)
    }

    /// Get port type
    pub fn port_type(&self) -> PortType {
        self.port_type
    }

    /// Get port direction
    pub fn direction(&self) -> PortDirection {
        self.direction
    }

    /// Check if port is input
    pub fn is_input(&self) -> bool {
        self.direction == PortDirection::Input
    }

    /// Check if port is output
    pub fn is_output(&self) -> bool {
        self.direction == PortDirection::Output
    }

    /// Get port flags
    pub fn flags(&self) -> PortFlags {
        self.port.flags()
    }

    /// Check if port is physical
    pub fn is_physical(&self) -> bool {
        self.flags().contains(PortFlags::PHYSICAL)
    }

    /// Check if port is terminal
    pub fn is_terminal(&self) -> bool {
        self.flags().contains(PortFlags::TERMINAL)
    }

    /// Check if port can monitor
    pub fn can_monitor(&self) -> bool {
        self.flags().contains(PortFlags::CAN_MONITOR)
    }

    /// Get connected ports
    pub fn connections(&self) -> Result<Vec<String>> {
        let connections = self.port.get_connections()?;
        Ok(connections.iter().map(|s| s.to_string()).collect())
    }

    /// Check if connected to another port
    pub fn is_connected_to(&self, other: &str) -> Result<bool> {
        let connections = self.connections()?;
        Ok(connections.iter().any(|s| s == other))
    }

    /// Get number of connections
    pub fn connection_count(&self) -> Result<usize> {
        Ok(self.connections()?.len())
    }

    /// Get underlying port
    pub fn inner(&self) -> &Port {
        &self.port
    }

    /// Add alias
    pub fn add_alias(&self, alias: &str) -> Result<()> {
        self.port.set_alias(alias)?;
        self.aliases.lock().unwrap().push(alias.to_string());
        Ok(())
    }

    /// Remove alias
    pub fn remove_alias(&self, alias: &str) -> Result<()> {
        self.port.remove_alias(alias)?;
        self.aliases.lock().unwrap().retain(|a| a != alias);
        Ok(())
    }

    /// Get aliases
    pub fn aliases(&self) -> Vec<String> {
        self.aliases.lock().unwrap().clone()
    }

    /// Set metadata
    pub fn set_metadata(&self, key: &str, value: &str) -> Result<()> {
        self.port.set_metadata(key, value)?;
        self.metadata.lock().unwrap().insert(key.to_string(), value.to_string());
        Ok(())
    }

    /// Get metadata
    pub fn metadata(&self, key: &str) -> Option<String> {
        self.metadata.lock().unwrap().get(key).cloned()
    }

    /// Get all metadata
    pub fn all_metadata(&self) -> std::collections::HashMap<String, String> {
        self.metadata.lock().unwrap().clone()
    }

    /// Remove metadata
    pub fn remove_metadata(&self, key: &str) -> Result<()> {
        self.port.remove_metadata(key)?;
        self.metadata.lock().unwrap().remove(key);
        Ok(())
    }

    /// Get latency range (for audio ports)
    pub fn latency_range(&self) -> Result<(u32, u32)> {
        if self.port_type == PortType::Audio {
            let latency = self.port.latency_range()?;
            Ok((latency.min, latency.max))
        } else {
            Err(Error::Port("Latency only available for audio ports".to_string()))
        }
    }

    /// Set latency range (for output ports)
    pub fn set_latency_range(&self, min: u32, max: u32) -> Result<()> {
        if self.port_type == PortType::Audio && self.is_output() {
            self.port.set_latency_range(min, max)?;
            Ok(())
        } else {
            Err(Error::Port("Latency can only be set on audio output ports".to_string()))
        }
    }
}

/// Audio input port (convenience type)
pub struct AudioInputPort(JackPort);

impl AudioInputPort {
    pub fn new(port: JackPort) -> Result<Self> {
        if port.port_type() != PortType::Audio || port.direction() != PortDirection::Input {
            return Err(Error::Port("Not an audio input port".to_string()));
        }
        Ok(Self(port))
    }

    pub fn as_port(&self) -> &JackPort {
        &self.0
    }

    /// Get buffer for current cycle
    pub fn buffer(&self, nframes: u32) -> Result<&mut [f32]> {
        Ok(self.0.port.get_buffer::<f32>(nframes)?)
    }

    /// Get buffer as slice
    pub fn buffer_slice(&self, nframes: u32) -> Result<&[f32]> {
        Ok(self.0.port.get_buffer::<f32>(nframes)?)
    }
}

/// Audio output port (convenience type)
pub struct AudioOutputPort(JackPort);

impl AudioOutputPort {
    pub fn new(port: JackPort) -> Result<Self> {
        if port.port_type() != PortType::Audio || port.direction() != PortDirection::Output {
            return Err(Error::Port("Not an audio output port".to_string()));
        }
        Ok(Self(port))
    }

    pub fn as_port(&self) -> &JackPort {
        &self.0
    }

    /// Get buffer for current cycle
    pub fn buffer(&self, nframes: u32) -> Result<&mut [f32]> {
        Ok(self.0.port.get_buffer::<f32>(nframes)?)
    }

    /// Clear buffer (silence)
    pub fn clear(&self, nframes: u32) -> Result<()> {
        let buf = self.buffer(nframes)?;
        buf.fill(0.0);
        Ok(())
    }

    /// Copy from another buffer
    pub fn copy_from(&self, src: &[f32], nframes: u32) -> Result<()> {
        let buf = self.buffer(nframes)?;
        let len = buf.len().min(src.len());
        buf[..len].copy_from_slice(&src[..len]);
        Ok(())
    }
}

/// MIDI input port
pub struct MidiInputPort(JackPort);

impl MidiInputPort {
    pub fn new(port: JackPort) -> Result<Self> {
        if port.port_type() != PortType::Midi || port.direction() != PortDirection::Input {
            return Err(Error::Port("Not a MIDI input port".to_string()));
        }
        Ok(Self(port))
    }

    pub fn as_port(&self) -> &JackPort {
        &self.0
    }

    /// Get MIDI buffer for current cycle
    pub fn buffer(&self, nframes: u32) -> Result<jack::MidiIn> {
        Ok(self.0.port.get_buffer::<jack::MidiIn>(nframes)?)
    }

    /// Iterate over MIDI events
    pub fn events(&self, nframes: u32) -> Result<jack::MidiIter> {
        let midi_in = self.buffer(nframes)?;
        Ok(midi_in.iter())
    }

    /// Get raw MIDI data
    pub fn raw_data(&self, nframes: u32) -> Result<Vec<jack::RawMidi>> {
        let mut events = Vec::new();
        for event in self.events(nframes)? {
            events.push(event);
        }
        Ok(events)
    }
}

/// MIDI output port
pub struct MidiOutputPort(JackPort);

impl MidiOutputPort {
    pub fn new(port: JackPort) -> Result<Self> {
        if port.port_type() != PortType::Midi || port.direction() != PortDirection::Output {
            return Err(Error::Port("Not a MIDI output port".to_string()));
        }
        Ok(Self(port))
    }

    pub fn as_port(&self) -> &JackPort {
        &self.0
    }

    /// Get MIDI buffer for current cycle
    pub fn buffer(&self, nframes: u32) -> Result<jack::MidiOut> {
        Ok(self.0.port.get_buffer::<jack::MidiOut>(nframes)?)
    }

    /// Clear buffer
    pub fn clear(&self, nframes: u32) -> Result<()> {
        let mut buf = self.buffer(nframes)?;
        buf.clear();
        Ok(())
    }

    /// Write MIDI event
    pub fn write(&self, nframes: u32, time: u32, data: &[u8]) -> Result<()> {
        let mut buf = self.buffer(nframes)?;
        buf.write(time, data)?;
        Ok(())
    }

    /// Write raw MIDI event
    pub fn write_raw(&self, nframes: u32, event: jack::RawMidi) -> Result<()> {
        let mut buf = self.buffer(nframes)?;
        buf.write_raw(event)?;
        Ok(())
    }
}

/// Port builder for fluent configuration
pub struct PortBuilder {
    name: String,
    port_type: PortType,
    direction: PortDirection,
    flags: PortFlags,
    metadata: std::collections::HashMap<String, String>,
}

impl PortBuilder {
    pub fn new(name: &str, port_type: PortType, direction: PortDirection) -> Self {
        let flags = match (port_type, direction) {
            (PortType::Audio, PortDirection::Input) => AudioIn::default().flags(),
            (PortType::Audio, PortDirection::Output) => AudioOut::default().flags(),
            (PortType::Midi, PortDirection::Input) => MidiIn::default().flags(),
            (PortType::Midi, PortDirection::Output) => MidiOut::default().flags(),
            _ => PortFlags::empty(),
        };

        Self {
            name: name.to_string(),
            port_type,
            direction,
            flags,
            metadata: std::collections::HashMap::new(),
        }
    }

    pub fn physical(mut self) -> Self {
        self.flags |= PortFlags::PHYSICAL;
        self
    }

    pub fn terminal(mut self) -> Self {
        self.flags |= PortFlags::TERMINAL;
        self
    }

    pub fn can_monitor(mut self) -> Self {
        self.flags |= PortFlags::CAN_MONITOR;
        self
    }

    pub fn is_terminal(mut self) -> Self {
        self.flags |= PortFlags::IS_TERMINAL;
        self
    }

    pub fn metadata(mut self, key: &str, value: &str) -> Self {
        self.metadata.insert(key.to_string(), value.to_string());
        self
    }

    pub fn register(self, client: &jack::Client) -> Result<JackPort> {
        let spec = match (self.port_type, self.direction) {
            (PortType::Audio, PortDirection::Input) => AudioIn::default().into(),
            (PortType::Audio, PortDirection::Output) => AudioOut::default().into(),
            (PortType::Midi, PortDirection::Input) => MidiIn::default().into(),
            (PortType::Midi, PortDirection::Output) => MidiOut::default().into(),
            (PortType::Cv, PortDirection::Input) => {
                PortSpec::new(PortType::Cv, PortFlags::IS_INPUT | PortFlags::PHYSICAL)
            }
            (PortType::Cv, PortDirection::Output) => {
                PortSpec::new(PortType::Cv, PortFlags::IS_OUTPUT | PortFlags::PHYSICAL)
            }
        };

        let port = client.register_port(&self.name, spec)?;
        let jack_port = JackPort::new(port, self.name, self.port_type, self.direction);

        for (k, v) in self.metadata {
            jack_port.set_metadata(&k, &v)?;
        }

        Ok(jack_port)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_port_builder() {
        let builder = PortBuilder::new("test", PortType::Audio, PortDirection::Input)
            .physical()
            .metadata("key", "value");
        assert_eq!(builder.name, "test");
        assert_eq!(builder.port_type, PortType::Audio);
    }
}