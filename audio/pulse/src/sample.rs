//! PulseAudio sample handling

use libpulse_binding::sample::{SampleSpec, SampleFormat, ChannelMap, ChannelPosition};
use libpulse_binding::volume::Volume;
use std::fmt;

/// Sample format helpers
pub mod format {
    use libpulse_binding::sample::SampleFormat;

    /// Check if format is signed integer
    pub fn is_signed(format: SampleFormat) -> bool {
        matches!(format,
            SampleFormat::S16LE | SampleFormat::S16BE |
            SampleFormat::S24LE | SampleFormat::S24BE |
            SampleFormat::S32LE | SampleFormat::S32BE
        )
    }

    /// Check if format is unsigned integer
    pub fn is_unsigned(format: SampleFormat) -> bool {
        matches!(format,
            SampleFormat::U8 | SampleFormat::U16LE | SampleFormat::U16BE |
            SampleFormat::U24LE | SampleFormat::U24BE | SampleFormat::U32LE | SampleFormat::U32BE
        )
    }

    /// Check if format is float
    pub fn is_float(format: SampleFormat) -> bool {
        matches!(format,
            SampleFormat::FLOAT32LE | SampleFormat::FLOAT32BE |
            SampleFormat::FLOAT64LE | SampleFormat::FLOAT64BE
        )
    }

    /// Get bytes per sample
    pub fn bytes_per_sample(format: SampleFormat) -> usize {
        match format {
            SampleFormat::U8 => 1,
            SampleFormat::S16LE | SampleFormat::S16BE |
            SampleFormat::U16LE | SampleFormat::U16BE => 2,
            SampleFormat::S24LE | SampleFormat::S24BE |
            SampleFormat::U24LE | SampleFormat::U24BE => 3,
            SampleFormat::S32LE | SampleFormat::S32BE |
            SampleFormat::U32LE | SampleFormat::U32BE |
            SampleFormat::FLOAT32LE | SampleFormat::FLOAT32BE => 4,
            SampleFormat::FLOAT64LE | SampleFormat::FLOAT64BE => 8,
            _ => 0,
        }
    }

    /// Get format name
    pub fn name(format: SampleFormat) -> &'static str {
        match format {
            SampleFormat::U8 => "u8",
            SampleFormat::S16LE => "s16le",
            SampleFormat::S16BE => "s16be",
            SampleFormat::S24LE => "s24le",
            SampleFormat::S24BE => "s24be",
            SampleFormat::S32LE => "s32le",
            SampleFormat::S32BE => "s32be",
            SampleFormat::U16LE => "u16le",
            SampleFormat::U16BE => "u16be",
            SampleFormat::U24LE => "u24le",
            SampleFormat::U24BE => "u24be",
            SampleFormat::U32LE => "u32le",
            SampleFormat::U32BE => "u32be",
            SampleFormat::FLOAT32LE => "float32le",
            SampleFormat::FLOAT32BE => "float32be",
            SampleFormat::FLOAT64LE => "float64le",
            SampleFormat::FLOAT64BE => "float64be",
            _ => "unknown",
        }
    }
}

/// Sample specification builder
pub struct SampleSpecBuilder {
    format: SampleFormat,
    rate: u32,
    channels: u8,
}

impl SampleSpecBuilder {
    pub fn new() -> Self {
        Self {
            format: SampleFormat::FLOAT32NE,
            rate: 48000,
            channels: 2,
        }
    }

    pub fn format(mut self, format: SampleFormat) -> Self {
        self.format = format;
        self
    }

    pub fn rate(mut self, rate: u32) -> Self {
        self.rate = rate;
        self
    }

    pub fn channels(mut self, channels: u8) -> Self {
        self.channels = channels;
        self
    }

    pub fn build(self) -> SampleSpec {
        SampleSpec {
            format: self.format,
            rate: self.rate,
            channels: self.channels,
        }
    }

