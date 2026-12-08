//! ALSA PCM (Pulse Code Modulation) interface

use alsa::pcm::{PCM, HwParams, SwParams, Format, Access, State, Direction};
use alsa::AsyncHandler;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::error::{Error, Result};

/// PCM stream configuration
#[derive(Debug, Clone)]
pub struct PcmConfig {
    pub device: String,
    pub direction: Direction,
    pub format: Format,
    pub rate: u32,
    pub channels: u32,
    pub period_size: u32,
    pub buffer_size: u32,
    pub access: Access,
    pub start_threshold: u32,
    pub stop_threshold: u32,
    pub silence_threshold: u32,
    pub silence_size: u32,
}

impl Default for PcmConfig {
    fn default() -> Self {
        Self {
            device: "default".to_string(),
            direction: Direction::Playback,
            format: Format::S16LE,
            rate: 48000,
            channels: 2,
            period_size: 1024,
            buffer_size: 4096,
            access: Access::RWInterleaved,
            start_threshold: 1024,
            stop_threshold: 4096,
            silence_threshold: 0,
            silence_size: 0,
        }
    }
}

/// PCM stream states
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PcmState {
    Open,
    Setup,
    Prepared,
    Running,
    XRun,
    Draining,
    Paused,
    Suspended,
    Disconnected,
}

/// PCM handler trait for callbacks
pub trait PcmHandler: Send + Sync {
    fn on_read(&mut self, buffer: &mut [u8], frames: u32) -> Result<u32>;
    fn on_write(&mut self, buffer: &[u8], frames: u32) -> Result<u32>;
    fn on_state_change(&mut self, state: PcmState);
    fn on_xrun(&mut self);
    fn on_suspend(&mut self);
    fn on_resume(&mut self);
}

/// Default empty handler
pub struct NullHandler;

impl PcmHandler for NullHandler {
    fn on_read(&mut self, _buffer: &mut [u8], _frames: u32) -> Result<u32> { Ok(0) }
    fn on_write(&mut self, _buffer: &[u8], _frames: u32) -> Result<u32> { Ok(0) }
    fn on_state_change(&mut self, _state: PcmState) {}
    fn on_xrun(&mut self) {}
    fn on_suspend(&mut self) {}
    fn on_resume(&mut self) {}
}

/// ALSA PCM wrapper
pub struct AlsaPcm {
    pcm: PCM,
    config: PcmConfig,
    state: Arc<Mutex<PcmState>>,
    handler: Arc<Mutex<Box<dyn PcmHandler>>>,
}

impl AlsaPcm {
    /// Open a PCM device
    pub fn open(config: PcmConfig) -> Result<Self> {
        let pcm = PCM::new(&config.device, config.direction, false)?;
        Ok(Self {
            pcm,
            config,
            state: Arc::new(Mutex::new(PcmState::Open)),
            handler: Arc::new(Mutex::new(Box::new(NullHandler))),
        })
    }

    /// Open with default config
    pub fn open_default(direction: Direction) -> Result<Self> {
        let mut config = PcmConfig::default();
        config.direction = direction;
        Self::open(config)
    }

    /// Set hardware parameters
    pub fn set_hw_params(&mut self) -> Result<()> {
        let hw_params = HwParams::any(&self.pcm)?;
        hw_params.set_access(self.config.access)?;
        hw_params.set_format(self.config.format)?;
        hw_params.set_rate(self.config.rate, alsa::ValueOr::Nearest)?;
        hw_params.set_channels(self.config.channels)?;
        hw_params.set_period_size(self.config.period_size, alsa::ValueOr::Nearest)?;
        hw_params.set_buffer_size(self.config.buffer_size, alsa::ValueOr::Nearest)?;

        self.pcm.hw_params(&hw_params)?;

        *self.state.lock().unwrap() = PcmState::Setup;
        Ok(())
    }

    /// Set software parameters
    pub fn set_sw_params(&mut self) -> Result<()> {
        let sw_params = SwParams::current(&self.pcm)?;
        sw_params.set_start_threshold(self.config.start_threshold)?;
        sw_params.set_stop_threshold(self.config.stop_threshold)?;
        sw_params.set_silence_threshold(self.config.silence_threshold)?;
        sw_params.set_silence_size(self.config.silence_size)?;
        self.pcm.sw_params(&sw_params)?;

        *self.state.lock().unwrap() = PcmState::Prepared;
        Ok(())
    }

    /// Prepare the PCM for use
    pub fn prepare(&mut self) -> Result<()> {
        self.pcm.prepare()?;
        *self.state.lock().unwrap() = PcmState::Prepared;
        Ok(())
    }

