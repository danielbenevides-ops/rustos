//! PulseAudio stream handling

use libpulse_binding::context::Context;
use libpulse_binding::sample::SampleSpec;
use libpulse_binding::channelmap::ChannelMap;
use libpulse_binding::stream::{Stream, StreamFlags, StreamState, Direction};
use libpulse_binding::volume::Volume;
use libpulse_binding::proplist::Proplist;
use std::sync::{Arc, Mutex};
use std::collections::HashMap;

use crate::error::{Error, Result};

/// Stream direction
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamDirection {
    Playback,
    Record,
    Upload,
}

/// Stream format configuration
#[derive(Debug, Clone)]
pub struct StreamFormat {
    pub format: libpulse_binding::sample::SampleFormat,
    pub rate: u32,
    pub channels: u8,
    pub channel_map: Option<ChannelMap>,
}

impl Default for StreamFormat {
    fn default() -> Self {
        Self {
            format: libpulse_binding::sample::SampleFormat::FLOAT32NE,
            rate: 48000,
            channels: 2,
            channel_map: None,
        }
    }
}

/// Stream callbacks
pub type WriteCallback = Box<dyn FnMut(&mut [u8]) -> Result<usize> + Send>;
pub type ReadCallback = Box<dyn FnMut(&[u8]) -> Result<()> + Send>;
pub type StateCallback = Box<dyn Fn(StreamState) + Send>;
pub type OverflowCallback = Box<dyn FnMut() + Send>;
pub type UnderflowCallback = Box<dyn FnMut() + Send>;
pub type StartingCallback = Box<dyn FnMut() + Send>;

/// Stream state
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PulseStreamState {
    Unconnected,
    Creating,
    Ready,
    Failed,
    Terminated,
}

/// PulseAudio stream wrapper
pub struct PulseStream {
    stream: Stream,
    direction: StreamDirection,
    format: StreamFormat,
    state: Arc<Mutex<PulseStreamState>>,
    write_cb: Arc<Mutex<Option<WriteCallback>>>,
    read_cb: Arc<Mutex<Option<ReadCallback>>>,
    state_cb: Arc<Mutex<Option<StateCallback>>>,
    overflow_cb: Arc<Mutex<Option<OverflowCallback>>>,
    underflow_cb: Arc<Mutex<Option<UnderflowCallback>>>,
    starting_cb: Arc<Mutex<Option<StartingCallback>>>,
}

impl PulseStream {
    /// Create a new stream
    pub fn new(
        context: &Context,
        name: &str,
        format: StreamFormat,
        direction: StreamDirection,
    ) -> Result<Self> {
        let sample_spec = SampleSpec {
            format: format.format,
            rate: format.rate,
            channels: format.channels,
        };

        let channel_map = format.channel_map.clone().unwrap_or_else(|| {
            ChannelMap::new_default(format.channels).unwrap()
        });

        let proplist = Proplist::new()?;
        proplist.set_str(libpulse_binding::proplist::properties::MEDIA_NAME, name)?;
        proplist.set_str(libpulse_binding::proplist::properties::MEDIA_ROLE, match direction {
            StreamDirection::Playback => "music",
            StreamDirection::Record => "record",
            StreamDirection::Upload => "upload",
        })?;

        let stream = Stream::new_with_proplist(context, name, &sample_spec, Some(&channel_map), &proplist)?;

        let state = Arc::new(Mutex::new(PulseStreamState::Unconnected));
        let write_cb = Arc::new(Mutex::new(None));
        let read_cb = Arc::new(Mutex::new(None));
        let state_cb = Arc::new(Mutex::new(None));
        let overflow_cb = Arc::new(Mutex::new(None));
        let underflow_cb = Arc::new(Mutex::new(None));
        let starting_cb = Arc::new(Mutex::new(None));

        let mut s = Self {
            stream,
            direction,
            format,
            state,
            write_cb,
            read_cb,
            state_cb,
            overflow_cb,
            underflow_cb,
            starting_cb,
        };

        s.setup_callbacks()?;
        Ok(s)
    }