    /// Create from string (e.g., "s16le", "float32le")
    pub fn from_str(s: &str) -> Option<Self> {
        let format = match s.to_lowercase().as_str() {
            "u8" => SampleFormat::U8,
            "s16le" => SampleFormat::S16LE,
            "s16be" => SampleFormat::S16BE,
            "s24le" => SampleFormat::S24LE,
            SampleFormat::S24BE => SampleFormat::S24BE,
            "s32le" => SampleFormat::S32LE,
            "s32be" => SampleFormat::S32BE,
            "u16le" => SampleFormat::U16LE,
            "u16be" => SampleFormat::U16BE,
            "u24le" => SampleFormat::U24LE,
            "u24be" => SampleFormat::U24BE,
            "u32le" => SampleFormat::U32LE,
            "u32be" => SampleFormat::U32BE,
            "float32le" => SampleFormat::FLOAT32LE,
            "float32be" => SampleFormat::FLOAT32BE,
            "float64le" => SampleFormat::FLOAT64LE,
            "float64be" => SampleFormat::FLOAT64BE,
            _ => return None,
        };
        Some(Self::new().format(format))
    }
}

impl Default for SampleSpecBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// Channel map builder
pub struct ChannelMapBuilder {
    map: ChannelMap,
}

impl ChannelMapBuilder {
    pub fn new(channels: u8) -> Self {
        Self {
            map: ChannelMap::new_default(channels).unwrap(),
        }
    }

    pub fn mono() -> Self {
        let mut map = ChannelMap::new();
        map.set_channels(1);
        map.map[0] = ChannelPosition::Mono;
        Self { map }
    }

    pub fn stereo() -> Self {
        let mut map = ChannelMap::new();
        map.set_channels(2);
        map.map[0] = ChannelPosition::FrontLeft;
        map.map[1] = ChannelPosition::FrontRight;
        Self { map }
    }

    pub fn surround21() -> Self {
        let mut map = ChannelMap::new();
        map.set_channels(3);
        map.map[0] = ChannelPosition::FrontLeft;
        map.map[1] = ChannelPosition::FrontRight;
        map.map[2] = ChannelPosition::Lfe;
        Self { map }
    }

    pub fn surround40() -> Self {
        let mut map = ChannelMap::new();
        map.set_channels(4);
        map.map[0] = ChannelPosition::FrontLeft;
        map.map[1] = ChannelPosition::FrontRight;
        map.map[2] = ChannelPosition::RearLeft;
        map.map[3] = ChannelPosition::RearRight;
        Self { map }
    }

    pub fn surround51() -> Self {
        let mut map = ChannelMap::new();
        map.set_channels(6);
        map.map[0] = ChannelPosition::FrontLeft;
        map.map[1] = ChannelPosition::FrontRight;
        map.map[2] = ChannelPosition::FrontCenter;
        map.map[3] = ChannelPosition::Lfe;
        map.map[4] = ChannelPosition::RearLeft;
        map.map[5] = ChannelPosition::RearRight;
        Self { map }
    }

    pub fn surround71() -> Self {
        let mut map = ChannelMap::new();
        map.set_channels(8);
        map.map[0] = ChannelPosition::FrontLeft;
        map.map[1] = ChannelPosition::FrontRight;
        map.map[2] = ChannelPosition::FrontCenter;
        map.map[3] = ChannelPosition::Lfe;
        map.map[4] = ChannelPosition::RearLeft;
        map.map[5] = ChannelPosition::RearRight;
        map.map[6] = ChannelPosition::SideLeft;
        map.map[7] = ChannelPosition::SideRight;
        Self { map }
    }

    pub fn set_channel(mut self, index: usize, position: ChannelPosition) -> Self {
        if index < self.map.channels as usize {
            self.map.map[index] = position;
        }
        self
    }

    pub fn build(self) -> ChannelMap {
        self.map
    }
}

/// Audio buffer for sample conversion
pub struct AudioBuffer {
    data: Vec<u8>,
    spec: SampleSpec,
}

