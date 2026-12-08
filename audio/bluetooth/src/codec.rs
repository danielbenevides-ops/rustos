//! Bluetooth audio codecs (SBC, AAC, LDAC, CVSD, mSBC)

use std::fmt;

use crate::error::{Error, Result};

/// Codec types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodecType {
    Sbc,
    Aac,
    Ldac,
    Cvsd,
    Msbc,
    AptX,
    AptXHd,
    Lc3,
}

/// Codec configuration
#[derive(Debug, Clone)]
pub enum CodecConfiguration {
    Sbc(SbcConfig),
    Aac(AacConfig),
    Ldac(LdacConfig),
    Cvsd(CvsdConfig),
    Msbc(MsbcConfig),
}

impl CodecConfiguration {
    pub fn codec_type(&self) -> CodecType {
        match self {
            CodecConfiguration::Sbc(_) => CodecType::Sbc,
            CodecConfiguration::Aac(_) => CodecType::Aac,
            CodecConfiguration::Ldac(_) => CodecType::Ldac,
            CodecConfiguration::Cvsd(_) => CodecType::Cvsd,
            CodecConfiguration::Msbc(_) => CodecType::Msbc,
        }
    }
}

/// SBC configuration
#[derive(Debug, Clone)]
pub struct SbcConfig {
    pub sampling_rate: u32,      // 16000, 32000, 44100, 48000
    pub channels: u8,            // 1=mono, 2=stereo, 3=joint stereo, 4=dual channel
    pub block_length: u8,        // 4, 8, 12, 16
    pub subbands: u8,            // 4, 8
    pub allocation_method: u8,   // 0=loudness, 1=SNR
    pub bitpool: u8,             // 2-53 (mono/dual), 2-51 (stereo/joint)
}

impl SbcConfig {
    pub fn default_config() -> Self {
        Self {
            sampling_rate: 48000,
            channels: 2,  // Joint stereo
            block_length: 16,
            subbands: 8,
            allocation_method: 1, // SNR
            bitpool: 35,
        }
    }

    pub fn to_a2dp_bytes(&self) -> [u8; 6] {
        let mut bytes = [0u8; 6];
        bytes[0] = 0x00; // Media codec type: SBC
        bytes[1] = match self.sampling_rate {
            16000 => 0x80,
            32000 => 0x40,
            44100 => 0x20,
            48000 => 0x10,
            _ => 0x10,
        } | match self.channels {
            1 => 0x00, // Mono
            2 => 0x08, // Joint stereo
            3 => 0x04, // Stereo
            4 => 0x0C, // Dual channel
            _ => 0x08,
        };
        bytes[2] = match self.block_length {
            4 => 0x80,
            8 => 0x40,
            12 => 0x20,
            16 => 0x10,
            _ => 0x10,
        } | match self.subbands {
            4 => 0x08,
            8 => 0x04,
            _ => 0x04,
        } | match self.allocation_method {
            0 => 0x00,
            1 => 0x02,
            _ => 0x02,
        };
        bytes[3] = 0x00; // Reserved
        bytes[4] = self.bitpool.min(53); // Min bitpool
        bytes[5] = self.bitpool.min(53); // Max bitpool
        bytes
    }
}

/// AAC configuration
#[derive(Debug, Clone)]
pub struct AacConfig {
    pub sampling_rate: u32,   // 8000-96000
    pub channels: u8,         // 1, 2
    pub vbr: bool,            // Variable bitrate
    pub bitrate: u32,         // Bitrate in bps
    pub object_type: u8,      // MPEG-2/4 AAC LC, HE-AAC, etc.
}

impl AacConfig {
    pub fn default_config() -> Self {
        Self {
            sampling_rate: 48000,
            channels: 2,
            vbr: true,
            bitrate: 256000,
            object_type: 2, // AAC LC
        }
    }

    pub fn to_a2dp_bytes(&self) -> [u8; 8] {
        let mut bytes = [0u8; 8];
        bytes[0] = 0x01; // Media codec type: AAC
        bytes[1] = match self.sampling_rate {
            8000 => 0x80,
            11025 => 0x40,
            12000 => 0x20,
            16000 => 0x10,
            22050 => 0x08,
            24000 => 0x04,
            32000 => 0x02,
            44100 => 0x01,
            48000 => 0x01 | 0x80, // Extended
            _ => 0x01,
        };
        bytes[2] = (self.channels & 0x07) << 4;
        bytes[3] = if self.vbr { 0x80 } else { 0x00 };
        bytes[4] = ((self.bitrate >> 16) & 0xFF) as u8;
        bytes[5] = ((self.bitrate >> 8) & 0xFF) as u8;
        bytes[6] = (self.bitrate & 0xFF) as u8;
        bytes[7] = self.object_type;
        bytes
    }
}