    /// Set up stream callbacks
    fn setup_callbacks(&mut self) -> Result<()> {
        let state = self.state.clone();
        let write_cb = self.write_cb.clone();
        let read_cb = self.read_cb.clone();
        let state_cb = self.state_cb.clone();
        let overflow_cb = self.overflow_cb.clone();
        let underflow_cb = self.underflow_cb.clone();
        let starting_cb = self.starting_cb.clone();

        self.stream.set_state_callback(Some(Box::new(move |s, _| {
            let new_state = match s {
                StreamState::Unconnected => PulseStreamState::Unconnected,
                StreamState::Creating => PulseStreamState::Creating,
                StreamState::Ready => PulseStreamState::Ready,
                StreamState::Failed => PulseStreamState::Failed,
                StreamState::Terminated => PulseStreamState::Terminated,
            };
            *state.lock().unwrap() = new_state;
            if let Some(cb) = state_cb.lock().unwrap().as_mut() {
                cb(s);
            }
        })));

        self.stream.set_write_callback(Some(Box::new(move |n_bytes| {
            if let Some(cb) = write_cb.lock().unwrap().as_mut() {
                let mut buffer = vec![0u8; n_bytes];
                if let Ok(written) = cb(&mut buffer) {
                    // Note: actual implementation would write to stream
                }
            }
        })));

        self.stream.set_read_callback(Some(Box::new(move |data| {
            if let Some(cb) = read_cb.lock().unwrap().as_mut() {
                let _ = cb(data);
            }
        })));

        self.stream.set_overflow_callback(Some(Box::new(move || {
            if let Some(cb) = overflow_cb.lock().unwrap().as_mut() {
                cb();
            }
        })));

        self.stream.set_underflow_callback(Some(Box::new(move || {
            if let Some(cb) = underflow_cb.lock().unwrap().as_mut() {
                cb();
            }
        })));

        self.stream.set_starting_callback(Some(Box::new(move || {
            if let Some(cb) = starting_cb.lock().unwrap().as_mut() {
                cb();
            }
        })));

        Ok(())
    }

    /// Connect the stream
    pub fn connect(
        &mut self,
        device: Option<&str>,
        flags: StreamFlags,
    ) -> Result<()> {
        let pa_direction = match self.direction {
            StreamDirection::Playback => Direction::Playback,
            StreamDirection::Record => Direction::Record,
            StreamDirection::Upload => Direction::Upload,
        };

        self.stream.connect(pa_direction, device, flags, None)?;
        Ok(())
    }

    /// Connect to default device
    pub fn connect_default(&mut self, flags: StreamFlags) -> Result<()> {
        self.connect(None, flags)
    }

    /// Disconnect the stream
    pub fn disconnect(&mut self) -> Result<()> {
        self.stream.disconnect()?;
        Ok(())
    }

    /// Start the stream (cork/uncork)
    pub fn cork(&mut self, cork: bool) -> Result<()> {
        self.stream.cork(cork, None)?;
        Ok(())
    }

    /// Flush the stream
    pub fn flush(&mut self) -> Result<()> {
        self.stream.flush(None)?;
        Ok(())
    }

    /// Pre-buffer data
    pub fn prebuf(&mut self) -> Result<()> {
        self.stream.prebuf(None)?;
        Ok(())
    }

    /// Trigger the stream
    pub fn trigger(&mut self) -> Result<()> {
        self.stream.trigger(None)?;
        Ok(())
    }

    /// Update sample rate
    pub fn update_sample_rate(&mut self, rate: u32) -> Result<()> {
        self.stream.update_sample_rate(rate, None)?;
        self.format.rate = rate;
        Ok(())
    }

