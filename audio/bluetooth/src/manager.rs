//! High-level Bluetooth audio manager

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;

use crate::bluez::{BlueZManager, BlueZAdapter};
use crate::device::{BluetoothDevice, DeviceAddress, DeviceClass};
use crate::profile::{ProfileManager, AudioProfile, ProfileState};
use crate::error::{Error, Result};

/// Bluetooth audio manager configuration
#[derive(Debug, Clone)]
pub struct BluetoothAudioConfig {
    pub auto_connect: bool,
    pub auto_switch_profile: bool,
    pub preferred_codec_order: Vec<crate::codec::CodecType>,
    pub enable_wideband_speech: bool,
    pub default_a2dp_role: crate::a2dp::A2dpRole,
    pub default_hfp_role: crate::hfp::HfpRole,
    pub default_hsp_role: crate::hsp::HspRole,
}

impl Default for BluetoothAudioConfig {
    fn default() -> Self {
        Self {
            auto_connect: true,
            auto_switch_profile: true,
            preferred_codec_order: vec![
                crate::codec::CodecType::Ldac,
                crate::codec::CodecType::Aac,
                crate::codec::CodecType::Sbc,
            ],
            enable_wideband_speech: true,
            default_a2dp_role: crate::a2dp::A2dpRole::Sink,
            default_hfp_role: crate::hfp::HfpRole::HandsFree,
            default_hsp_role: crate::hsp::HspRole::Headset,
        }
    }
}

/// Device connection info
#[derive(Debug, Clone)]
pub struct ConnectedDevice {
    pub device: BluetoothDevice,
    pub profiles: Vec<AudioProfile>,
    pub primary_profile: Option<AudioProfile>,
    pub battery: Option<u8>,
    pub signal_strength: Option<i16>,
}

/// Bluetooth audio manager
pub struct BluetoothAudioManager {
    config: BluetoothAudioConfig,
    bluez: Arc<Mutex<BlueZManager>>,
    profile_manager: Arc<Mutex<ProfileManager>>,
    known_devices: Arc<Mutex<HashMap<DeviceAddress, ConnectedDevice>>>,
    default_adapter: Arc<Mutex<Option<BlueZAdapter>>>,
    callbacks: Arc<Mutex<ManagerCallbacks>>,
}

#[derive(Default)]
struct ManagerCallbacks {
    on_device_connected: Option<Box<dyn Fn(&ConnectedDevice) + Send + Sync>>,
    on_device_disconnected: Option<Box<dyn Fn(&DeviceAddress) + Send + Sync>>,
    on_profile_connected: Option<Box<dyn Fn(&DeviceAddress, AudioProfile) + Send + Sync>>,
    on_profile_disconnected: Option<Box<dyn Fn(&DeviceAddress, AudioProfile) + Send + Sync>>,
    on_battery_changed: Option<Box<dyn Fn(&DeviceAddress, u8) + Send + Sync>>,
    on_signal_changed: Option<Box<dyn Fn(&DeviceAddress, i16) + Send + Sync>>,
}

impl BluetoothAudioManager {
    /// Create new Bluetooth audio manager
    pub async fn new(config: BluetoothAudioConfig) -> Result<Self> {
        let bluez = Arc::new(Mutex::new(BlueZManager::new().await?));
        let bluez_clone = bluez.clone();
        let profile_manager = Arc::new(Mutex::new(ProfileManager::new(bluez_clone).await?));

        Ok(Self {
            config,
            bluez,
            profile_manager,
            known_devices: Arc::new(Mutex::new(HashMap::new())),
            default_adapter: Arc::new(Mutex::new(None)),
            callbacks: Arc::new(Mutex::new(ManagerCallbacks::default())),
        })
    }

    /// Initialize and start the manager
    pub async fn start(&mut self) -> Result<()> {
        // Discover adapters
        let mut bluez = self.bluez.lock().await;
        let adapters = bluez.discover_adapters().await?;

        if let Some(adapter_path) = adapters.first() {
            if let Some(adapter) = bluez.adapter(adapter_path) {
                *self.default_adapter.lock().await = Some(adapter.clone());

                // Power on adapter
                adapter.set_powered(true).await?;

                // Set discoverable if needed
                if self.config.auto_connect {
                    adapter.set_discoverable(true).await?;
                    adapter.set_pairable(true).await?;
                }
            }
        }

        // Start device discovery
        if let Some(adapter) = self.default_adapter.lock().await.as_ref() {
            adapter.start_discovery().await?;
        }

        Ok(())
    }

