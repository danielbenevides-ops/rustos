//! A2DP (Advanced Audio Distribution Profile) implementation

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;

use crate::bluez::BlueZDevice;
use crate::codec::{Codec, CodecType, CodecConfiguration, SbcCodec, AacCodec, LdacCodec};
use crate::device::{BluetoothDevice, DeviceAddress};
use crate::error::{Error, Result};

/// A2DP role
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum A2dpRole {
    Source,
    Sink,
}

/// A2DP stream state
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum A2dpState {
    Idle,
    Connecting,
    Connected,
    Streaming,
    Suspended,
    Disconnecting,
}

/// A2DP codec capabilities
#[derive(Debug, Clone)]
pub struct A2dpCodecCapabilities {
    pub codec_type: CodecType,
    pub configuration: CodecConfiguration,
    pub supported_sampling_rates: Vec<u32>,
    pub supported_channels: Vec<u8>,
    pub supported_block_lengths: Vec<u8>,
    pub supported_subbands: Vec<u8>,
    pub supported_allocation_methods: Vec<u8>,
    pub min_bitpool: u8,
    pub max_bitpool: u8,
}

/// A2DP endpoint
#[derive(Debug, Clone)]
pub struct A2dpEndpoint {
    pub path: String,
    pub uuid: String,
    pub codec: A2dpCodecCapabilities,
    pub role: A2dpRole,
}

/// A2DP transport
#[derive(Debug)]
pub struct A2dpTransport {
    pub fd: i32,
    pub mtu: u16,
    pub codec: CodecType,
    pub configuration: Vec<u8>,
}

/// A2DP session
pub struct A2dpSession {
    device: BluetoothDevice,
    role: A2dpRole,
    state: Arc<Mutex<A2dpState>>,
    endpoint: Option<A2dpEndpoint>,
    transport: Option<A2dpTransport>,
    codec: Option<Box<dyn Codec>>,
    callbacks: Arc<Mutex<A2dpCallbacks>>,
}

#[derive(Default)]
struct A2dpCallbacks {
    on_state_change: Option<Box<dyn Fn(A2dpState) + Send + Sync>>,
    on_data: Option<Box<dyn Fn(&[u8]) + Send + Sync>>,
    on_codec_configured: Option<Box<dyn Fn(&CodecConfiguration) + Send + Sync>>,
}

impl A2dpSession {
    /// Create new A2DP session
    pub async fn new(device: BluetoothDevice, role: A2dpRole) -> Result<Self> {
        Ok(Self {
            device,
            role,
            state: Arc::new(Mutex::new(A2dpState::Idle)),
            endpoint: None,
            transport: None,
            codec: None,
            callbacks: Arc::new(Mutex::new(A2dpCallbacks::default())),
        })
    }

    /// Get device
    pub fn device(&self) -> &BluetoothDevice {
        &self.device
    }

    /// Get role
    pub fn role(&self) -> A2dpRole {
        self.role
    }

    /// Get current state
    pub async fn state(&self) -> A2dpState {
        *self.state.lock().await
    }

    /// Set state callback
    pub async fn set_state_callback<F>(&self, callback: F)
    where
        F: Fn(A2dpState) + Send + Sync + 'static,
    {
        self.callbacks.lock().await.on_state_change = Some(Box::new(callback));
    }

    /// Set data callback
    pub async fn set_data_callback<F>(&self, callback: F)
    where
        F: Fn(&[u8]) + Send + Sync + 'static,
    {
        self.callbacks.lock().await.on_data = Some(Box::new(callback));
    }

    /// Set codec configured callback
    pub async fn set_codec_callback<F>(&self, callback: F)
    where
        F: Fn(&CodecConfiguration) + Send + Sync + 'static,
    {
        self.callbacks.lock().await.on_codec_configured = Some(Box::new(callback));
    }