    /// Update volume
    pub fn set_volume(&mut self, volume: &Volume) -> Result<()> {
        self.stream.set_volume(volume, None)?;
        Ok(())
    }

    /// Set mute
    pub fn set_mute(&mut self, mute: bool) -> Result<()> {
        self.stream.set_mute(mute, None)?;
        Ok(())
    }

    /// Get current stream state
    pub fn state(&self) -> PulseStreamState {
        *self.state.lock().unwrap()
    }

    /// Get stream index
    pub fn index(&self) -> u32 {
        self.stream.get_index()
    }

    /// Get device name
    pub fn device(&self) -> Option<String> {
        self.stream.get_device().map(|s| s.to_string())
    }

    /// Get sample spec
    pub fn sample_spec(&self) -> SampleSpec {
        *self.stream.get_sample_spec()
    }

    /// Get channel map
    pub fn channel_map(&self) -> ChannelMap {
        *self.stream.get_channel_map()
    }

    /// Get latency
    pub fn latency(&self) -> Result<u64> {
        Ok(self.stream.get_latency()?)
    }

    /// Get time
    pub fn time(&self) -> Result<libpulse_binding::timeval::Timeval> {
        Ok(self.stream.get_time()?)
    }

    /// Get timing info
    pub fn timing_info(&self) -> Result<libpulse_binding::stream::TimingInfo> {
        Ok(self.stream.get_timing_info()?)
    }

    /// Write data to playback stream
    pub fn write(&mut self, data: &[u8]) -> Result<()> {
        self.stream.write(data, None, 0, libpulse_binding::stream::SeekMode::Relative)?;
        Ok(())
    }

    /// Peek at record stream data
    pub fn peek(&mut self) -> Result<Option<&[u8]>> {
        Ok(self.stream.peek()?)
    }

    /// Drop peeked data
    pub fn drop(&mut self) -> Result<()> {
        self.stream.drop()?;
        Ok(())
    }

    /// Get writable size
    pub fn writable_size(&self) -> usize {
        self.stream.get_writable_size()
    }

    /// Get readable size
    pub fn readable_size(&self) -> usize {
        self.stream.get_readable_size()
    }

    /// Set write callback
    pub fn set_write_callback<F>(&mut self, callback: F)
    where
        F: FnMut(&mut [u8]) -> Result<usize> + Send + 'static,
    {
        *self.write_cb.lock().unwrap() = Some(Box::new(callback));
    }

    /// Set read callback
    pub fn set_read_callback<F>(&mut self, callback: F)
    where
        F: FnMut(&[u8]) -> Result<()> + Send + 'static,
    {
        *self.read_cb.lock().unwrap() = Some(Box::new(callback));
    }

    /// Set state callback
    pub fn set_state_callback<F>(&mut self, callback: F)
    where
        F: Fn(StreamState) + Send + 'static,
    {
        *self.state_cb.lock().unwrap() = Some(Box::new(callback));
    }

    /// Set overflow callback
    pub fn set_overflow_callback<F>(&mut self, callback: F)
    where
        F: FnMut() + Send + 'static,
    {
        *self.overflow_cb.lock().unwrap() = Some(Box::new(callback));
    }

    /// Set underflow callback
    pub fn set_underflow_callback<F>(&mut self, callback: F)
    where
        F: FnMut() + Send + 'static,
    {
        *self.underflow_cb.lock().unwrap() = Some(Box::new(callback));
    }

    /// Set starting callback
    pub fn set_starting_callback<F>(&mut self, callback: F)
    where
        F: FnMut() + Send + 'static,
    {
        *self.starting_cb.lock().unwrap() = Some(Box::new(callback));
    }

    /// Get stream direction
    pub fn direction(&self) -> StreamDirection {
        self.direction
    }

    /// Get stream format
    pub fn format(&self) -> &StreamFormat {
        &self.format
    }

    /// Get underlying stream
    pub fn inner(&self) -> &Stream {
        &self.stream
    }
}