    /// Stop the manager
    pub async fn stop(&mut self) -> Result<()> {
        if let Some(adapter) = self.default_adapter.lock().await.as_ref() {
            adapter.stop_discovery().await?;
            adapter.set_powered(false).await?;
        }

        // Disconnect all devices
        let devices: Vec<DeviceAddress> = {
            let known = self.known_devices.lock().await;
            known.keys().cloned().collect()
        };

        for addr in devices {
            self.disconnect_device(&addr).await?;
        }

        Ok(())
    }

    /// Get configuration
    pub fn config(&self) -> &BluetoothAudioConfig {
        &self.config
    }

    /// Set device connected callback
    pub async fn set_device_connected_callback<F>(&self, callback: F)
    where
        F: Fn(&ConnectedDevice) + Send + Sync + 'static,
    {
        self.callbacks.lock().await.on_device_connected = Some(Box::new(callback));
    }

    /// Set device disconnected callback
    pub async fn set_device_disconnected_callback<F>(&self, callback: F)
    where
        F: Fn(&DeviceAddress) + Send + Sync + 'static,
    {
        self.callbacks.lock().await.on_device_disconnected = Some(Box::new(callback));
    }

    /// Set profile connected callback
    pub async fn set_profile_connected_callback<F>(&self, callback: F)
    where
        F: Fn(&DeviceAddress, AudioProfile) + Send + Sync + 'static,
    {
        self.callbacks.lock().await.on_profile_connected = Some(Box::new(callback));
    }

    /// Set profile disconnected callback
    pub async fn set_profile_disconnected_callback<F>(&self, callback: F)
    where
        F: Fn(&DeviceAddress, AudioProfile) + Send + Sync + 'static,
    {
        self.callbacks.lock().await.on_profile_disconnected = Some(Box::new(callback));
    }

    /// Set battery changed callback
    pub async fn set_battery_callback<F>(&self, callback: F)
    where
        F: Fn(&DeviceAddress, u8) + Send + Sync + 'static,
    {
        self.callbacks.lock().await.on_battery_changed = Some(Box::new(callback));
    }

    /// Set signal changed callback
    pub async fn set_signal_callback<F>(&self, callback: F)
    where
        F: Fn(&DeviceAddress, i16) + Send + Sync + 'static,
    {
        self.callbacks.lock().await.on_signal_changed = Some(Box::new(callback));
    }

    /// Connect to a device
    pub async fn connect_device(&mut self, address: &DeviceAddress) -> Result<Vec<AudioProfile>> {
        let bluez = self.bluez.lock().await;
        let adapter = self.default_adapter.lock().await
            .as_ref()
            .cloned()
            .ok_or_else(|| Error::InvalidState("No default adapter".to_string()))?;

        // Get or create device proxy
        // In real implementation, would use BlueZ Device1 interface
        let device = self.get_or_create_device(&bluez, &adapter, address).await?;

        // Connect profiles
        let profiles = self.profile_manager.lock().await.connect_profiles(&device).await?;

        // Update known devices
        let mut known = self.known_devices.lock().await;
        let connected = ConnectedDevice {
            device: device.clone(),
            profiles: profiles.clone(),
            primary_profile: profiles.first().copied(),
            battery: None,
            signal_strength: device.rssi,
        };
        known.insert(*address, connected.clone());

        // Notify callbacks
        if let Some(cb) = &self.callbacks.lock().await.on_device_connected {
            cb(&connected);
        }

        for profile in &profiles {
            if let Some(cb) = &self.callbacks.lock().await.on_profile_connected {
                cb(address, *profile);
            }
        }

        Ok(profiles)
    }

