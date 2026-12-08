//! PipeWire stream handling for audio capture/playback

use pipewire::stream::Stream;
use pipewire::properties::Properties;
use pipewire::spa::param::audio::{AudioInfo, AudioInfoRaw};
use pipewire::spa::pod::{Pod, PodSerializer};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::error::{Error, Result};

/// Stream direction
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamDirection {
    Playback,
    Capture,
}

/// Stream format
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamFormat {
    pub format: AudioFormat,
    pub rate: u32,
    pub channels: u32,
    pub channel_map: Option<Vec<u32>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioFormat {
    S16LE,
    S24LE,
    S32LE,
    F32LE,
    F64LE,
}

impl AudioFormat {
    pub fn spa_format(&self) -> u32 {
        match self {
            AudioFormat::S16LE => spa::sys::SPA_AUDIO_FORMAT_S16_LE,
            AudioFormat::S24LE => spa::sys::SPA_AUDIO_FORMAT_S24_LE,
            AudioFormat::S32LE => spa::sys::SPA_AUDIO_FORMAT_S32_LE,
            AudioFormat::F32LE => spa::sys::SPA_AUDIO_FORMAT_F32_LE,
            AudioFormat::F64LE => spa::sys::SPA_AUDIO_FORMAT_F64_LE,
        }
    }

    pub fn bytes_per_sample(&self) -> u32 {
        match self {
            AudioFormat::S16LE => 2,
            AudioFormat::S24LE => 3,
            AudioFormat::S32LE => 4,
            AudioFormat::F32LE => 4,
            AudioFormat::F64LE => 8,
        }
    }
}

/// Stream callbacks
pub type ProcessCallback = Box<dyn FnMut(&mut StreamBuffer) + Send>;
pub type StateCallback = Box<dyn Fn(StreamState) + Send>;
pub type ParamCallback = Box<dyn Fn(u32, u32, u32, &Pod) + Send>;

/// Stream states
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamState {
    Unconnected,
    Connecting,
    Paused,
    Streaming,
    Error,
}

/// Stream buffer for processing
pub struct StreamBuffer {
    pub data: *mut u8,
    pub size: usize,
    pub stride: usize,
    pub n_frames: u32,
    pub format: StreamFormat,
}

impl StreamBuffer {
    /// Get samples as f32 (for processing)
    pub fn samples_f32(&self) -> &mut [f32] {
        unsafe {
            std::slice::from_raw_parts_mut(self.data as *mut f32, (self.size / 4) as usize)
        }
    }

    /// Get samples as i16
    pub fn samples_i16(&self) -> &mut [i16] {
        unsafe {
            std::slice::from_raw_parts_mut(self.data as *mut i16, (self.size / 2) as usize)
        }
    }

    /// Get number of samples per channel
    pub fn frames(&self) -> u32 {
        self.n_frames
    }

    /// Get number of channels
    pub fn channels(&self) -> u32 {
        self.format.channels
    }
}

/// Stream builder for fluent configuration
pub struct StreamBuilder {
    core: pipewire::core::Core,
    name: String,
    direction: StreamDirection,
    format: StreamFormat,
    properties: HashMap<String, String>,
    target_node: Option<u32>,
    target_object: Option<u32>,
    flags: StreamFlags,
    process_cb: Option<ProcessCallback>,
    state_cb: Option<StateCallback>,
    param_cb: Option<ParamCallback>,
}

#[derive(Debug, Clone, Default)]
pub struct StreamFlags {
    pub autoconnect: bool,
    pub exclusive: bool,
    pub dsp: bool,
    pub rt: bool,
    pub map_buffers: bool,
}

impl StreamBuilder {
    /// Create a new stream builder
    pub fn new(core: pipewire::core::Core, name: &str, direction: StreamDirection) -> Self {
        Self {
            core,
            name: name.to_string(),
            direction,
            format: StreamFormat {
                format: AudioFormat::F32LE,
                rate: 48000,
                channels: 2,
                channel_map: None,
            },
            properties: HashMap::new(),
            target_node: None,
            target_object: None,
            flags: StreamFlags::default(),
            process_cb: None,
            state_cb: None,
            param_cb: None,
        }
    }

    /// Set stream format
    pub fn format(mut self, format: StreamFormat) -> Self {
        self.format = format;
        self
    }

    /// Set sample rate
    pub fn rate(mut self, rate: u32) -> Self {
        self.format.rate = rate;
        self
    }

    /// Set number of channels
    pub fn channels(mut self, channels: u32) -> Self {
        self.format.channels = channels;
        self
    }

    /// Set audio format
    pub fn audio_format(mut self, format: AudioFormat) -> Self {
        self.format.format = format;
        self
    }

    /// Set channel map
    pub fn channel_map(mut self, map: Vec<u32>) -> Self {
        self.format.channel_map = Some(map);
        self
    }

    /// Add a property
    pub fn property(mut self, key: &str, value: &str) -> Self {
        self.properties.insert(key.to_string(), value.to_string());
        self
    }

    /// Set target node for connection
    pub fn target_node(mut self, node_id: u32) -> Self {
        self.target_node = Some(node_id);
        self
    }

    /// Set target object for connection
    pub fn target_object(mut self, object_id: u32) -> Self {
        self.target_object = Some(object_id);
        self
    }

    /// Set stream flags
    pub fn flags(mut self, flags: StreamFlags) -> Self {
        self.flags = flags;
        self
    }

    /// Set process callback
    pub fn on_process<F>(mut self, callback: F) -> Self
    where
        F: FnMut(&mut StreamBuffer) + Send + 'static,
    {
        self.process_cb = Some(Box::new(callback));
        self
    }

    /// Set state change callback
    pub fn on_state<F>(mut self, callback: F) -> Self
    where
        F: Fn(StreamState) + Send + 'static,
    {
        self.state_cb = Some(Box::new(callback));
        self
    }

    /// Set param callback
    pub fn on_param<F>(mut self, callback: F) -> Self
    where
        F: Fn(u32, u32, u32, &Pod) + Send + 'static,
    {
        self.param_cb = Some(Box::new(callback));
        self
    }

    /// Build the stream
    pub fn build(self) -> Result<PipeWireStream> {
        let props = Properties::new()?;
        props.set(pipewire::keys::MEDIA_TYPE, "Audio");
        props.set(pipewire::keys::MEDIA_CATEGORY, match self.direction {
            StreamDirection::Playback => "Playback",
            StreamDirection::Capture => "Capture",
        });
        props.set(pipewire::keys::MEDIA_ROLE, "Music");
        props.set(pipewire::keys::APP_NAME, &self.name);

        for (k, v) in &self.properties {
            props.set(k.as_str(), v.as_str());
        }

        let stream = Stream::new(&self.core, &self.name, props)?;

        // Set up format
        let audio_info = self.create_audio_info();
        let params = self.create_params(&audio_info)?;
        stream.set_params(&params)?;

        // Set callbacks
        let process_cb = self.process_cb;
        let state_cb = self.state_cb;
        let param_cb = self.param_cb;

        let stream = PipeWireStream {
            inner: stream,
            direction: self.direction,
            format: self.format,
            process_cb: Arc::new(Mutex::new(process_cb)),
            state_cb: Arc::new(Mutex::new(state_cb)),
            param_cb: Arc::new(Mutex::new(param_cb)),
            state: Arc::new(Mutex::new(StreamState::Unconnected)),
        };

        stream.setup_callbacks()?;
        Ok(stream)
    }

    fn create_audio_info(&self) -> AudioInfoRaw {
        AudioInfoRaw {
            format: self.format.format.spa_format(),
            rate: self.format.rate,
            channels: self.format.channels,
            flags: 0,
            channel_map: self.format.channel_map.clone().unwrap_or_default().into_boxed_slice(),
        }
    }

    fn create_params(&self, info: &AudioInfoRaw) -> Result<Vec<Pod>> {
        let mut serializer = PodSerializer::new(std::io::Cursor::new(Vec::new()));
        serializer.push_struct(|s| {
            s.push_property("Format", &info.format);
            s.push_property("Rate", &info.rate);
            s.push_property("Channels", &info.channels);
            if !info.channel_map.is_empty() {
                s.push_property("ChannelMap", &info.channel_map);
            }
        })?;
        Ok(vec![])
    }
}

/// PipeWire stream wrapper
pub struct PipeWireStream {
    inner: Stream,
    direction: StreamDirection,
    format: StreamFormat,
    process_cb: Arc<Mutex<Option<ProcessCallback>>>,
    state_cb: Arc<Mutex<Option<StateCallback>>>,
    param_cb: Arc<Mutex<Option<ParamCallback>>>,
    state: Arc<Mutex<StreamState>>,
}

impl PipeWireStream {
    /// Create a new stream builder
    pub fn builder(core: pipewire::core::Core, name: &str, direction: StreamDirection) -> StreamBuilder {
        StreamBuilder::new(core, name, direction)
    }

    /// Set up stream callbacks
    fn setup_callbacks(&self) -> Result<()> {
        let process_cb = self.process_cb.clone();
        let state_cb = self.state_cb.clone();
        let param_cb = self.param_cb.clone();
        let state = self.state.clone();

        self.inner.add_listener_local()
            .state_changed(move |old, new| {
                let new_state = match new {
                    pipewire::stream::StreamState::Unconnected => StreamState::Unconnected,
                    pipewire::stream::StreamState::Connecting => StreamState::Connecting,
                    pipewire::stream::StreamState::Paused => StreamState::Paused,
                    pipewire::stream::StreamState::Streaming => StreamState::Streaming,
                    pipewire::stream::StreamState::Error(_) => StreamState::Error,
                };
                *state.lock().unwrap() = new_state;
                if let Some(cb) = state_cb.lock().unwrap().as_mut() {
                    cb(new_state);
                }
            })
            .process(move || {
                if let Some(cb) = process_cb.lock().unwrap().as_mut() {
                    // Note: actual buffer handling would need proper implementation
                    // This is a simplified version
                }
            })
            .param_changed(move |id, index, next, param| {
                if let Some(cb) = param_cb.lock().unwrap().as_mut() {
                    cb(id, index, next, param);
                }
            })
            .register();

        Ok(())
    }

    /// Connect the stream
    pub fn connect(&self, flags: pipewire::stream::StreamFlags) -> Result<()> {
        let target = self.target_object.or(self.target_node).unwrap_or(0);
        self.inner.connect(
            pipewire::stream::StreamDirection::from(self.direction),
            target,
            flags,
            &[],
        )?;
        Ok(())
    }

    /// Disconnect the stream
    pub fn disconnect(&self) -> Result<()> {
        self.inner.disconnect()?;
        Ok(())
    }

    /// Set stream active/inactive
    pub fn set_active(&self, active: bool) -> Result<()> {
        self.inner.set_active(active)?;
        Ok(())
    }

    /// Get current stream state
    pub fn state(&self) -> StreamState {
        *self.state.lock().unwrap()
    }

    /// Get stream format
    pub fn format(&self) -> &StreamFormat {
        &self.format
    }

    /// Get stream direction
    pub fn direction(&self) -> StreamDirection {
        self.direction
    }

    /// Update stream parameters
    pub fn update_params(&self, params: &[Pod]) -> Result<()> {
        self.inner.set_params(params)?;
        Ok(())
    }

    /// Get the underlying stream
    pub fn inner(&self) -> &Stream {
        &self.inner
    }
}

impl From<StreamDirection> for pipewire::stream::StreamDirection {
    fn from(dir: StreamDirection) -> Self {
        match dir {
            StreamDirection::Playback => pipewire::stream::StreamDirection::Output,
            StreamDirection::Capture => pipewire::stream::StreamDirection::Input,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stream_format() {
        let format = StreamFormat {
            format: AudioFormat::F32LE,
            rate: 48000,
            channels: 2,
            channel_map: None,
        };
        assert_eq!(format.format.bytes_per_sample(), 4);
        assert_eq!(format.rate, 48000);
    }

    #[test]
    fn test_audio_format_spa() {
        assert_eq!(AudioFormat::S16LE.spa_format(), spa::sys::SPA_AUDIO_FORMAT_S16_LE);
        assert_eq!(AudioFormat::F32LE.spa_format(), spa::sys::SPA_AUDIO_FORMAT_F32_LE);
    }
}