/// Stream builder for fluent configuration
pub struct StreamBuilder {
    name: String,
    format: StreamFormat,
    direction: StreamDirection,
    proplist: HashMap<String, String>,
}

impl StreamBuilder {
    pub fn new(name: &str, direction: StreamDirection) -> Self {
        Self {
            name: name.to_string(),
            direction,
            format: StreamFormat::default(),
            proplist: HashMap::new(),
        }
    }

    pub fn format(mut self, format: StreamFormat) -> Self {
        self.format = format;
        self
    }

    pub fn rate(mut self, rate: u32) -> Self {
        self.format.rate = rate;
        self
    }

    pub fn channels(mut self, channels: u8) -> Self {
        self.format.channels = channels;
        self
    }

    pub fn sample_format(mut self, format: libpulse_binding::sample::SampleFormat) -> Self {
        self.format.format = format;
        self
    }

    pub fn channel_map(mut self, map: ChannelMap) -> Self {
        self.format.channel_map = Some(map);
        self
    }

    pub fn property(mut self, key: &str, value: &str) -> Self {
        self.proplist.insert(key.to_string(), value.to_string());
        self
    }

    pub fn build(self, context: &Context) -> Result<PulseStream> {
        let mut stream = PulseStream::new(context, &self.name, self.format, self.direction)?;
        for (k, v) in self.proplist {
            // Properties would be set on the stream's proplist
        }
        Ok(stream)
    }
}

/// High-level playback stream
pub struct PlaybackStream {
    stream: PulseStream,
}

impl PlaybackStream {
    /// Create a new playback stream
    pub fn new(context: &Context, name: &str, format: StreamFormat) -> Result<Self> {
        let stream = PulseStream::new(context, name, format, StreamDirection::Playback)?;
        Ok(Self { stream })
    }

    /// Connect and start playback
    pub fn start(&mut self, device: Option<&str>) -> Result<()> {
        self.stream.connect(device, StreamFlags::AUTOTIMING_UPDATE | StreamFlags::INTERPOLATE_TIMING)?;
        self.wait_ready()?;
        Ok(())
    }

    /// Wait for stream to be ready
    fn wait_ready(&mut self) -> Result<()> {
        loop {
            match self.stream.state() {
                PulseStreamState::Ready => return Ok(()),
                PulseStreamState::Failed => return Err(Error::Stream("Stream failed".to_string())),
                PulseStreamState::Terminated => return Err(Error::Stream("Stream terminated".to_string())),
                _ => std::thread::sleep(std::time::Duration::from_millis(10)),
            }
        }
    }

    /// Write samples (interleaved f32)
    pub fn write_f32(&mut self, samples: &[f32]) -> Result<()> {
        let bytes: Vec<u8> = samples.iter()
            .flat_map(|s| s.to_ne_bytes())
            .collect();
        self.stream.write(&bytes)
    }

    /// Write samples (interleaved i16)
    pub fn write_i16(&mut self, samples: &[i16]) -> Result<()> {
        let bytes: Vec<u8> = samples.iter()
            .flat_map(|s| s.to_ne_bytes())
            .collect();
        self.stream.write(&bytes)
    }

    /// Get available buffer space
    pub fn writable(&self) -> usize {
        self.stream.writable_size()
    }

    /// Set volume
    pub fn set_volume(&mut self, volume: &Volume) -> Result<()> {
        self.stream.set_volume(volume)
    }

    /// Set mute
    pub fn set_mute(&mut self, mute: bool) -> Result<()> {
        self.stream.set_mute(mute)
    }

    /// Cork/uncork
    pub fn cork(&mut self, cork: bool) -> Result<()> {
        self.stream.cork(cork)
    }

    /// Flush
    pub fn flush(&mut self) -> Result<()> {
        self.stream.flush()
    }