/// LDAC configuration
#[derive(Debug, Clone)]
pub struct LdacConfig {
    pub sampling_rate: u32,  // 44100, 48000, 88200, 96000, 176400, 192000
    pub channels: u8,        // 1, 2
    pub bitrate: u32,        // 303000, 606000, 909000
    pub quality: u8,         // 0=auto, 1=low, 2=mid, 3=high
}

impl LdacConfig {
    pub fn default_config() -> Self {
        Self {
            sampling_rate: 96000,
            channels: 2,
            bitrate: 909000,
            quality: 0,
        }
    }

    pub fn to_a2dp_bytes(&self) -> [u8; 8] {
        let mut bytes = [0u8; 8];
        bytes[0] = 0x02; // Media codec type: LDAC (vendor)
        bytes[1] = 0xD0; // Vendor ID: Sony (0x00D0)
        bytes[2] = 0x00;
        bytes[3] = 0x00;
        bytes[4] = 0x00;
        bytes[5] = 0x00;
        bytes[6] = 0x00;
        bytes[7] = 0x00;
        // Actual LDAC config would be more complex
        bytes
    }
}

/// CVSD configuration (for HFP/HSP)
#[derive(Debug, Clone)]
pub struct CvsdConfig {
    pub sampling_rate: u32,  // 8000
}

impl CvsdConfig {
    pub fn default_config() -> Self {
        Self { sampling_rate: 8000 }
    }
}

/// mSBC configuration (for HFP wideband)
#[derive(Debug, Clone)]
pub struct MsbcConfig {
    pub sampling_rate: u32,  // 16000
}

impl MsbcConfig {
    pub fn default_config() -> Self {
        Self { sampling_rate: 16000 }
    }
}

/// Codec trait
pub trait Codec: Send + Sync {
    fn codec_type(&self) -> CodecType;
    fn encode(&mut self, pcm: &[f32]) -> Result<Vec<u8>>;
    fn decode(&mut self, data: &[u8]) -> Result<Vec<f32>>;
    fn config_bytes(&self) -> Result<Vec<u8>>;
    fn frame_size(&self) -> usize;
    fn max_output_size(&self, input_frames: usize) -> usize;
}

/// SBC encoder/decoder
pub struct SbcCodec {
    config: SbcConfig,
    encoder: Option<sbc::Encoder>,
    decoder: Option<sbc::Decoder>,
}

impl SbcCodec {
    pub fn new(config: SbcConfig) -> Result<Self> {
        let encoder = sbc::Encoder::new(
            config.sampling_rate,
            config.channels,
            config.block_length,
            config.subbands,
            config.allocation_method,
            config.bitpool,
        ).map_err(|e| Error::Codec(format!("SBC encoder init failed: {}", e)))?;

        let decoder = sbc::Decoder::new().map_err(|e| Error::Codec(format!("SBC decoder init failed: {}", e)))?;

        Ok(Self {
            config,
            encoder: Some(encoder),
            decoder: Some(decoder),
        })
    }
}

impl Codec for SbcCodec {
    fn codec_type(&self) -> CodecType {
        CodecType::Sbc
    }

    fn encode(&mut self, pcm: &[f32]) -> Result<Vec<u8>> {
        if let Some(encoder) = &mut self.encoder {
            // Convert f32 to i16
            let i16_pcm: Vec<i16> = pcm.iter()
                .map(|&s| (s.clamp(-1.0, 1.0) * 32767.0) as i16)
                .collect();

            let encoded = encoder.encode(&i16_pcm)
                .map_err(|e| Error::Codec(format!("SBC encode failed: {}", e)))?;
            Ok(encoded)
        } else {
            Err(Error::Codec("Encoder not initialized".to_string()))
        }
    }

    fn decode(&mut self, data: &[u8]) -> Result<Vec<f32>> {
        if let Some(decoder) = &mut self.decoder {
            let decoded = decoder.decode(data)
                .map_err(|e| Error::Codec(format!("SBC decode failed: {}", e)))?;

            // Convert i16 to f32
            Ok(decoded.iter().map(|&s| s as f32 / 32768.0).collect())
        } else {
            Err(Error::Codec("Decoder not initialized".to_string()))
        }
    }

