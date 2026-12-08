//! HSP (Headset Profile) implementation

use std::sync::Arc;
use tokio::sync::Mutex;

use crate::bluez::BlueZDevice;
use crate::codec::{Codec, CodecType, CvsdCodec};
use crate::device::{BluetoothDevice, DeviceAddress};
use crate::error::{Error, Result};

/// HSP role
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HspRole {
    AudioGateway,  // Phone, PC
    Headset,       // Headset
}

/// HSP connection state
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HspState {
    Disconnected,
    Connecting,
    Connected,
    AudioConnected,
    Disconnecting,
}

/// HSP session
pub struct HspSession {
    device: BluetoothDevice,
    role: HspRole,
    state: Arc<Mutex<HspState>>,
    codec: Option<Box<dyn Codec>>,
    rfcomm_fd: Option<i32>,
    sco_fd: Option<i32>,
    callbacks: Arc<Mutex<HspCallbacks>>,
}

#[derive(Default)]
struct HspCallbacks {
    on_state_change: Option<Box<dyn Fn(HspState) + Send + Sync>>,
    on_ring: Option<Box<dyn Fn() + Send + Sync>>,
    on_audio_data: Option<Box<dyn Fn(&[u8]) + Send + Sync>>,
    on_button_press: Option<Box<dyn Fn() + Send + Sync>>,
    on_mic_gain: Option<Box<dyn Fn(u8) + Send + Sync>>,
    on_spk_gain: Option<Box<dyn Fn(u8) + Send + Sync>>,
}

impl HspSession {
    /// Create new HSP session
    pub async fn new(device: BluetoothDevice, role: HspRole) -> Result<Self> {
        Ok(Self {
            device,
            role,
            state: Arc::new(Mutex::new(HspState::Disconnected)),
            codec: Some(Box::new(CvsdCodec::new()?)), // HSP only supports CVSD
            rfcomm_fd: None,
            sco_fd: None,
            callbacks: Arc::new(Mutex::new(HspCallbacks::default())),
        })
    }

    /// Get device
    pub fn device(&self) -> &BluetoothDevice {
        &self.device
    }

    /// Get role
    pub fn role(&self) -> HspRole {
        self.role
    }

    /// Get current state
    pub async fn state(&self) -> HspState {
        *self.state.lock().await
    }

    /// Set state callback
    pub async fn set_state_callback<F>(&self, callback: F)
    where
        F: Fn(HspState) + Send + Sync + 'static,
    {
        self.callbacks.lock().await.on_state_change = Some(Box::new(callback));
    }

    /// Set ring callback
    pub async fn set_ring_callback<F>(&self, callback: F)
    where
        F: Fn() + Send + Sync + 'static,
    {
        self.callbacks.lock().await.on_ring = Some(Box::new(callback));
    }

    /// Set audio data callback
    pub async fn set_audio_callback<F>(&self, callback: F)
    where
        F: Fn(&[u8]) + Send + Sync + 'static,
    {
        self.callbacks.lock().await.on_audio_data = Some(Box::new(callback));
    }

    /// Set button press callback (headset button)
    pub async fn set_button_callback<F>(&self, callback: F)
    where
        F: Fn() + Send + Sync + 'static,
    {
        self.callbacks.lock().await.on_button_press = Some(Box::new(callback));
    }

    /// Set microphone gain callback
    pub async fn set_mic_gain_callback<F>(&self, callback: F)
    where
        F: Fn(u8) + Send + Sync + 'static,
    {
        self.callbacks.lock().await.on_mic_gain = Some(Box::new(callback));
    }

    /// Set speaker gain callback
    pub async fn set_spk_gain_callback<F>(&self, callback: F)
    where
        F: Fn(u8) + Send + Sync + 'static,
    {
        self.callbacks.lock().await.on_spk_gain = Some(Box::new(callback));
    }

    /// Connect to device
    pub async fn connect(&mut self, bluez_device: &BlueZDevice) -> Result<()> {
        self.set_state(HspState::Connecting).await;

        // Establish RFCOMM connection for HSP
        // self.rfcomm_fd = Some(fd);

        // Perform HSP service level connection
        match self.role {
            HspRole::AudioGateway => {
                // Listen for incoming HSP connection
            }
            HspRole::Headset => {
                // Connect to AG
            }
        }

        self.set_state(HspState::Connected).await;
        Ok(())
    }

    /// Disconnect
    pub async fn disconnect(&mut self) -> Result<()> {
        self.set_state(HspState::Disconnecting).await;

        if self.sco_fd.is_some() {
            self.close_audio().await?;
        }

        // Close RFCOMM
        self.rfcomm_fd = None;

        self.set_state(HspState::Disconnected).await;
        Ok(())
    }

    /// Open audio connection (SCO)
    pub async fn open_audio(&mut self) -> Result<()> {
        if *self.state.lock().await != HspState::Connected {
            return Err(Error::InvalidState("Not connected".to_string()));
        }

        // Establish SCO connection
        // self.sco_fd = Some(fd);

        self.set_state(HspState::AudioConnected).await;
        Ok(())
    }

    /// Close audio connection
    pub async fn close_audio(&mut self) -> Result<()> {
        self.set_state(HspState::Connected).await;
        self.sco_fd = None;
        Ok(())
    }