    /// Start the PCM stream
    pub fn start(&mut self) -> Result<()> {
        self.pcm.start()?;
        *self.state.lock().unwrap() = PcmState::Running;
        Ok(())
    }

    /// Stop the PCM stream (drain)
    pub fn drain(&mut self) -> Result<()> {
        self.pcm.drain()?;
        *self.state.lock().unwrap() = PcmState::Setup;
        Ok(())
    }

    /// Drop the PCM stream (abort)
    pub fn drop(&mut self) -> Result<()> {
        self.pcm.drop()?;
        *self.state.lock().unwrap() = PcmState::Setup;
        Ok(())
    }

    /// Pause the PCM stream
    pub fn pause(&mut self, enable: bool) -> Result<()> {
        self.pcm.pause(enable)?;
        *self.state.lock().unwrap() = if enable {
            PcmState::Paused
        } else {
            PcmState::Running
        };
        Ok(())
    }

    /// Resume from suspend
    pub fn resume(&mut self) -> Result<()> {
        self.pcm.resume()?;
        *self.state.lock().unwrap() = PcmState::Running;
        Ok(())
    }

    /// Write playback data
    pub fn write(&mut self, buffer: &[u8]) -> Result<u32> {
        let frames = buffer.len() / (self.config.channels as usize * self.bytes_per_frame());
        let written = self.pcm.writei(buffer)?;
        Ok(written as u32)
    }

    /// Read capture data
    pub fn read(&mut self, buffer: &mut [u8]) -> Result<u32> {
        let frames = buffer.len() / (self.config.channels as usize * self.bytes_per_frame());
        let read = self.pcm.readi(buffer)?;
        Ok(read as u32)
    }

    /// Write with async handler
    pub fn write_async(&mut self, buffer: &[u8]) -> Result<u32> {
        let mut handler = self.handler.lock().unwrap();
        let frames = buffer.len() / (self.config.channels as usize * self.bytes_per_frame());
        handler.on_write(buffer, frames as u32)
    }

    /// Read with async handler
    pub fn read_async(&mut self, buffer: &mut [u8]) -> Result<u32> {
        let mut handler = self.handler.lock().unwrap();
        let frames = buffer.len() / (self.config.channels as usize * self.bytes_per_frame());
        handler.on_read(buffer, frames as u32)
    }

    /// Get current state
    pub fn state(&self) -> PcmState {
        *self.state.lock().unwrap()
    }

    /// Get current hardware state
    pub fn hw_state(&self) -> Result<State> {
        Ok(self.pcm.state()?)
    }

    /// Get delay in frames
    pub fn delay(&self) -> Result<u32> {
        Ok(self.pcm.delay()? as u32)
    }

    /// Get available frames for writing
    pub fn avail(&self) -> Result<u32> {
        Ok(self.pcm.avail()? as u32)
    }

    /// Get available frames for reading
    pub fn avail_update(&self) -> Result<u32> {
        Ok(self.pcm.avail_update()? as u32)
    }

    /// Set handler
    pub fn set_handler<H: PcmHandler + 'static>(&mut self, handler: H) {
        *self.handler.lock().unwrap() = Box::new(handler);
    }

    /// Get config
    pub fn config(&self) -> &PcmConfig {
        &self.config
    }

    /// Get bytes per frame
    pub fn bytes_per_frame(&self) -> usize {
        self.config.channels as usize * self.bytes_per_sample()
    }

    /// Get bytes per sample
    pub fn bytes_per_sample(&self) -> usize {
        match self.config.format {
            Format::S8 | Format::U8 => 1,
            Format::S16LE | Format::S16BE | Format::U16LE | Format::U16BE => 2,
            Format::S24LE | Format::S24BE | Format::U24LE | Format::U24BE => 3,
            Format::S32LE | Format::S32BE | Format::U32LE | Format::U32BE | Format::FLOAT_LE | Format::FLOAT_BE => 4,
            Format::FLOAT64_LE | Format::FLOAT64_BE => 8,
            _ => 2,
        }
    }

    /// Get poll descriptors for async I/O
    pub fn poll_descriptors(&self) -> Result<Vec<std::os::unix::io::RawFd>> {
        Ok(self.pcm.poll_descriptors()?)
    }

    /// Wait for I/O readiness
    pub fn wait(&self, timeout: Duration) -> Result<u32> {
        Ok(self.pcm.wait(timeout.as_millis() as i32)? as u32)
    }

    /// Recover from error
    pub fn recover(&mut self, err: i32, silent: bool) -> Result<()> {
        self.pcm.recover(err, silent)?;
        Ok(())
    }

    /// Get underlying PCM
    pub fn inner(&self) -> &PCM {
        &self.pcm
    }
}

