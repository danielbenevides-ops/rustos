//! HFP (Hands-Free Profile) implementation

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;

use crate::bluez::BlueZDevice;
use crate::codec::{Codec, CodecType, CodecConfiguration, CvsdCodec, MsbcCodec};
use crate::device::{BluetoothDevice, DeviceAddress};
use crate::error::{Error, Result};

/// HFP role
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HfpRole {
    AudioGateway,  // Car kit, phone
    HandsFree,     // Headset
}

/// HFP service level connection state
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HfpSlcState {
    Disconnected,
    Connecting,
    Connected,
    Disconnecting,
}

/// HFP call state
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallState {
    Active,
    Held,
    Dialing,
    Alerting,
    Incoming,
    Waiting,
    None,
}

/// HFP call
#[derive(Debug, Clone)]
pub struct Call {
    pub index: u8,
    pub state: CallState,
    pub number: String,
    pub type_: CallType,
    pub multiparty: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallType {
    Voice,
    Data,
    Fax,
}

/// HFP audio connection state
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioState {
    Disconnected,
    Connecting,
    Connected,
}

/// HFP indicators
#[derive(Debug, Clone, Default)]
pub struct Indicators {
    pub service: u8,          // 0-1
    pub call: u8,             // 0-1
    pub call_setup: u8,       // 0-3
    pub call_held: u8,        // 0-2
    pub signal: u8,           // 0-5
    pub roam: u8,             // 0-1
    pub battery: u8,          // 0-5
    pub operator: String,
    pub call_waiting: bool,
    pub caller_id: bool,
    pub extended_audio_gateway: bool,
}

/// HFP features (AG)
#[derive(Debug, Clone, Copy, Default)]
pub struct AgFeatures {
    pub three_way_calling: bool,
    pub ec_nr: bool,
    pub voice_recognition: bool,
    pub in_band_ring: bool,
    pub voice_tag: bool,
    pub reject_call: bool,
    pub enhanced_safety: bool,
    pub extended_errors: bool,
    pub codec_negotiation: bool,
    pub hf_indicators: bool,
    pub esco_s4: bool,
}

/// HFP features (HF)
#[derive(Debug, Clone, Copy, Default)]
pub struct HfFeatures {
    pub ec_nr: bool,
    pub three_way_calling: bool,
    pub cli: bool,
    pub voice_recognition: bool,
    pub remote_volume: bool,
    pub wide_band_speech: bool,
    pub enhanced_safety: bool,
    pub extended_errors: bool,
    pub hf_indicators: bool,
}

/// HFP session
pub struct HfpSession {
    device: BluetoothDevice,
    role: HfpRole,
    slc_state: Arc<Mutex<HfpSlcState>>,
    audio_state: Arc<Mutex<AudioState>>,
    calls: Arc<Mutex<HashMap<u8, Call>>>,
    indicators: Arc<Mutex<Indicators>>,
    ag_features: AgFeatures,
    hf_features: HfFeatures,
    codec: Option<Box<dyn Codec>>,
    negotiated_codec: CodecType,
    sco_fd: Option<i32>,
    callbacks: Arc<Mutex<HfpCallbacks>>,
}

#[derive(Default)]
struct HfpCallbacks {
    on_slc_state_change: Option<Box<dyn Fn(HfpSlcState) + Send + Sync>>,
    on_audio_state_change: Option<Box<dyn Fn(AudioState) + Send + Sync>>,
    on_call_state_change: Option<Box<dyn Fn(&Call) + Send + Sync>>,
    on_indicator_change: Option<Box<dyn Fn(&Indicators) + Send + Sync>>,
    on_ring: Option<Box<dyn Fn(&str) + Send + Sync>>, // number
    on_audio_data: Option<Box<dyn Fn(&[u8]) + Send + Sync>>,
}

impl HfpSession {
    /// Create new HFP session
    pub async fn new(device: BluetoothDevice, role: HfpRole) -> Result<Self> {
        let ag_features = AgFeatures {
            three_way_calling: true,
            ec_nr: true,
            voice_recognition: true,
            in_band_ring: true,
            voice_tag: false,
            reject_call: true,
            enhanced_safety: false,
            extended_errors: true,
            codec_negotiation: true,
            hf_indicators: true,
            esco_s4: false,
        };

        let hf_features = HfFeatures {
            ec_nr: true,
            three_way_calling: true,
            cli: true,
            voice_recognition: true,
            remote_volume: true,
            wide_band_speech: true,
            enhanced_safety: false,
            extended_errors: true,
            hf_indicators: true,
        };

        Ok(Self {
            device,
            role,
            slc_state: Arc::new(Mutex::new(HfpSlcState::Disconnected)),
            audio_state: Arc::new(Mutex::new(AudioState::Disconnected)),
            calls: Arc::new(Mutex::new(HashMap::new())),
            indicators: Arc::new(Mutex::new(Indicators::default())),
            ag_features,
            hf_features,
            codec: None,
            negotiated_codec: CodecType::Cvsd,
            sco_fd: None,
            callbacks: Arc::new(Mutex::new(HfpCallbacks::default())),
        })
    }

