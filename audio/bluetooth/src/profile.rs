//! Bluetooth audio profile management

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;

use crate::a2dp::{A2dpManager, A2dpRole, A2dpSession};
use crate::bluez::BlueZManager;
use crate::device::{BluetoothDevice, DeviceAddress};
use crate::hfp::{HfpManager, HfpRole, HfpSession};
use crate::hsp::{HspManager, HspRole, HspSession};
use crate::error::{Error, Result};

/// Audio profile type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioProfile {
    A2dpSource,
    A2dpSink,
    HfpAudioGateway,
    HfpHandsFree,
    HspAudioGateway,
    HspHeadset,
}

impl AudioProfile {
    pub fn uuid(&self) -> &'static str {
        match self {
            AudioProfile::A2dpSource => "0000110d-0000-1000-8000-00805f9b34fb",
            AudioProfile::A2dpSink => "0000110e-0000-1000-8000-00805f9b34fb",
            AudioProfile::HfpAudioGateway => "0000111f-0000-1000-8000-00805f9b34fb",
            AudioProfile::HfpHandsFree => "0000111e-0000-1000-8000-00805f9b34fb",
            AudioProfile::HspAudioGateway => "00001109-0000-1000-8000-00805f9b34fb",
            AudioProfile::HspHeadset => "00001108-0000-1000-8000-00805f9b34fb",
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            AudioProfile::A2dpSource => "A2DP Source",
            AudioProfile::A2dpSink => "A2DP Sink",
            AudioProfile::HfpAudioGateway => "HFP Audio Gateway",
            AudioProfile::HfpHandsFree => "HFP Hands-Free",
            AudioProfile::HspAudioGateway => "HSP Audio Gateway",
            AudioProfile::HspHeadset => "HSP Headset",
        }
    }
}

/// Profile session state
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileState {
    Disconnected,
    Connecting,
    Connected,
    Streaming,
    Disconnecting,
}

/// Active profile session
pub enum ActiveSession {
    A2dp(A2dpSession),
    Hfp(HfpSession),
    Hsp(HspSession),
}

/// Profile manager for handling all audio profiles
pub struct ProfileManager {
    bluez: Arc<BlueZManager>,
    a2dp_manager: A2dpManager,
    hfp_manager: HfpManager,
    hsp_manager: HspManager,
    active_sessions: Arc<Mutex<HashMap<DeviceAddress, Vec<AudioProfile>>>>,
}

impl ProfileManager {
    /// Create new profile manager
    pub async fn new(bluez: Arc<BlueZManager>) -> Result<Self> {
        Ok(Self {
            bluez,
            a2dp_manager: A2dpManager::new(),
            hfp_manager: HfpManager::new(),
            hsp_manager: HspManager::new(),
            active_sessions: Arc::new(Mutex::new(HashMap::new())),
        })
    }

    /// Get BlueZ manager
    pub fn bluez(&self) -> &BlueZManager {
        &self.bluez
    }

    /// Get A2DP manager
    pub fn a2dp(&self) -> &A2dpManager {
        &self.a2dp_manager
    }

    /// Get mutable A2DP manager
    pub fn a2dp_mut(&mut self) -> &mut A2dpManager {
        &mut self.a2dp_manager
    }

    /// Get HFP manager
    pub fn hfp(&self) -> &HfpManager {
        &self.hfp_manager
    }

    /// Get mutable HFP manager
    pub fn hfp_mut(&mut self) -> &mut HfpManager {
        &mut self.hfp_manager
    }

    /// Get HSP manager
    pub fn hsp(&self) -> &HspManager {
        &self.hsp_manager
    }

    /// Get mutable HSP manager
    pub fn hsp_mut(&mut self) -> &mut HspManager {
        &mut self.hsp_manager
    }

