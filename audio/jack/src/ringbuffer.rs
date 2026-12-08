//! JACK ringbuffer for lock-free audio data transfer

use jack::Ringbuffer;
use std::sync::{Arc, Mutex};

use crate::error::{Error, Result};

/// Ringbuffer wrapper for thread-safe audio data transfer
pub struct JackRingbuffer {
    ringbuffer: Ringbuffer,
    size: usize,
}

impl JackRingbuffer {
    /// Create a new ringbuffer with given size in bytes
    pub fn new(size: usize) -> Result<Self> {
        let ringbuffer = Ringbuffer::new(size)?;
        Ok(Self { ringbuffer, size })
    }

    /// Create ringbuffer for specific sample rate and duration
    pub fn for_duration(sample_rate: u32, channels: u32, duration_ms: u32) -> Result<Self> {
        let frames = (sample_rate as u64 * duration_ms as u64 / 1000) as usize;
        let size = frames * channels as usize * std::mem::size_of::<f32>();
        Self::new(size)
    }

    /// Get buffer size
    pub fn size(&self) -> usize {
        self.size
    }

    /// Get available read space
    pub fn read_space(&self) -> usize {
        self.ringbuffer.read_space()
    }

    /// Get available write space
    pub fn write_space(&self) -> usize {
        self.ringbuffer.write_space()
    }

    /// Check if empty
    pub fn is_empty(&self) -> bool {
        self.read_space() == 0
    }

    /// Check if full
    pub fn is_full(&self) -> bool {
        self.write_space() == 0
    }

    /// Reset buffer
    pub fn reset(&mut self) {
        self.ringbuffer.reset();
    }

    /// Write data (blocking if full)
    pub fn write(&mut self, data: &[u8]) -> Result<usize> {
        Ok(self.ringbuffer.write(data)?)
    }

    /// Write data (non-blocking)
    pub fn try_write(&mut self, data: &[u8]) -> Result<usize> {
        Ok(self.ringbuffer.write(data)?)
    }

    /// Read data (blocking if empty)
    pub fn read(&mut self, data: &mut [u8]) -> Result<usize> {
        Ok(self.ringbuffer.read(data)?)
    }

    /// Read data (non-blocking)
    pub fn try_read(&mut self, data: &mut [u8]) -> Result<usize> {
        Ok(self.ringbuffer.read(data)?)
    }

    /// Peek at data without removing
    pub fn peek(&mut self, data: &mut [u8]) -> Result<usize> {
        Ok(self.ringbuffer.peek(data)?)
    }

    /// Advance read pointer (skip data)
    pub fn advance_read(&mut self, count: usize) -> Result<()> {
        self.ringbuffer.advance_read(count)?;
        Ok(())
    }

    /// Advance write pointer (mark data as written)
    pub fn advance_write(&mut self, count: usize) -> Result<()> {
        self.ringbuffer.advance_write(count)?;
        Ok(())
    }

    /// Get write vector (for direct writing)
    pub fn write_vector(&mut self) -> Result<(&mut [u8], &mut [u8])> {
        Ok(self.ringbuffer.write_vector()?)
    }

    /// Get read vector (for direct reading)
    pub fn read_vector(&mut self) -> Result<(&[u8], &[u8])> {
        Ok(self.ringbuffer.read_vector()?)
    }

    /// Write f32 samples (interleaved)
    pub fn write_f32(&mut self, samples: &[f32]) -> Result<usize> {
        let bytes: Vec<u8> = samples.iter()
            .flat_map(|s| s.to_ne_bytes())
            .collect();
        self.write(&bytes).map(|b| b / 4)
    }

    /// Read f32 samples (interleaved)
    pub fn read_f32(&mut self, samples: &mut [f32]) -> Result<usize> {
        let mut bytes = vec![0u8; samples.len() * 4];
        let read = self.read(&mut bytes)?;
        for (i, chunk) in bytes.chunks(4).enumerate() {
            if i < samples.len() {
                samples[i] = f32::from_ne_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
            }
        }
        Ok(read / 4)
    }

    /// Write i16 samples (interleaved)
    pub fn write_i16(&mut self, samples: &[i16]) -> Result<usize> {
        let bytes: Vec<u8> = samples.iter()
            .flat_map(|s| s.to_ne_bytes())
            .collect();
        self.write(&bytes).map(|b| b / 2)
    }

    /// Read i16 samples (interleaved)
    pub fn read_i16(&mut self, samples: &mut [i16]) -> Result<usize> {
        let mut bytes = vec![0u8; samples.len() * 2];
        let read = self.read(&mut bytes)?;
        for (i, chunk) in bytes.chunks(2).enumerate() {
            if i < samples.len() {
                samples[i] = i16::from_ne_bytes([chunk[0], chunk[1]]);
            }
        }
        Ok(read / 2)
    }

    /// Get underlying ringbuffer
    pub fn inner(&self) -> &Ringbuffer {
        &self.ringbuffer
    }