    /// Get device
    pub fn device(&self) -> &BluetoothDevice {
        &self.device
    }

    /// Get role
    pub fn role(&self) -> HfpRole {
        self.role
    }

    /// Get SLC state
    pub async fn slc_state(&self) -> HfpSlcState {
        *self.slc_state.lock().await
    }

    /// Get audio state
    pub async fn audio_state(&self) -> AudioState {
        *self.audio_state.lock().await
    }

    /// Get negotiated codec
    pub fn negotiated_codec(&self) -> CodecType {
        self.negotiated_codec
    }

    /// Set SLC state callback
    pub async fn set_slc_callback<F>(&self, callback: F)
    where
        F: Fn(HfpSlcState) + Send + Sync + 'static,
    {
        self.callbacks.lock().await.on_slc_state_change = Some(Box::new(callback));
    }

    /// Set audio state callback
    pub async fn set_audio_callback<F>(&self, callback: F)
    where
        F: Fn(AudioState) + Send + Sync + 'static,
    {
        self.callbacks.lock().await.on_audio_state_change = Some(Box::new(callback));
    }

    /// Set call callback
    pub async fn set_call_callback<F>(&self, callback: F)
    where
        F: Fn(&Call) + Send + Sync + 'static,
    {
        self.callbacks.lock().await.on_call_state_change = Some(Box::new(callback));
    }

    /// Set indicator callback
    pub async fn set_indicator_callback<F>(&self, callback: F)
    where
        F: Fn(&Indicators) + Send + Sync + 'static,
    {
        self.callbacks.lock().await.on_indicator_change = Some(Box::new(callback));
    }

    /// Set ring callback
    pub async fn set_ring_callback<F>(&self, callback: F)
    where
        F: Fn(&str) + Send + Sync + 'static,
    {
        self.callbacks.lock().await.on_ring = Some(Box::new(callback));
    }

    /// Set audio data callback
    pub async fn set_audio_callback_data<F>(&self, callback: F)
    where
        F: Fn(&[u8]) + Send + Sync + 'static,
    {
        self.callbacks.lock().await.on_audio_data = Some(Box::new(callback));
    }

    /// Connect SLC
    pub async fn connect_slc(&mut self, bluez_device: &BlueZDevice) -> Result<()> {
        self.set_slc_state(HfpSlcState::Connecting).await;

        // Perform SDP to get HF profile info
        // Negotiate features
        // Establish RFCOMM connection

        // For AG role, we listen; for HF role, we connect
        match self.role {
            HfpRole::AudioGateway => {
                // Listen for incoming connection
            }
            HfpRole::HandsFree => {
                // Connect to AG
            }
        }

        // Feature negotiation
        self.negotiate_features().await?;

        self.set_slc_state(HfpSlcState::Connected).await;
        Ok(())
    }

    /// Disconnect SLC
    pub async fn disconnect_slc(&mut self) -> Result<()> {
        self.set_slc_state(HfpSlcState::Disconnecting).await;

        // Close RFCOMM
        // Close SCO if open
        if self.sco_fd.is_some() {
            self.close_audio().await?;
        }

        self.set_slc_state(HfpSlcState::Disconnected).await;
        Ok(())
    }

    /// Negotiate features
    async fn negotiate_features(&mut self) -> Result<()> {
        // Exchange BRSF (Supported Features)
        // Negotiate codec
        // For now, default to CVSD
        self.negotiated_codec = CodecType::Cvsd;

        // If both support wideband, negotiate mSBC
        if self.ag_features.codec_negotiation && self.hf_features.wide_band_speech {
            self.negotiated_codec = CodecType::Msbc;
        }

        // Initialize codec
        self.codec = Some(match self.negotiated_codec {
            CodecType::Cvsd => Box::new(CvsdCodec::new()?),
            CodecType::Msbc => Box::new(MsbcCodec::new()?),
            _ => return Err(Error::Codec("Unsupported HFP codec".to_string())),
        });

        Ok(())
    }