    /// Connect all supported profiles for a device
    pub async fn connect_profiles(&mut self, device: &BluetoothDevice) -> Result<Vec<AudioProfile>> {
        let mut connected = Vec::new();

        // Get BlueZ device proxy
        let bluez_device = if let Some(adapter) = self.bluez.default_adapter().await? {
            adapter.connection().new_device_proxy(&device.path).await?
        } else {
            return Err(Error::InvalidState("No adapter available".to_string()));
        };

        // Connect A2DP if supported
        if device.supports_a2dp() {
            // Determine role based on device class
            let role = if device.class.is_headphones() || device.class.is_speaker() {
                A2dpRole::Source  // We are source, device is sink
            } else {
                A2dpRole::Sink   // We are sink, device is source
            };

            match self.a2dp_manager.create_session(device.clone(), role).await {
                Ok(session) => {
                    if let Err(e) = session.discover_endpoints(&bluez_device).await {
                        tracing::warn!("A2DP endpoint discovery failed: {}", e);
                    } else {
                        connected.push(if role == A2dpRole::Source {
                            AudioProfile::A2dpSource
                        } else {
                            AudioProfile::A2dpSink
                        });
                    }
                }
                Err(e) => tracing::warn!("A2DP session creation failed: {}", e),
            }
        }

        // Connect HFP if supported
        if device.supports_hfp() {
            let role = if device.class.is_phone() {
                HfpRole::AudioGateway
            } else {
                HfpRole::HandsFree
            };

            match self.hfp_manager.create_session(device.clone(), role).await {
                Ok(session) => {
                    if let Err(e) = session.connect_slc(&bluez_device).await {
                        tracing::warn!("HFP SLC connection failed: {}", e);
                    } else {
                        connected.push(if role == HfpRole::AudioGateway {
                            AudioProfile::HfpAudioGateway
                        } else {
                            AudioProfile::HfpHandsFree
                        });
                    }
                }
                Err(e) => tracing::warn!("HFP session creation failed: {}", e),
            }
        }

        // Connect HSP if supported (fallback for older devices)
        if device.supports_hsp() && !device.supports_hfp() {
            let role = if device.class.is_phone() {
                HspRole::AudioGateway
            } else {
                HspRole::Headset
            };

            match self.hsp_manager.create_session(device.clone(), role).await {
                Ok(session) => {
                    if let Err(e) = session.connect(&bluez_device).await {
                        tracing::warn!("HSP connection failed: {}", e);
                    } else {
                        connected.push(if role == HspRole::AudioGateway {
                            AudioProfile::HspAudioGateway
                        } else {
                            AudioProfile::HspHeadset
                        });
                    }
                }
                Err(e) => tracing::warn!("HSP session creation failed: {}", e),
            }
        }

        // Track active sessions
        if !connected.is_empty() {
            self.active_sessions.lock().await.insert(device.address, connected.clone());
        }

        Ok(connected)
    }

    /// Disconnect all profiles for a device
    pub async fn disconnect_profiles(&mut self, address: &DeviceAddress) -> Result<()> {
        // Disconnect A2DP
        if let Some(session) = self.a2dp_manager.session_mut(address) {
            let _ = session.disconnect().await;
        }
        self.a2dp_manager.remove_session(address);

        // Disconnect HFP
        if let Some(session) = self.hfp_manager.session_mut(address) {
            let _ = session.disconnect_slc().await;
        }
        self.hfp_manager.remove_session(address);

        // Disconnect HSP
        if let Some(session) = self.hsp_manager.session_mut(address) {
            let _ = session.disconnect().await;
        }
        self.hsp_manager.remove_session(address);

        self.active_sessions.lock().await.remove(address);
        Ok(())
    }

    /// Get active profiles for device
    pub async fn active_profiles(&self, address: &DeviceAddress) -> Vec<AudioProfile> {
        self.active_sessions.lock().await
            .get(address)
            .cloned()
            .unwrap_or_default()
    }