    /// Get latency
    pub fn latency(&self) -> Result<u64> {
        self.stream.latency()
    }

    /// Get underlying stream
    pub fn stream(&mut self) -> &mut PulseStream {
        &mut self.stream
    }
}

/// High-level record stream
pub struct RecordStream {
    stream: PulseStream,
}

impl RecordStream {
    /// Create a new record stream
    pub fn new(context: &Context, name: &str, format: StreamFormat) -> Result<Self> {
        let stream = PulseStream::new(context, name, format, StreamDirection::Record)?;
        Ok(Self { stream })
    }

    /// Connect and start recording
    pub fn start(&mut self, device: Option<&str>) -> Result<()> {
        self.stream.connect(device, StreamFlags::AUTOTIMING_UPDATE | StreamFlags::INTERPOLATE_TIMING)?;
        self.wait_ready()?;
        Ok(())
    }

    fn wait_ready(&mut self) -> Result<()> {
        loop {
            match self.stream.state() {
                PulseStreamState::Ready => return Ok(()),
                PulseStreamState::Failed => return Err(Error::Stream("Stream failed".to_string())),
                PulseStreamState::Terminated => return Err(Error::Stream("Stream terminated".to_string())),
                _ => std::thread::sleep(std::time::Duration::from_millis(10)),
            }
        }
    }

    /// Read samples (interleaved f32)
    pub fn read_f32(&mut self, samples: &mut [f32]) -> Result<usize> {
        let readable = self.stream.readable_size();
        let bytes_needed = samples.len() * 4;
        let to_read = readable.min(bytes_needed);

        if to_read == 0 {
            return Ok(0);
        }

        if let Some(data) = self.stream.peek()? {
            let to_read = to_read.min(data.len());
            for (i, chunk) in data[..to_read].chunks(4).enumerate() {
                if i < samples.len() {
                    samples[i] = f32::from_ne_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                }
            }
            self.stream.drop()?;
            Ok(to_read / 4)
        } else {
            Ok(0)
        }
    }

    /// Read samples (interleaved i16)
    pub fn read_i16(&mut self, samples: &mut [i16]) -> Result<usize> {
        let readable = self.stream.readable_size();
        let bytes_needed = samples.len() * 2;
        let to_read = readable.min(bytes_needed);

        if to_read == 0 {
            return Ok(0);
        }

        if let Some(data) = self.stream.peek()? {
            let to_read = to_read.min(data.len());
            for (i, chunk) in data[..to_read].chunks(2).enumerate() {
                if i < samples.len() {
                    samples[i] = i16::from_ne_bytes([chunk[0], chunk[1]]);
                }
            }
            self.stream.drop()?;
            Ok(to_read / 2)
        } else {
            Ok(0)
        }
    }

    /// Get available data
    pub fn readable(&self) -> usize {
        self.stream.readable_size()
    }

    /// Set volume
    pub fn set_volume(&mut self, volume: &Volume) -> Result<()> {
        self.stream.set_volume(volume)
    }

    /// Set mute
    pub fn set_mute(&mut self, mute: bool) -> Result<()> {
        self.stream.set_mute(mute)
    }

    /// Cork/uncork
    pub fn cork(&mut self, cork: bool) -> Result<()> {
        self.stream.cork(cork)
    }

    /// Get latency
    pub fn latency(&self) -> Result<u64> {
        self.stream.latency()
    }

    /// Get underlying stream
    pub fn stream(&mut self) -> &mut PulseStream {
        &mut self.stream
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stream_format_default() {
        let format = StreamFormat::default();
        assert_eq!(format.rate, 48000);
        assert_eq!(format.channels, 2);
    }

    #[test]
    fn test_stream_builder() {
        let builder = StreamBuilder::new("test", StreamDirection::Playback)
            .rate(44100)
            .channels(1);
        assert_eq!(builder.format.rate, 44100);
        assert_eq!(builder.format.channels, 1);
    }
}