    /// Discover endpoints
    pub async fn discover_endpoints(&mut self, bluez_device: &BlueZDevice) -> Result<Vec<A2dpEndpoint>> {
        // In real implementation, this would use BlueZ MediaEndpoint1 interface
        // For now, return mock endpoints based on device capabilities
        let mut endpoints = Vec::new();

        if self.device.supports_a2dp() {
            // SBC is mandatory
            endpoints.push(A2dpEndpoint {
                path: format!("{}/endpoint/sbc", self.device.path),
                uuid: "0000110d-0000-1000-8000-00805f9b34fb".to_string(),
                codec: A2dpCodecCapabilities {
                    codec_type: CodecType::Sbc,
                    configuration: CodecConfiguration::Sbc(SbcCodec::default_config()),
                    supported_sampling_rates: vec![16000, 32000, 44100, 48000],
                    supported_channels: vec![1, 2],
                    supported_block_lengths: vec![4, 8, 12, 16],
                    supported_subbands: vec![4, 8],
                    supported_allocation_methods: vec![0, 1], // Loudness, SNR
                    min_bitpool: 2,
                    max_bitpool: 53,
                },
                role: self.role,
            });

            // AAC if supported
            if self.device.uuids.iter().any(|u| u.contains("aac")) {
                endpoints.push(A2dpEndpoint {
                    path: format!("{}/endpoint/aac", self.device.path),
                    uuid: "0000110d-0000-1000-8000-00805f9b34fb".to_string(),
                    codec: A2dpCodecCapabilities {
                        codec_type: CodecType::Aac,
                        configuration: CodecConfiguration::Aac(AacCodec::default_config()),
                        supported_sampling_rates: vec![44100, 48000],
                        supported_channels: vec![1, 2],
                        supported_block_lengths: vec![],
                        supported_subbands: vec![],
                        supported_allocation_methods: vec![],
                        min_bitpool: 0,
                        max_bitpool: 255,
                    },
                    role: self.role,
                });
            }

            // LDAC if supported
            if self.device.uuids.iter().any(|u| u.contains("ldac")) {
                endpoints.push(A2dpEndpoint {
                    path: format!("{}/endpoint/ldac", self.device.path),
                    uuid: "0000110d-0000-1000-8000-00805f9b34fb".to_string(),
                    codec: A2dpCodecCapabilities {
                        codec_type: CodecType::Ldac,
                        configuration: CodecConfiguration::Ldac(LdacCodec::default_config()),
                        supported_sampling_rates: vec![44100, 48000, 88200, 96000],
                        supported_channels: vec![1, 2],
                        supported_block_lengths: vec![],
                        supported_subbands: vec![],
                        supported_allocation_methods: vec![],
                        min_bitpool: 0,
                        max_bitpool: 255,
                    },
                    role: self.role,
                });
            }
        }

        Ok(endpoints)
    }

    /// Select and configure codec
    pub async fn configure_codec(&mut self, endpoint: &A2dpEndpoint) -> Result<()> {
        // Select best codec configuration
        let config = self.select_best_config(&endpoint.codec)?;

        // Initialize codec
        self.codec = Some(self.create_codec(endpoint.codec.codec_type, &config)?);

        // Notify callback
        if let Some(cb) = &self.callbacks.lock().await.on_codec_configured {
            cb(&config);
        }

        self.endpoint = Some(endpoint.clone());
        Ok(())
    }

    /// Select best codec configuration
    fn select_best_config(&self, caps: &A2dpCodecCapabilities) -> Result<CodecConfiguration> {
        match caps.codec_type {
            CodecType::Sbc => {
                let mut config = SbcCodec::default_config();
                config.sampling_rate = *caps.supported_sampling_rates.iter().max().unwrap_or(&48000);
                config.channels = *caps.supported_channels.iter().max().unwrap_or(&2);
                config.block_length = *caps.supported_block_lengths.iter().max().unwrap_or(&16);
                config.subbands = *caps.supported_subbands.iter().max().unwrap_or(&8);
                config.allocation_method = *caps.supported_allocation_methods.iter().max().unwrap_or(&1);
                config.bitpool = caps.max_bitpool.min(53);
                Ok(CodecConfiguration::Sbc(config))
            }
            CodecType::Aac => {
                let mut config = AacCodec::default_config();
                config.sampling_rate = *caps.supported_sampling_rates.iter().max().unwrap_or(&48000);
                config.channels = *caps.supported_channels.iter().max().unwrap_or(&2);
                Ok(CodecConfiguration::Aac(config))
            }
            CodecType::Ldac => {
                let mut config = LdacCodec::default_config();
                config.sampling_rate = *caps.supported_sampling_rates.iter().max().unwrap_or(&96000);
                config.channels = *caps.supported_channels.iter().max().unwrap_or(&2);
                Ok(CodecConfiguration::Ldac(config))
            }
            _ => Err(Error::Codec("Unsupported codec type".to_string())),
        }
    }

    /// Create codec instance
    fn create_codec(&self, codec_type: CodecType, config: &CodecConfiguration) -> Result<Box<dyn Codec>> {
        match codec_type {
            CodecType::Sbc => {
                if let CodecConfiguration::Sbc(cfg) = config {
                    Ok(Box::new(SbcCodec::new(cfg.clone())?))
                } else {
                    Err(Error::Codec("Invalid SBC configuration".to_string()))
                }
            }
            CodecType::Aac => {
                if let CodecConfiguration::Aac(cfg) = config {
                    Ok(Box::new(AacCodec::new(cfg.clone())?))
                } else {
                    Err(Error::Codec("Invalid AAC configuration".to_string()))
                }
            }
            CodecType::Ldac => {
                if let CodecConfiguration::Ldac(cfg) = config {
                    Ok(Box::new(LdacCodec::new(cfg.clone())?))
                } else {
                    Err(Error::Codec("Invalid LDAC configuration".to_string()))
                }
            }
        }
    }