    /// Check if profile is active
    pub async fn is_profile_active(&self, address: &DeviceAddress, profile: AudioProfile) -> bool {
        self.active_sessions.lock().await
            .get(address)
            .map(|profiles| profiles.contains(&profile))
            .unwrap_or(false)
    }

    /// Get A2DP session
    pub fn a2dp_session(&self, address: &DeviceAddress) -> Option<&A2dpSession> {
        self.a2dp_manager.session(address)
    }

    /// Get mutable A2DP session
    pub fn a2dp_session_mut(&mut self, address: &DeviceAddress) -> Option<&mut A2dpSession> {
        self.a2dp_manager.session_mut(address)
    }

    /// Get HFP session
    pub fn hfp_session(&self, address: &DeviceAddress) -> Option<&HfpSession> {
        self.hfp_manager.session(address)
    }

    /// Get mutable HFP session
    pub fn hfp_session_mut(&mut self, address: &DeviceAddress) -> Option<&mut HfpSession> {
        self.hfp_manager.session_mut(address)
    }

    /// Get HSP session
    pub fn hsp_session(&self, address: &DeviceAddress) -> Option<&HspSession> {
        self.hsp_manager.session(address)
    }

    /// Get mutable HSP session
    pub fn hsp_session_mut(&mut self, address: &DeviceAddress) -> Option<&mut HspSession> {
        self.hsp_manager.session_mut(address)
    }

    /// Switch A2DP codec
    pub async fn switch_a2dp_codec(&mut self, address: &DeviceAddress, codec_type: crate::codec::CodecType) -> Result<()> {
        if let Some(session) = self.a2dp_session_mut(address) {
            // Re-discover endpoints and select new codec
            // This would require re-negotiation
        }
        Err(Error::InvalidState("A2DP session not found".to_string()))
    }

    /// Set HFP wideband speech
    pub async fn set_hfp_wideband(&mut self, address: &DeviceAddress, enable: bool) -> Result<()> {
        if let Some(session) = self.hfp_session_mut(address) {
            // Re-negotiate codec
            if enable {
                // Switch to mSBC
            } else {
                // Switch to CVSD
            }
        }
        Err(Error::InvalidState("HFP session not found".to_string()))
    }

    /// Handle incoming call (for HFP AG)
    pub async fn handle_incoming_call(&mut self, address: &DeviceAddress, number: &str) -> Result<()> {
        if let Some(session) = self.hfp_session_mut(address) {
            session.incoming_call(number).await
        } else {
            Err(Error::InvalidState("HFP session not found".to_string()))
        }
    }

    /// Answer call (for HFP HF)
    pub async fn answer_call(&mut self, address: &DeviceAddress) -> Result<()> {
        if let Some(session) = self.hfp_session_mut(address) {
            session.answer_call(1).await // Answer first call
        } else {
            Err(Error::InvalidState("HFP session not found".to_string()))
        }
    }

    /// Hang up call
    pub async fn hangup_call(&mut self, address: &DeviceAddress) -> Result<()> {
        if let Some(session) = self.hfp_session_mut(address) {
            session.hangup_all().await
        } else {
            Err(Error::InvalidState("HFP session not found".to_string()))
        }
    }

    /// List all connected devices with active profiles
    pub async fn list_connected_devices(&self) -> Vec<(DeviceAddress, Vec<AudioProfile>)> {
        let sessions = self.active_sessions.lock().await;
        sessions.iter().map(|(addr, profiles)| (*addr, profiles.clone())).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_audio_profile_uuid() {
        assert_eq!(AudioProfile::A2dpSource.uuid(), "0000110d-0000-1000-8000-00805f9b34fb");
        assert_eq!(AudioProfile::HfpHandsFree.uuid(), "0000111e-0000-1000-8000-00805f9b34fb");
    }

    #[test]
    fn test_audio_profile_name() {
        assert_eq!(AudioProfile::A2dpSink.name(), "A2DP Sink");
        assert_eq!(AudioProfile::HspHeadset.name(), "HSP Headset");
    }
}