    /// Disconnect from a device
    pub async fn disconnect_device(&mut self, address: &DeviceAddress) -> Result<()> {
        // Get current profiles before disconnecting
        let profiles = {
            let known = self.known_devices.lock().await;
            known.get(address).map(|d| d.profiles.clone()).unwrap_or_default()
        };

        // Disconnect profiles
        self.profile_manager.lock().await.disconnect_profiles(address).await?;

        // Remove from known devices
        self.known_devices.lock().await.remove(address);

        // Notify callbacks
        if let Some(cb) = &self.callbacks.lock().await.on_device_disconnected {
            cb(address);
        }

        for profile in profiles {
            if let Some(cb) = &self.callbacks.lock().await.on_profile_disconnected {
                cb(address, profile);
            }
        }

        Ok(())
    }

    /// Get connected device info
    pub async fn get_device(&self, address: &DeviceAddress) -> Option<ConnectedDevice> {
        self.known_devices.lock().await.get(address).cloned()
    }

    /// List all connected devices
    pub async fn list_devices(&self) -> Vec<ConnectedDevice> {
        self.known_devices.lock().await.values().cloned().collect()
    }

    /// Get active profile for device
    pub async fn active_profile(&self, address: &DeviceAddress) -> Option<AudioProfile> {
        let known = self.known_devices.lock().await;
        known.get(address).and_then(|d| d.primary_profile)
    }

    /// Switch active profile
    pub async fn switch_profile(&mut self, address: &DeviceAddress, profile: AudioProfile) -> Result<()> {
        let mut known = self.known_devices.lock().await;
        if let Some(device) = known.get_mut(address) {
            if device.profiles.contains(&profile) {
                device.primary_profile = Some(profile);
                Ok(())
            } else {
                Err(Error::InvalidState("Profile not connected".to_string()))
            }
        } else {
            Err(Error::DeviceNotFound(address.to_string()))
        }
    }

    /// Set A2DP codec preference
    pub async fn set_codec_preference(&mut self, address: &DeviceAddress, codec: crate::codec::CodecType) -> Result<()> {
        self.profile_manager.lock().await.switch_a2dp_codec(address, codec).await
    }

    /// Enable/disable HFP wideband speech
    pub async fn set_hfp_wideband(&mut self, address: &DeviceAddress, enable: bool) -> Result<()> {
        self.profile_manager.lock().await.set_hfp_wideband(address, enable).await
    }

    /// Answer incoming call
    pub async fn answer_call(&mut self, address: &DeviceAddress) -> Result<()> {
        self.profile_manager.lock().await.answer_call(address).await
    }

    /// Hang up call
    pub async fn hangup_call(&mut self, address: &DeviceAddress) -> Result<()> {
        self.profile_manager.lock().await.hangup_call(address).await
    }

    /// Get battery level for device
    pub async fn get_battery(&self, address: &DeviceAddress) -> Option<u8> {
        self.known_devices.lock().await
            .get(address)
            .and_then(|d| d.battery)
    }

    /// Update battery level (called from battery service)
    pub async fn update_battery(&self, address: &DeviceAddress, level: u8) -> Result<()> {
        let mut known = self.known_devices.lock().await;
        if let Some(device) = known.get_mut(address) {
            device.battery = Some(level);
            if let Some(cb) = &self.callbacks.lock().await.on_battery_changed {
                cb(address, level);
            }
        }
        Ok(())
    }

    /// Update signal strength
    pub async fn update_signal(&self, address: &DeviceAddress, rssi: i16) -> Result<()> {
        let mut known = self.known_devices.lock().await;
        if let Some(device) = known.get_mut(address) {
            device.signal_strength = Some(rssi);
            device.device.rssi = Some(rssi);
            if let Some(cb) = &self.callbacks.lock().await.on_signal_changed {
                cb(address, rssi);
            }
        }
        Ok(())
    }

    /// Get A2DP session for streaming
    pub async fn a2dp_session(&self, address: &DeviceAddress) -> Option<crate::a2dp::A2dpSession> {
        // Would return a clone or reference to session
        None
    }

    /// Get HFP session for calls
    pub async fn hfp_session(&self, address: &DeviceAddress) -> Option<crate::hfp::HfpSession> {
        None
    }