impl AudioBuffer {
    /// Create new buffer with capacity for frames
    pub fn new(spec: SampleSpec, frames: usize) -> Self {
        let bytes_per_frame = spec.channels as usize * format::bytes_per_sample(spec.format);
        Self {
            data: vec![0u8; frames * bytes_per_frame],
            spec,
        }
    }

    /// Create from raw data
    pub fn from_data(data: Vec<u8>, spec: SampleSpec) -> Self {
        Self { data, spec }
    }

    /// Get raw data
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// Get mutable raw data
    pub fn data_mut(&mut self) -> &mut [u8] {
        &mut self.data
    }

    /// Get sample spec
    pub fn spec(&self) -> &SampleSpec {
        &self.spec
    }

    /// Get number of frames
    pub fn frames(&self) -> usize {
        let bytes_per_frame = self.spec.channels as usize * format::bytes_per_sample(self.spec.format);
        self.data.len() / bytes_per_frame
    }

    /// Get bytes per frame
    pub fn bytes_per_frame(&self) -> usize {
        self.spec.channels as usize * format::bytes_per_sample(self.spec.format)
    }

    /// Convert to f32 samples (interleaved)
    pub fn to_f32(&self) -> Vec<f32> {
        let frames = self.frames();
        let channels = self.spec.channels as usize;
        let mut out = Vec::with_capacity(frames * channels);

        match self.spec.format {
            SampleFormat::FLOAT32NE | SampleFormat::FLOAT32LE | SampleFormat::FLOAT32BE => {
                for chunk in self.data.chunks(4) {
                    if chunk.len() == 4 {
                        out.push(f32::from_ne_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
                    }
                }
            }
            SampleFormat::S16NE | SampleFormat::S16LE | SampleFormat::S16BE => {
                for chunk in self.data.chunks(2) {
                    if chunk.len() == 2 {
                        let val = i16::from_ne_bytes([chunk[0], chunk[1]]);
                        out.push(val as f32 / 32768.0);
                    }
                }
            }
            SampleFormat::S24LE | SampleFormat::S24BE => {
                for chunk in self.data.chunks(3) {
                    if chunk.len() == 3 {
                        let val = if self.spec.format == SampleFormat::S24LE {
                            i32::from_le_bytes([chunk[0], chunk[1], chunk[2], 0]) >> 8
                        } else {
                            i32::from_be_bytes([0, chunk[0], chunk[1], chunk[2]]) >> 8
                        };
                        out.push(val as f32 / 8388608.0);
                    }
                }
            }
            SampleFormat::S32LE | SampleFormat::S32BE => {
                for chunk in self.data.chunks(4) {
                    if chunk.len() == 4 {
                        let val = if self.spec.format == SampleFormat::S32LE {
                            i32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]])
                        } else {
                            i32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]])
                        };
                        out.push(val as f32 / 2147483648.0);
                    }
                }
            }
            _ => {}
        }

        out
    }

    /// Convert from f32 samples (interleaved)
    pub fn from_f32(samples: &[f32], spec: SampleSpec) -> Self {
        let mut buffer = Self::new(spec, samples.len() / spec.channels as usize);
        let bytes_per_sample = format::bytes_per_sample(spec.format);

        match spec.format {
            SampleFormat::FLOAT32NE | SampleFormat::FLOAT32LE | SampleFormat::FLOAT32BE => {
                for (i, &sample) in samples.iter().enumerate() {
                    let bytes = sample.to_ne_bytes();
                    let offset = i * 4;
                    if offset + 4 <= buffer.data.len() {
                        buffer.data[offset..offset+4].copy_from_slice(&bytes);
                    }
                }
            }
            SampleFormat::S16NE | SampleFormat::S16LE | SampleFormat::S16BE => {
                for (i, &sample) in samples.iter().enumerate() {
                    let val = (sample.clamp(-1.0, 1.0) * 32767.0) as i16;
                    let bytes = val.to_ne_bytes();
                    let offset = i * 2;
                    if offset + 2 <= buffer.data.len() {
                        buffer.data[offset..offset+2].copy_from_slice(&bytes);
                    }
                }
            }
            _ => {}
        }

        buffer
    }
}