    /// Open audio connection (SCO)
    pub async fn open_audio(&mut self) -> Result<()> {
        if *self.slc_state.lock().await != HfpSlcState::Connected {
            return Err(Error::InvalidState("SLC not connected".to_string()));
        }

        self.set_audio_state(AudioState::Connecting).await;

        // Establish SCO connection
        // Get file descriptor from BlueZ
        // self.sco_fd = Some(fd);

        // Configure codec
        if let Some(codec) = &mut self.codec {
            // Codec is already initialized
        }

        self.set_audio_state(AudioState::Connected).await;
        Ok(())
    }

    /// Close audio connection
    pub async fn close_audio(&mut self) -> Result<()> {
        self.set_audio_state(AudioState::Disconnected).await;
        self.sco_fd = None;
        Ok(())
    }

    /// Send AT command (HF -> AG)
    pub async fn send_at_command(&self, command: &str) -> Result<()> {
        // Send over RFCOMM
        Ok(())
    }

    /// Send AT response (AG -> HF)
    pub async fn send_at_response(&self, response: &str) -> Result<()> {
        // Send over RFCOMM
        Ok(())
    }

    /// Handle incoming AT command (AG side)
    pub async fn handle_at_command(&mut self, command: &str) -> Result<()> {
        let parts: Vec<&str> = command.split_whitespace().collect();
        if parts.is_empty() {
            return Ok(());
        }

        match parts[0] {
            "AT+BRSF" => {
                // Report supported features
                let features = self.hf_feature_bits();
                self.send_at_response(&format!("+BRSF: {}", features)).await?;
                self.send_at_response("OK").await?;
            }
            "AT+CIND=?" => {
                // Report indicator ranges
                self.send_at_response("+CIND: (\"service\",(0,1)),(\"call\",(0,1)),(\"callsetup\",(0,3)),(\"callheld\",(0,2)),(\"signal\",(0,5)),(\"roam\",(0,1)),(\"battchg\",(0,5))").await?;
                self.send_at_response("OK").await?;
            }
            "AT+CIND?" => {
                // Report current indicator values
                let ind = self.indicators.lock().await;
                self.send_at_response(&format!(
                    "+CIND: {},{},{},{},{},{},{}",
                    ind.service, ind.call, ind.call_setup, ind.call_held,
                    ind.signal, ind.roam, ind.battery
                )).await?;
                self.send_at_response("OK").await?;
            }
            "AT+CMER" => {
                // Enable indicator reporting
                self.send_at_response("OK").await?;
            }
            "AT+CHLD" => {
                // Call hold/multiparty
                self.send_at_response("OK").await?;
            }
            "AT+CHUP" => {
                // Hang up call
                self.hangup_all().await?;
                self.send_at_response("OK").await?;
            }
            "AT+CLCC" => {
                // List current calls
                self.send_call_list().await?;
            }
            "AT+VGS" => {
                // Speaker gain
                if parts.len() > 1 {
                    let gain = parts[1].parse::<u8>().unwrap_or(0);
                    self.set_speaker_gain(gain).await?;
                }
                self.send_at_response("OK").await?;
            }
            "AT+VGM" => {
                // Microphone gain
                if parts.len() > 1 {
                    let gain = parts[1].parse::<u8>().unwrap_or(0);
                    self.set_microphone_gain(gain).await?;
                }
                self.send_at_response("OK").await?;
            }
            "AT+BINP" => {
                // Phone number for voice tag
                self.send_at_response("OK").await?;
            }
            "AT+BLDN" => {
                // Last dialed number
                self.send_at_response("OK").await?;
            }
            "AT+BVRA" => {
                // Voice recognition activation
                if parts.len() > 1 {
                    let enable = parts[1] == "1";
                    self.set_voice_recognition(enable).await?;
                }
                self.send_at_response("OK").await?;
            }
            "AT+BCS" => {
                // Codec selection
                if parts.len() > 1 {
                    let codec = parts[1].parse::<u8>().unwrap_or(0);
                    self.select_codec(codec).await?;
                }
                self.send_at_response("OK").await?;
            }
            "AT+BAC" => {
                // Available codecs
                self.send_at_response("+BAC: 1,2").await?; // CVSD, mSBC
                self.send_at_response("OK").await?;
            }
            "AT+BCC" => {
                // Codec connection
                self.open_audio().await?;
                self.send_at_response("OK").await?;
            }
            _ => {
                self.send_at_response("ERROR").await?;
            }
        }

        Ok(())
    }