    /// Handle AT command (AG side)
    pub async fn handle_at_command(&mut self, command: &str) -> Result<()> {
        match command.trim() {
            "AT+CKPD=200" => {
                // Button press from headset
                if let Some(cb) = &self.callbacks.lock().await.on_button_press {
                    cb();
                }
                // AG should answer/hangup call
                self.send_result("OK").await?;
            }
            "AT+VGS=" => {
                // Speaker gain from headset (0-15)
                if let Some(gain_str) = command.strip_prefix("AT+VGS=") {
                    if let Ok(gain) = gain_str.parse::<u8>() {
                        if let Some(cb) = &self.callbacks.lock().await.on_spk_gain {
                            cb(gain);
                        }
                    }
                }
                self.send_result("OK").await?;
            }
            "AT+VGM=" => {
                // Microphone gain from headset (0-15)
                if let Some(gain_str) = command.strip_prefix("AT+VGM=") {
                    if let Ok(gain) = gain_str.parse::<u8>() {
                        if let Some(cb) = &self.callbacks.lock().await.on_mic_gain {
                            cb(gain);
                        }
                    }
                }
                self.send_result("OK").await?;
            }
            "AT+CHUP" => {
                // Hang up call
                self.send_result("OK").await?;
            }
            "AT+CCWA" => {
                // Call waiting
                self.send_result("OK").await?;
            }
            "AT+CLIP" => {
                // Calling line identification
                self.send_result("OK").await?;
            }
            _ => {
                self.send_result("ERROR").await?;
            }
        }
        Ok(())
    }

    /// Send AT command (Headset side)
    pub async fn send_at_command(&self, command: &str) -> Result<()> {
        // Send over RFCOMM
        Ok(())
    }

    /// Send result code
    async fn send_result(&self, result: &str) -> Result<()> {
        // Send over RFCOMM
        Ok(())
    }

    /// Ring indication (AG -> HS)
    pub async fn ring(&self) -> Result<()> {
        self.send_at_command("RING").await?;

        if let Some(cb) = &self.callbacks.lock().await.on_ring {
            cb();
        }
        Ok(())
    }

    /// Call established (AG -> HS)
    pub async fn call_established(&self) -> Result<()> {
        // Send appropriate indication
        Ok(())
    }

    /// Call released (AG -> HS)
    pub async fn call_released(&self) -> Result<()> {
        Ok(())
    }

    /// Send speaker gain (HS -> AG)
    pub async fn send_speaker_gain(&self, gain: u8) -> Result<()> {
        self.send_at_command(&format!("AT+VGS={}", gain)).await
    }

    /// Send microphone gain (HS -> AG)
    pub async fn send_microphone_gain(&self, gain: u8) -> Result<()> {
        self.send_at_command(&format!("AT+VGM={}", gain)).await
    }

    /// Send button press (HS -> AG)
    pub async fn send_button_press(&self) -> Result<()> {
        self.send_at_command("AT+CKPD=200").await
    }

    /// Encode audio for SCO
    pub async fn encode_audio(&mut self, pcm: &[i16]) -> Result<Vec<u8>> {
        if let Some(codec) = &mut self.codec {
            let f32: Vec<f32> = pcm.iter().map(|&s| s as f32 / 32768.0).collect();
            codec.encode(&f32)
        } else {
            Err(Error::InvalidState("No codec".to_string()))
        }
    }

    /// Decode audio from SCO
    pub async fn decode_audio(&mut self, data: &[u8]) -> Result<Vec<i16>> {
        if let Some(codec) = &mut self.codec {
            let f32 = codec.decode(data)?;
            Ok(f32.iter().map(|&s| (s * 32767.0) as i16).collect())
        } else {
            Err(Error::InvalidState("No codec".to_string()))
        }
    }

    /// Send SCO data
    pub async fn send_sco_data(&self, data: &[u8]) -> Result<()> {
        if let Some(fd) = self.sco_fd {
            // Write to SCO socket
        }
        Ok(())
    }

    /// Receive SCO data
    pub async fn receive_sco_data(&self, buf: &mut [u8]) -> Result<usize> {
        if let Some(fd) = self.sco_fd {
            // Read from SCO socket
        }
        Ok(0)
    }

    async fn set_state(&self, state: HspState) {
        *self.state.lock().await = state;
        if let Some(cb) = &self.callbacks.lock().await.on_state_change {
            cb(state);
        }
    }
}

/// HSP manager
pub struct HspManager {
    sessions: std::collections::HashMap<DeviceAddress, HspSession>,
}

impl HspManager {
    pub fn new() -> Self {
        Self {
            sessions: std::collections::HashMap::new(),
        }
    }

    pub async fn create_session(&mut self, device: BluetoothDevice, role: HspRole) -> Result<&mut HspSession> {
        let session = HspSession::new(device.clone(), role).await?;
        self.sessions.insert(device.address, session);
        Ok(self.sessions.get_mut(&device.address).unwrap())
    }

    pub fn session(&self, address: &DeviceAddress) -> Option<&HspSession> {
        self.sessions.get(address)
    }

    pub fn session_mut(&mut self, address: &DeviceAddress) -> Option<&mut HspSession> {
        self.sessions.get_mut(address)
    }

    pub fn remove_session(&mut self, address: &DeviceAddress) {
        self.sessions.remove(address);
    }
}

impl Default for HspManager {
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
            uuids: vec!["00001108-0000-1000-8000-00805f9b34fb".to_string()],
            class: crate::device::DeviceClass::empty(),
            rssi: None,
            tx_power: None,
            services: std::collections::HashMap::new(),
        };

        let session = HspSession::new(device, HspRole::Headset).await;
        assert!(session.is_ok());
    }
}