/// Sample conversion utilities
pub mod convert {
    use super::*;

    /// Convert between sample formats
    pub fn convert_buffer(
        src: &AudioBuffer,
        dst_format: SampleFormat,
    ) -> AudioBuffer {
        let f32_samples = src.to_f32();
        AudioBuffer::from_f32(&f32_samples, SampleSpec {
            format: dst_format,
            rate: src.spec.rate,
            channels: src.spec.channels,
        })
    }

    /// Resample buffer (simple linear interpolation)
    pub fn resample_buffer(
        src: &AudioBuffer,
        dst_rate: u32,
    ) -> AudioBuffer {
        if src.spec.rate == dst_rate {
            return AudioBuffer::from_data(src.data.clone(), src.spec);
        }

        let f32_samples = src.to_f32();
        let channels = src.spec.channels as usize;
        let src_rate = src.spec.rate as f64;
        let dst_rate_f = dst_rate as f64;
        let ratio = src_rate / dst_rate_f;

        let src_frames = f32_samples.len() / channels;
        let dst_frames = (src_frames as f64 / ratio) as usize;

        let mut dst_samples = Vec::with_capacity(dst_frames * channels);

        for ch in 0..channels {
            for i in 0..dst_frames {
                let src_pos = i as f64 * ratio;
                let src_idx = src_pos as usize;
                let frac = src_pos - src_idx as f64;

                let sample = if src_idx + 1 < src_frames {
                    let s0 = f32_samples[src_idx * channels + ch];
                    let s1 = f32_samples[(src_idx + 1) * channels + ch];
                    s0 + (s1 - s0) * frac as f32
                } else if src_idx < src_frames {
                    f32_samples[src_idx * channels + ch]
                } else {
                    0.0
                };

                dst_samples.push(sample);
            }
        }

        AudioBuffer::from_f32(&dst_samples, SampleSpec {
            format: src.spec.format,
            rate: dst_rate,
            channels: src.spec.channels,
        })
    }

    /// Mix two buffers (additive)
    pub fn mix_buffers(dst: &mut AudioBuffer, src: &AudioBuffer, gain: f32) {
        let dst_f32 = dst.to_f32();
        let src_f32 = src.to_f32();
        let frames = dst_f32.len().min(src_f32.len());

        let mut mixed = Vec::with_capacity(frames);
        for i in 0..frames {
            mixed.push((dst_f32[i] + src_f32[i] * gain).clamp(-1.0, 1.0));
        }

        *dst = AudioBuffer::from_f32(&mixed, dst.spec);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sample_spec_builder() {
        let spec = SampleSpecBuilder::new()
            .format(SampleFormat::S16LE)
            .rate(44100)
            .channels(2)
            .build();
        assert_eq!(spec.format, SampleFormat::S16LE);
        assert_eq!(spec.rate, 44100);
        assert_eq!(spec.channels, 2);
    }

    #[test]
    fn test_channel_map_builders() {
        let mono = ChannelMapBuilder::mono().build();
        assert_eq!(mono.channels, 1);

        let stereo = ChannelMapBuilder::stereo().build();
        assert_eq!(stereo.channels, 2);

        let surround51 = ChannelMapBuilder::surround51().build();
        assert_eq!(surround51.channels, 6);
    }

    #[test]
    fn test_audio_buffer() {
        let spec = SampleSpecBuilder::new().build();
        let buffer = AudioBuffer::new(spec, 1024);
        assert_eq!(buffer.frames(), 1024);
    }

    #[test]
    fn test_format_conversion() {
        let spec = SampleSpecBuilder::new()
            .format(SampleFormat::FLOAT32LE)
            .build();
        let mut buffer = AudioBuffer::new(spec, 100);
        let samples: Vec<f32> = (0..200).map(|i| (i as f32 * 0.01).sin()).collect();
        buffer = AudioBuffer::from_f32(&samples, spec);

        let converted = convert::convert_buffer(&buffer, SampleFormat::S16LE);
        assert_eq!(converted.spec.format, SampleFormat::S16LE);
    }
}