    /// Send call list
    async fn send_call_list(&self) -> Result<()> {
        let calls = self.calls.lock().await;
        for call in calls.values() {
            let type_str = match call.type_ {
                CallType::Voice => 0,
                CallType::Data => 1,
                CallType::Fax => 2,
            };
            let state_str = match call.state {
                CallState::Active => 0,
                CallState::Held => 1,
                CallState::Dialing => 2,
                CallState::Alerting => 3,
                CallState::Incoming => 4,
                CallState::Waiting => 5,
                CallState::None => 6,
            };
            let multiparty = if call.multiparty { 1 } else { 0 };
            self.send_at_response(&format!(
                "+CLCC: {},{},{},{},\"{}\",{}",
                call.index, state_str, type_str, multiparty, call.number, 129
            )).await?;
        }
        self.send_at_response("OK").await?;
        Ok(())
    }

    /// Handle incoming call
    pub async fn incoming_call(&mut self, number: &str) -> Result<()> {
        let mut calls = self.calls.lock().await;
        let index = (calls.len() + 1) as u8;

        let call = Call {
            index,
            state: CallState::Incoming,
            number: number.to_string(),
            type_: CallType::Voice,
            multiparty: false,
        };

        calls.insert(index, call.clone());

        // Update indicators
        let mut ind = self.indicators.lock().await;
        ind.call = 1;
        ind.call_setup = 3; // Incoming
        drop(ind);
        self.notify_indicators().await;

        // Ring indication
        if let Some(cb) = &self.callbacks.lock().await.on_ring {
            cb(number);
        }

        // Send RING to HF
        self.send_at_response("RING").await?;

        Ok(())
    }

    /// Answer call
    pub async fn answer_call(&mut self, index: u8) -> Result<()> {
        let mut calls = self.calls.lock().await;
        if let Some(call) = calls.get_mut(&index) {
            call.state = CallState::Active;
        }

        let mut ind = self.indicators.lock().await;
        ind.call = 1;
        ind.call_setup = 0;
        drop(ind);
        self.notify_indicators().await;

        Ok(())
    }

    /// Hang up call
    pub async fn hangup_call(&mut self, index: u8) -> Result<()> {
        let mut calls = self.calls.lock().await;
        calls.remove(&index);

        let mut ind = self.indicators.lock().await;
        if calls.is_empty() {
            ind.call = 0;
            ind.call_setup = 0;
        }
        drop(ind);
        self.notify_indicators().await;

        Ok(())
    }

    /// Hang up all calls
    pub async fn hangup_all(&mut self) -> Result<()> {
        self.calls.lock().await.clear();

        let mut ind = self.indicators.lock().await;
        ind.call = 0;
        ind.call_setup = 0;
        ind.call_held = 0;
        drop(ind);
        self.notify_indicators().await;

        Ok(())
    }

    /// Set speaker gain (0-15)
    pub async fn set_speaker_gain(&mut self, gain: u8) -> Result<()> {
        // Apply to codec/output
        Ok(())
    }

    /// Set microphone gain (0-15)
    pub async fn set_microphone_gain(&mut self, gain: u8) -> Result<()> {
        // Apply to codec/input
        Ok(())
    }

    /// Set voice recognition
    pub async fn set_voice_recognition(&mut self, enable: bool) -> Result<()> {
        // Handle voice recognition
        Ok(())
    }

    /// Select codec
    async fn select_codec(&mut self, codec_id: u8) -> Result<()> {
        self.negotiated_codec = match codec_id {
            1 => CodecType::Cvsd,
            2 => CodecType::Msbc,
            _ => CodecType::Cvsd,
        };

        self.codec = Some(match self.negotiated_codec {
            CodecType::Cvsd => Box::new(CvsdCodec::new()?),
            CodecType::Msbc => Box::new(MsbcCodec::new()?),
            _ => return Err(Error::Codec("Unsupported codec".to_string())),
        });

        Ok(())
    }

    /// Encode audio
    pub async fn encode_audio(&mut self, pcm: &[i16]) -> Result<Vec<u8>> {
        if let Some(codec) = &mut self.codec {
            // Convert i16 to f32 for codec
            let f32: Vec<f32> = pcm.iter().map(|&s| s as f32 / 32768.0).collect();
            codec.encode(&f32)
        } else {
            Err(Error::InvalidState("No codec".to_string()))
        }
    }