/// PCM builder for fluent configuration
pub struct PcmBuilder {
    config: PcmConfig,
}

impl PcmBuilder {
    pub fn new() -> Self {
        Self { config: PcmConfig::default() }
    }

    pub fn device(mut self, device: &str) -> Self {
        self.config.device = device.to_string();
        self
    }

    pub fn direction(mut self, direction: Direction) -> Self {
        self.config.direction = direction;
        self
    }

    pub fn format(mut self, format: Format) -> Self {
        self.config.format = format;
        self
    }

    pub fn rate(mut self, rate: u32) -> Self {
        self.config.rate = rate;
        self
    }

    pub fn channels(mut self, channels: u32) -> Self {
        self.config.channels = channels;
        self
    }

    pub fn period_size(mut self, period_size: u32) -> Self {
        self.config.period_size = period_size;
        self
    }

    pub fn buffer_size(mut self, buffer_size: u32) -> Self {
        self.config.buffer_size = buffer_size;
        self
    }

    pub fn access(mut self, access: Access) -> Self {
        self.config.access = access;
        self
    }

    pub fn build(self) -> Result<AlsaPcm> {
        let mut pcm = AlsaPcm::open(self.config)?;
        pcm.set_hw_params()?;
        pcm.set_sw_params()?;
        pcm.prepare()?;
        Ok(pcm)
    }
}

impl Default for PcmBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// High-level PCM stream for easier use
pub struct PcmStream {
    pcm: AlsaPcm,
    running: bool,
}

impl PcmStream {
    /// Create a playback stream
    pub fn playback(device: &str, rate: u32, channels: u32) -> Result<Self> {
        let pcm = PcmBuilder::new()
            .device(device)
            .direction(Direction::Playback)
            .rate(rate)
            .channels(channels)
            .build()?;
        Ok(Self { pcm, running: false })
    }

    /// Create a capture stream
    pub fn capture(device: &str, rate: u32, channels: u32) -> Result<Self> {
        let pcm = PcmBuilder::new()
            .device(device)
            .direction(Direction::Capture)
            .rate(rate)
            .channels(channels)
            .build()?;
        Ok(Self { pcm, running: false })
    }

    /// Start the stream
    pub fn start(&mut self) -> Result<()> {
        self.pcm.start()?;
        self.running = true;
        Ok(())
    }

    /// Stop the stream
    pub fn stop(&mut self) -> Result<()> {
        self.pcm.drain()?;
        self.running = false;
        Ok(())
    }

    /// Write samples (interleaved)
    pub fn write_i16(&mut self, samples: &[i16]) -> Result<u32> {
        let bytes: Vec<u8> = samples.iter()
            .flat_map(|s| s.to_le_bytes())
            .collect();
        self.pcm.write(&bytes)
    }

    /// Write f32 samples
    pub fn write_f32(&mut self, samples: &[f32]) -> Result<u32> {
        let bytes: Vec<u8> = samples.iter()
            .flat_map(|s| s.to_le_bytes())
            .collect();
        self.pcm.write(&bytes)
    }

    /// Read samples (interleaved)
    pub fn read_i16(&mut self, samples: &mut [i16]) -> Result<u32> {
        let mut bytes = vec![0u8; samples.len() * 2];
        let frames = self.pcm.read(&mut bytes)?;
        for (i, chunk) in bytes.chunks(2).enumerate() {
            if i < samples.len() {
                samples[i] = i16::from_le_bytes([chunk[0], chunk[1]]);
            }
        }
        Ok(frames)
    }

    /// Read f32 samples
    pub fn read_f32(&mut self, samples: &mut [f32]) -> Result<u32> {
        let mut bytes = vec![0u8; samples.len() * 4];
        let frames = self.pcm.read(&mut bytes)?;
        for (i, chunk) in bytes.chunks(4).enumerate() {
            if i < samples.len() {
                samples[i] = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
            }
        }
        Ok(frames)
    }

    /// Check if running
    pub fn is_running(&self) -> bool {
        self.running
    }

    /// Get available frames
    pub fn avail(&self) -> Result<u32> {
        self.pcm.avail()
    }

    /// Get underlying PCM
    pub fn pcm(&mut self) -> &mut AlsaPcm {
        &mut self.pcm
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pcm_config_default() {
        let config = PcmConfig::default();
        assert_eq!(config.rate, 48000);
        assert_eq!(config.channels, 2);
        assert_eq!(config.format, Format::S16LE);
    }

    #[test]
    fn test_pcm_builder() {
        let builder = PcmBuilder::new()
            .device("default")
            .rate(44100)
            .channels(1);
        assert_eq!(builder.config.rate, 44100);
        assert_eq!(builder.config.channels, 1);
    }
}