    fn config_bytes(&self) -> Result<Vec<u8>> {
        Ok(self.config.to_a2dp_bytes().to_vec())
    }

    fn frame_size(&self) -> usize {
        // SBC frame size depends on config
        (self.config.block_length as usize * self.config.subbands as usize * self.config.channels as usize)
    }

    fn max_output_size(&self, input_frames: usize) -> usize {
        // Rough estimate
        input_frames * 2
    }
}

/// AAC encoder/decoder (placeholder - would use fdk-aac or similar)
pub struct AacCodec {
    config: AacConfig,
}

impl AacCodec {
    pub fn new(config: AacConfig) -> Result<Self> {
        // Would initialize fdk-aac encoder/decoder
        Ok(Self { config })
    }
}

impl Codec for AacCodec {
    fn codec_type(&self) -> CodecType {
        CodecType::Aac
    }

    fn encode(&mut self, _pcm: &[f32]) -> Result<Vec<u8>> {
        Err(Error::Codec("AAC encoding not implemented".to_string()))
    }

    fn decode(&mut self, _data: &[u8]) -> Result<Vec<f32>> {
        Err(Error::Codec("AAC decoding not implemented".to_string()))
    }

    fn config_bytes(&self) -> Result<Vec<u8>> {
        Ok(self.config.to_a2dp_bytes().to_vec())
    }

    fn frame_size(&self) -> usize {
        1024
    }

    fn max_output_size(&self, input_frames: usize) -> usize {
        input_frames * 4
    }
}

/// LDAC encoder/decoder (placeholder)
pub struct LdacCodec {
    config: LdacConfig,
}

impl LdacCodec {
    pub fn new(config: LdacConfig) -> Result<Self> {
        Ok(Self { config })
    }
}

impl Codec for LdacCodec {
    fn codec_type(&self) -> CodecType {
        CodecType::Ldac
    }

    fn encode(&mut self, _pcm: &[f32]) -> Result<Vec<u8>> {
        Err(Error::Codec("LDAC encoding not implemented".to_string()))
    }

    fn decode(&mut self, _data: &[u8]) -> Result<Vec<f32>> {
        Err(Error::Codec("LDAC decoding not implemented".to_string()))
    }

    fn config_bytes(&self) -> Result<Vec<u8>> {
        Ok(self.config.to_a2dp_bytes().to_vec())
    }

    fn frame_size(&self) -> usize {
        512
    }

    fn max_output_size(&self, input_frames: usize) -> usize {
        input_frames * 8
    }
}

/// CVSD encoder/decoder (for HFP/HSP narrowband)
pub struct CvsdCodec {
    config: CvsdConfig,
    // Would use a CVSD implementation
}

impl CvsdCodec {
    pub fn new() -> Result<Self> {
        Ok(Self { config: CvsdConfig::default_config() })
    }
}

impl Codec for CvsdCodec {
    fn codec_type(&self) -> CodecType {
        CodecType::Cvsd
    }

    fn encode(&mut self, pcm: &[f32]) -> Result<Vec<u8>> {
        // CVSD encodes 1 sample per bit at 8kHz
        // 8000 samples/sec = 1000 bytes/sec
        let mut output = Vec::with_capacity(pcm.len() / 8);
        let mut accumulator = 0i32;
        let mut bit_count = 0;
        let mut byte = 0u8;

        for &sample in pcm {
            let sample_i16 = (sample.clamp(-1.0, 1.0) * 32767.0) as i16;
            let bit = if sample_i16 >= (accumulator as i16) { 1 } else { 0 };

            byte = (byte << 1) | bit;
            bit_count += 1;

            // Update accumulator (simplified CVSD)
            if bit == 1 {
                accumulator += 100;
            } else {
                accumulator -= 100;
            }
            accumulator = accumulator.clamp(-32768, 32767);

            if bit_count == 8 {
                output.push(byte);
                bit_count = 0;
                byte = 0;
            }
        }

        if bit_count > 0 {
            output.push(byte << (8 - bit_count));
        }

        Ok(output)
    }