    /// Decode audio
    pub async fn decode_audio(&mut self, data: &[u8]) -> Result<Vec<i16>> {
        if let Some(codec) = &mut self.codec {
            let f32 = codec.decode(data)?;
            Ok(f32.iter().map(|&s| (s * 32767.0) as i16).collect())
        } else {
            Err(Error::InvalidState("No codec".to_string()))
        }
    }

    /// Get HF feature bits
    fn hf_feature_bits(&self) -> u32 {
        let mut bits = 0u32;
        if self.hf_features.ec_nr { bits |= 1 << 0; }
        if self.hf_features.three_way_calling { bits |= 1 << 1; }
        if self.hf_features.cli { bits |= 1 << 2; }
        if self.hf_features.voice_recognition { bits |= 1 << 3; }
        if self.hf_features.remote_volume { bits |= 1 << 4; }
        if self.hf_features.wide_band_speech { bits |= 1 << 5; }
        if self.hf_features.enhanced_safety { bits |= 1 << 6; }
        if self.hf_features.extended_errors { bits |= 1 << 7; }
        if self.hf_features.hf_indicators { bits |= 1 << 8; }
        bits
    }

    /// Get AG feature bits
    fn ag_feature_bits(&self) -> u32 {
        let mut bits = 0u32;
        if self.ag_features.three_way_calling { bits |= 1 << 0; }
        if self.ag_features.ec_nr { bits |= 1 << 1; }
        if self.ag_features.voice_recognition { bits |= 1 << 2; }
        if self.ag_features.in_band_ring { bits |= 1 << 3; }
        if self.ag_features.voice_tag { bits |= 1 << 4; }
        if self.ag_features.reject_call { bits |= 1 << 5; }
        if self.ag_features.enhanced_safety { bits |= 1 << 6; }
        if self.ag_features.extended_errors { bits |= 1 << 7; }
        if self.ag_features.codec_negotiation { bits |= 1 << 8; }
        if self.ag_features.hf_indicators { bits |= 1 << 9; }
        if self.ag_features.esco_s4 { bits |= 1 << 10; }
        bits
    }

    async fn set_slc_state(&self, state: HfpSlcState) {
        *self.slc_state.lock().await = state;
        if let Some(cb) = &self.callbacks.lock().await.on_slc_state_change {
            cb(state);
        }
    }

    async fn set_audio_state(&self, state: AudioState) {
        *self.audio_state.lock().await = state;
        if let Some(cb) = &self.callbacks.lock().await.on_audio_state_change {
            cb(state);
        }
    }

    async fn notify_indicators(&self) {
        let ind = self.indicators.lock().await.clone();
        if let Some(cb) = &self.callbacks.lock().await.on_indicator_change {
            cb(&ind);
        }
        // Send +CIEV to HF
    }

    /// Send audio data to SCO
    pub async fn send_sco_data(&self, data: &[u8]) -> Result<()> {
        if let Some(fd) = self.sco_fd {
            // Write to SCO socket
            // nix::unistd::write(fd, data)?;
        }
        Ok(())
    }

    /// Receive audio data from SCO
    pub async fn receive_sco_data(&self, buf: &mut [u8]) -> Result<usize> {
        if let Some(fd) = self.sco_fd {
            // Read from SCO socket
            // let n = nix::unistd::read(fd, buf)?;
            // return Ok(n);
        }
        Ok(0)
    }
}

/// HFP manager
pub struct HfpManager {
    sessions: HashMap<DeviceAddress, HfpSession>,
}

impl HfpManager {
    pub fn new() -> Self {
        Self {
            sessions: HashMap::new(),
        }
    }

    pub async fn create_session(&mut self, device: BluetoothDevice, role: HfpRole) -> Result<&mut HfpSession> {
        let session = HfpSession::new(device.clone(), role).await?;
        self.sessions.insert(device.address, session);
        Ok(self.sessions.get_mut(&device.address).unwrap())
    }

    pub fn session(&self, address: &DeviceAddress) -> Option<&HfpSession> {
        self.sessions.get(address)
    }

    pub fn session_mut(&mut self, address: &DeviceAddress) -> Option<&mut HfpSession> {
        self.sessions.get_mut(address)
    }

    pub fn remove_session(&mut self, address: &DeviceAddress) {
        self.sessions.remove(address);
    }
}

impl Default for HfpManager {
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
            uuids: vec!["0000111e-0000-1000-8000-00805f9b34fb".to_string()],
            class: crate::device::DeviceClass::empty(),
            rssi: None,
            tx_power: None,
            services: std::collections::HashMap::new(),
        };

        let session = HfpSession::new(device, HfpRole::HandsFree).await;
        assert!(session.is_ok());
    }
}