    /// Get mutable underlying ringbuffer
    pub fn inner_mut(&mut self) -> &mut Ringbuffer {
        &mut self.ringbuffer
    }
}

/// Thread-safe ringbuffer for multi-threaded access
pub struct ThreadSafeRingbuffer {
    ringbuffer: Arc<Mutex<JackRingbuffer>>,
}

impl ThreadSafeRingbuffer {
    pub fn new(size: usize) -> Result<Self> {
        Ok(Self {
            ringbuffer: Arc::new(Mutex::new(JackRingbuffer::new(size)?)),
        })
    }

    pub fn write(&self, data: &[u8]) -> Result<usize> {
        self.ringbuffer.lock().unwrap().write(data)
    }

    pub fn try_write(&self, data: &[u8]) -> Result<usize> {
        self.ringbuffer.lock().unwrap().try_write(data)
    }

    pub fn read(&self, data: &mut [u8]) -> Result<usize> {
        self.ringbuffer.lock().unwrap().read(data)
    }

    pub fn try_read(&self, data: &mut [u8]) -> Result<usize> {
        self.ringbuffer.lock().unwrap().try_read(data)
    }

    pub fn write_f32(&self, samples: &[f32]) -> Result<usize> {
        self.ringbuffer.lock().unwrap().write_f32(samples)
    }

    pub fn read_f32(&self, samples: &mut [f32]) -> Result<usize> {
        self.ringbuffer.lock().unwrap().read_f32(samples)
    }

    pub fn read_space(&self) -> usize {
        self.ringbuffer.lock().unwrap().read_space()
    }

    pub fn write_space(&self) -> usize {
        self.ringbuffer.lock().unwrap().write_space()
    }

    pub fn reset(&self) {
        self.ringbuffer.lock().unwrap().reset();
    }

    pub fn clone_handle(&self) -> Self {
        Self {
            ringbuffer: self.ringbuffer.clone(),
        }
    }
}

/// Ringbuffer for MIDI events
pub struct MidiRingbuffer {
    ringbuffer: Ringbuffer,
}

impl MidiRingbuffer {
    pub fn new(capacity: usize) -> Result<Self> {
        // Each MIDI event: timestamp (4) + size (1) + data (variable, max 256)
        let event_size = 4 + 1 + 256;
        let size = capacity * event_size;
        Ok(Self {
            ringbuffer: Ringbuffer::new(size)?,
        })
    }

    pub fn write_event(&mut self, time: u32, data: &[u8]) -> Result<()> {
        if data.len() > 255 {
            return Err(Error::Ringbuffer("MIDI data too large".to_string()));
        }

        let mut buf = Vec::with_capacity(5 + data.len());
        buf.extend_from_slice(&time.to_ne_bytes());
        buf.push(data.len() as u8);
        buf.extend_from_slice(data);

        self.ringbuffer.write(&buf)?;
        Ok(())
    }

    pub fn read_event(&mut self) -> Result<Option<(u32, Vec<u8>)>> {
        if self.ringbuffer.read_space() < 5 {
            return Ok(None);
        }

        let mut header = [0u8; 5];
        self.ringbuffer.peek(&mut header)?;

        let time = u32::from_ne_bytes([header[0], header[1], header[2], header[3]]);
        let data_len = header[4] as usize;

        if self.ringbuffer.read_space() < 5 + data_len {
            return Ok(None);
        }

        self.ringbuffer.advance_read(5)?;

        let mut data = vec![0u8; data_len];
        self.ringbuffer.read(&mut data)?;

        Ok(Some((time, data)))
    }

    pub fn reset(&mut self) {
        self.ringbuffer.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ringbuffer_creation() {
        let rb = JackRingbuffer::new(4096);
        assert!(rb.is_ok());
    }

    #[test]
    fn test_ringbuffer_write_read() {
        let mut rb = JackRingbuffer::new(4096).unwrap();
        let data = vec![1u8, 2, 3, 4, 5];
        rb.write(&data).unwrap();

        let mut out = vec![0u8; 5];
        rb.read(&mut out).unwrap();
        assert_eq!(out, data);
    }

    #[test]
    fn test_ringbuffer_f32() {
        let mut rb = JackRingbuffer::new(4096).unwrap();
        let samples = vec![0.5f32, -0.5, 0.25, -0.25];
        rb.write_f32(&samples).unwrap();

        let mut out = vec![0.0f32; 4];
        rb.read_f32(&mut out).unwrap();
        assert!((out[0] - 0.5).abs() < 0.001);
    }

    #[test]
    fn test_midi_ringbuffer() {
        let mut rb = MidiRingbuffer::new(10).unwrap();
        rb.write_event(100, &[0x90, 0x40, 0x7F]).unwrap(); // Note on

        let event = rb.read_event().unwrap();
        assert!(event.is_some());
        let (time, data) = event.unwrap();
        assert_eq!(time, 100);
        assert_eq!(data, vec![0x90, 0x40, 0x7F]);
    }
}