    fn decode(&mut self, data: &[u8]) -> Result<Vec<f32>> {
        let mut output = Vec::with_capacity(data.len() * 8);
        let mut accumulator = 0i32;

        for &byte in data {
            for i in (0..8).rev() {
                let bit = (byte >> i) & 1;
                let sample = if bit == 1 {
                    accumulator += 100;
                    1.0
                } else {
                    accumulator -= 100;
                    -1.0
                };
                accumulator = accumulator.clamp(-32768, 32767);
                output.push(sample);
            }
        }

        Ok(output)
    }

    fn config_bytes(&self) -> Result<Vec<u8>> {
        Ok(vec![0x00; 4]) // CVSD has minimal config
    }

    fn frame_size(&self) -> usize {
        160 // 20ms at 8kHz
    }

    fn max_output_size(&self, input_frames: usize) -> usize {
        input_frames / 8
    }
}

/// mSBC encoder/decoder (for HFP wideband)
pub struct MsbcCodec {
    config: MsbcConfig,
    // mSBC is essentially SBC with fixed parameters for 16kHz mono
}

impl MsbcCodec {
    pub fn new() -> Result<Self> {
        Ok(Self { config: MsbcConfig::default_config() })
    }
}

impl Codec for MsbcCodec {
    fn codec_type(&self) -> CodecType {
        CodecType::Msbc
    }

    fn encode(&mut self, pcm: &[f32]) -> Result<Vec<u8>> {
        // mSBC: 16kHz, mono, 16 blocks, 8 subbands, bitpool=26
        let config = SbcConfig {
            sampling_rate: 16000,
            channels: 1,
            block_length: 16,
            subbands: 8,
            allocation_method: 1,
            bitpool: 26,
        };

        let mut encoder = sbc::Encoder::new(
            config.sampling_rate,
            config.channels,
            config.block_length,
            config.subbands,
            config.allocation_method,
            config.bitpool,
        ).map_err(|e| Error::Codec(format!("mSBC encoder init failed: {}", e)))?;

        let i16_pcm: Vec<i16> = pcm.iter()
            .map(|&s| (s.clamp(-1.0, 1.0) * 32767.0) as i16)
            .collect();

        let encoded = encoder.encode(&i16_pcm)
            .map_err(|e| Error::Codec(format!("mSBC encode failed: {}", e)))?;

        Ok(encoded)
    }

    fn decode(&mut self, data: &[u8]) -> Result<Vec<f32>> {
        let mut decoder = sbc::Decoder::new()
            .map_err(|e| Error::Codec(format!("mSBC decoder init failed: {}", e)))?;

        let decoded = decoder.decode(data)
            .map_err(|e| Error::Codec(format!("mSBC decode failed: {}", e)))?;

        Ok(decoded.iter().map(|&s| s as f32 / 32768.0).collect())
    }

    fn config_bytes(&self) -> Result<Vec<u8>> {
        Ok(vec![0x01, 0x00, 0x1A, 0x00]) // mSBC config
    }

    fn frame_size(&self) -> usize {
        240 // 15ms at 16kHz (120 samples * 2)
    }

    fn max_output_size(&self, input_frames: usize) -> usize {
        input_frames / 2
    }
}

impl fmt::Debug for CodecType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CodecType::Sbc => write!(f, "SBC"),
            CodecType::Aac => write!(f, "AAC"),
            CodecType::Ldac => write!(f, "LDAC"),
            CodecType::Cvsd => write!(f, "CVSD"),
            CodecType::Msbc => write!(f, "mSBC"),
            CodecType::AptX => write!(f, "aptX"),
            CodecType::AptXHd => write!(f, "aptX HD"),
            CodecType::Lc3 => write!(f, "LC3"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sbc_config_bytes() {
        let config = SbcConfig::default_config();
        let bytes = config.to_a2dp_bytes();
        assert_eq!(bytes[0], 0x00); // SBC
    }

    #[test]
    fn test_cvsd_codec() {
        let mut codec = CvsdCodec::new().unwrap();
        let pcm = vec![0.5f32; 160];
        let encoded = codec.encode(&pcm).unwrap();
        assert_eq!(encoded.len(), 20); // 160 samples / 8 = 20 bytes

        let decoded = codec.decode(&encoded).unwrap();
        assert_eq!(decoded.len(), 160);
    }

    #[test]
    fn test_codec_type_debug() {
        assert_eq!(format!("{:?}", CodecType::Sbc), "SBC");
        assert_eq!(format!("{:?}", CodecType::Msbc), "mSBC");
    }
}