    /// Start device discovery
    pub async fn start_discovery(&self) -> Result<()> {
        if let Some(adapter) = self.default_adapter.lock().await.as_ref() {
            adapter.start_discovery().await?;
        }
        Ok(())
    }

    /// Stop device discovery
    pub async fn stop_discovery(&self) -> Result<()> {
        if let Some(adapter) = self.default_adapter.lock().await.as_ref() {
            adapter.stop_discovery().await?;
        }
        Ok(())
    }

    /// Check if discovering
    pub async fn is_discovering(&self) -> Result<bool> {
        if let Some(adapter) = self.default_adapter.lock().await.as_ref() {
            adapter.discovering().await
        } else {
            Ok(false)
        }
    }

    /// Pair with device
    pub async fn pair_device(&self, address: &DeviceAddress) -> Result<()> {
        if let Some(adapter) = self.default_adapter.lock().await.as_ref() {
            // Find device path and pair
            let devices = adapter.devices().await?;
            for device in devices {
                if device.address == *address {
                    let bluez_device = BlueZManager::new_device_proxy(&device.path).await?;
                    bluez_device.pair().await?;
                    return Ok(());
                }
            }
        }
        Err(Error::DeviceNotFound(address.to_string()))
    }

    /// Unpair device
    pub async fn unpair_device(&self, address: &DeviceAddress) -> Result<()> {
        if let Some(adapter) = self.default_adapter.lock().await.as_ref() {
            let devices = adapter.devices().await?;
            for device in devices {
                if device.address == *address {
                    adapter.remove_device(&device.path).await?;
                    return Ok(());
                }
            }
        }
        Err(Error::DeviceNotFound(address.to_string()))
    }

    /// Trust device
    pub async fn trust_device(&self, address: &DeviceAddress) -> Result<()> {
        if let Some(adapter) = self.default_adapter.lock().await.as_ref() {
            let devices = adapter.devices().await?;
            for device in devices {
                if device.address == *address {
                    let bluez_device = BlueZManager::new_device_proxy(&device.path).await?;
                    bluez_device.set_trusted(true).await?;
                    return Ok(());
                }
            }
        }
        Err(Error::DeviceNotFound(address.to_string()))
    }

    /// Get adapter info
    pub async fn adapter_info(&self) -> Result<Option<crate::device::AdapterInfo>> {
        if let Some(adapter) = self.default_adapter.lock().await.as_ref() {
            let address = adapter.address().await?;
            let name = adapter.name().await?;
            let alias = adapter.alias().await?;
            let powered = adapter.powered().await?;
            let discoverable = adapter.discoverable().await?;
            let discoverable_timeout = adapter.discoverable_timeout().await?;
            let pairable = adapter.pairable().await?;
            let pairable_timeout = adapter.pairable_timeout().await?;
            let discovering = adapter.discovering().await?;
            let uuids = adapter.uuids().await?;

            Ok(Some(crate::device::AdapterInfo {
                path: adapter.path().to_string(),
                address,
                name,
                alias,
                powered,
                discoverable,
                discoverable_timeout,
                pairable,
                pairable_timeout,
                discovering,
                uuids,
                modalias: String::new(),
            }))
        } else {
            Ok(None)
        }
    }

    /// Get or create device from BlueZ
    async fn get_or_create_device(
        &self,
        bluez: &BlueZManager,
        adapter: &BlueZAdapter,
        address: &DeviceAddress,
    ) -> Result<BluetoothDevice> {
        let devices = adapter.devices().await?;

        for device in devices {
            if device.address == *address {
                return Ok(device);
            }
        }

        // Device not known, would need to create it via BlueZ
        Err(Error::DeviceNotFound(address.to_string()))
    }
}

impl Drop for BluetoothAudioManager {
    fn drop(&mut self) {
        // Cleanup would happen in stop()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_manager_creation() {
        let config = BluetoothAudioConfig::default();
        let manager = BluetoothAudioManager::new(config).await;
        assert!(manager.is_ok());
    }

    #[test]
    fn test_default_config() {
        let config = BluetoothAudioConfig::default();
        assert!(config.auto_connect);
        assert!(config.enable_wideband_speech);
        assert_eq!(config.preferred_codec_order[0], crate::codec::CodecType::Ldac);
    }
}