    /// Establish transport
    pub async fn establish_transport(&mut self, fd: i32, mtu: u16) -> Result<()> {
        let endpoint = self.endpoint.as_ref()
            .ok_or_else(|| Error::InvalidState("No endpoint configured".to_string()))?;

        self.transport = Some(A2dpTransport {
            fd,
            mtu,
            codec: endpoint.codec.codec_type,
            configuration: self.codec_config_bytes()?,
        });

        self.set_state(A2dpState::Connected).await;
        Ok(())
    }

    /// Get codec configuration as bytes
    fn codec_config_bytes(&self) -> Result<Vec<u8>> {
        if let Some(codec) = &self.codec {
            codec.config_bytes()
        } else {
            Err(Error::InvalidState("No codec initialized".to_string()))
        }
    }

    /// Start streaming
    pub async fn start_streaming(&mut self) -> Result<()> {
        self.set_state(A2dpState::Streaming).await;
        Ok(())
    }

    /// Stop streaming
    pub async fn stop_streaming(&mut self) -> Result<()> {
        self.set_state(A2dpState::Connected).await;
        Ok(())
    }

    /// Suspend streaming
    pub async fn suspend(&mut self) -> Result<()> {
        self.set_state(A2dpState::Suspended).await;
        Ok(())
    }

    /// Encode and send audio data
    pub async fn send_audio(&mut self, pcm_data: &[f32]) -> Result<Vec<u8>> {
        if let Some(codec) = &mut self.codec {
            let encoded = codec.encode(pcm_data)?;
            // In real implementation, send over transport
            Ok(encoded)
        } else {
            Err(Error::InvalidState("No codec initialized".to_string()))
        }
    }

    /// Receive and decode audio data
    pub async fn receive_audio(&mut self, encoded_data: &[u8]) -> Result<Vec<f32>> {
        if let Some(codec) = &mut self.codec {
            let decoded = codec.decode(encoded_data)?;
            // Notify callback
            if let Some(cb) = &self.callbacks.lock().await.on_data {
                cb(&decoded);
            }
            Ok(decoded)
        } else {
            Err(Error::InvalidState("No codec initialized".to_string()))
        }
    }

    /// Disconnect
    pub async fn disconnect(&mut self) -> Result<()> {
        self.set_state(A2dpState::Disconnecting).await;
        self.transport = None;
        self.codec = None;
        self.endpoint = None;
        self.set_state(A2dpState::Idle).await;
        Ok(())
    }

    async fn set_state(&self, state: A2dpState) {
        *self.state.lock().await = state;
        if let Some(cb) = &self.callbacks.lock().await.on_state_change {
            cb(state);
        }
    }
}

/// A2DP manager for handling multiple sessions
pub struct A2dpManager {
    sessions: HashMap<DeviceAddress, A2dpSession>,
}

impl A2dpManager {
    pub fn new() -> Self {
        Self {
            sessions: HashMap::new(),
        }
    }

    /// Create source session
    pub async fn create_source(&mut self, device: BluetoothDevice) -> Result<&mut A2dpSession> {
        let session = A2dpSession::new(device.clone(), A2dpRole::Source).await?;
        self.sessions.insert(device.address, session);
        Ok(self.sessions.get_mut(&device.address).unwrap())
    }

    /// Create sink session
    pub async fn create_sink(&mut self, device: BluetoothDevice) -> Result<&mut A2dpSession> {
        let session = A2dpSession::new(device.clone(), A2dpRole::Sink).await?;
        self.sessions.insert(device.address, session);
        Ok(self.sessions.get_mut(&device.address).unwrap())
    }

    /// Get session
    pub fn session(&self, address: &DeviceAddress) -> Option<&A2dpSession> {
        self.sessions.get(address)
    }

    /// Get mutable session
    pub fn session_mut(&mut self, address: &DeviceAddress) -> Option<&mut A2dpSession> {
        self.sessions.get_mut(address)
    }

    /// Remove session
    pub fn remove_session(&mut self, address: &DeviceAddress) {
        self.sessions.remove(address);
    }

    /// List all sessions
    pub fn sessions(&self) -> Vec<&A2dpSession> {
        self.sessions.values().collect()
    }
}

impl Default for A2dpManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_session_creation() {
        let device = BluetoothDevice {
            path: "/test".to_string(),
            address: DeviceAddress::new([0; 6]),
            name: "Test".to_string(),
            alias: "Test".to_string(),
            paired: true,
            trusted: true,
            connected: true,
            uuids: vec!["0000110d-0000-1000-8000-00805f9b34fb".to_string()],
            class: crate::device::DeviceClass::empty(),
            rssi: None,
            tx_power: None,
            services: std::collections::HashMap::new(),
        };

        let session = A2dpSession::new(device, A2dpRole::Sink).await;
        assert!(session.is_ok());
    }
}