//! Bluetooth device representation

use bitflags::bitflags;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;

use crate::error::{Error, Result};

/// Bluetooth device address
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DeviceAddress {
    bytes: [u8; 6],
}

impl DeviceAddress {
    /// Create from bytes
    pub fn new(bytes: [u8; 6]) -> Self {
        Self { bytes }
    }

    /// Create from string (format: "XX:XX:XX:XX:XX:XX")
    pub fn parse(s: &str) -> Result<Self> {
        let parts: Vec<&str> = s.split(':').collect();
        if parts.len() != 6 {
            return Err(Error::InvalidState("Invalid address format".to_string()));
        }

        let mut bytes = [0u8; 6];
        for (i, part) in parts.iter().enumerate() {
            bytes[i] = u8::from_str_radix(part, 16)
                .map_err(|_| Error::InvalidState("Invalid hex in address".to_string()))?;
        }
        Ok(Self::new(bytes))
    }

    /// Get bytes
    pub fn bytes(&self) -> &[u8; 6] {
        &self.bytes
    }

    /// Check if address is valid (not all zeros)
    pub fn is_valid(&self) -> bool {
        self.bytes != [0, 0, 0, 0, 0, 0]
    }
}

impl fmt::Display for DeviceAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
            self.bytes[0], self.bytes[1], self.bytes[2],
            self.bytes[3], self.bytes[4], self.bytes[5])
    }
}

impl std::str::FromStr for DeviceAddress {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self> {
        Self::parse(s)
    }
}

/// Device class bitflags
bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub struct DeviceClass: u32 {
        const LIMITED_DISCOVERABLE = 0x00000001;
        const POSITIONING = 0x00010000;
        const NETWORKING = 0x00020000;
        const RENDERING = 0x00040000;
        const CAPTURING = 0x00080000;
        const OBJECT_TRANSFER = 0x00100000;
        const AUDIO = 0x00200000;
        const TELEPHONY = 0x00400000;
        const INFORMATION = 0x00800000;

        // Major classes
        const MAJOR_MISC = 0x00000000;
        const MAJOR_COMPUTER = 0x00000100;
        const MAJOR_PHONE = 0x00000200;
        const MAJOR_NETWORK = 0x00000300;
        const MAJOR_AUDIO = 0x00000400;
        const MAJOR_PERIPHERAL = 0x00000500;
        const MAJOR_IMAGING = 0x00000600;
        const MAJOR_WEARABLE = 0x00000700;
        const MAJOR_TOY = 0x00000800;
        const MAJOR_HEALTH = 0x00000900;

        // Audio minor classes
        const MINOR_HEADSET = 0x00000001;
        const MINOR_HANDSFREE = 0x00000002;
        const MINOR_MICROPHONE = 0x00000004;
        const MINOR_LOUDSPEAKER = 0x00000008;
        const MINOR_HEADPHONES = 0x00000010;
        const MINOR_PORTABLE_AUDIO = 0x00000020;
        const MINOR_CAR_AUDIO = 0x00000040;
        const MINOR_SETTOP_BOX = 0x00000080;
        const MINOR_HIFI_AUDIO = 0x00000100;
        const MINOR_VCR = 0x00000200;
        const MINOR_VIDEO_CAMERA = 0x00000400;
        const MINOR_CAMCORDER = 0x00000800;
        const MINOR_VIDEO_MONITOR = 0x00001000;
        const MINOR_VIDEO_DISPLAY = 0x00002000;
        const MINOR_VIDEO_CONFERENCING = 0x00004000;
        const MINOR_GAMING_TOY = 0x00008000;
    }
}

impl DeviceClass {
    /// Get major class
    pub fn major_class(&self) -> u32 {
        (self.bits() >> 8) & 0x1F
    }

    /// Get minor class
    pub fn minor_class(&self) -> u32 {
        self.bits() & 0xFF
    }

    /// Check if audio device
    pub fn is_audio(&self) -> bool {
        self.contains(DeviceClass::AUDIO) || self.major_class() == 0x04
    }

    /// Check if headset
    pub fn is_headset(&self) -> bool {
        self.contains(DeviceClass::MINOR_HEADSET)
    }

    /// Check if headphones
    pub fn is_headphones(&self) -> bool {
        self.contains(DeviceClass::MINOR_HEADPHONES)
    }

    /// Check if speaker
    pub fn is_speaker(&self) -> bool {
        self.contains(DeviceClass::MINOR_LOUDSPEAKER)
    }

    /// Check if phone
    pub fn is_phone(&self) -> bool {
        self.major_class() == 0x02
    }
}

/// Bluetooth device information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BluetoothDevice {
    pub path: String,
    pub address: DeviceAddress,
    pub name: String,
    pub alias: String,
    pub paired: bool,
    pub trusted: bool,
    pub connected: bool,
    pub uuids: Vec<String>,
    pub class: DeviceClass,
    pub rssi: Option<i16>,
    pub tx_power: Option<i16>,
    pub services: HashMap<String, ServiceInfo>,
}

impl BluetoothDevice {
    /// Check if device supports A2DP
    pub fn supports_a2dp(&self) -> bool {
        self.uuids.iter().any(|uuid| {
            uuid == "0000110d-0000-1000-8000-00805f9b34fb" || // A2DP Source
            uuid == "0000110e-0000-1000-8000-00805f9b34fb"    // A2DP Sink
        })
    }

    /// Check if device supports HFP
    pub fn supports_hfp(&self) -> bool {
        self.uuids.iter().any(|uuid| {
            uuid == "0000111e-0000-1000-8000-00805f9b34fb" || // HFP
            uuid == "0000111f-0000-1000-8000-00805f9b34fb"    // HFP AG
        })
    }

    /// Check if device supports HSP
    pub fn supports_hsp(&self) -> bool {
        self.uuids.iter().any(|uuid| {
            uuid == "00001108-0000-1000-8000-00805f9b34fb" || // HSP
            uuid == "00001109-0000-1000-8000-00805f9b34fb"    // HSP AG
        })
    }

    /// Check if device supports AVRCP
    pub fn supports_avrcp(&self) -> bool {
        self.uuids.iter().any(|uuid| {
            uuid == "0000110c-0000-1000-8000-00805f9b34fb" || // AVRCP Target
            uuid == "0000110d-0000-1000-8000-00805f9b34fb"    // AVRCP Controller
        })
    }

    /// Get audio UUIDs
    pub fn audio_uuids(&self) -> Vec<String> {
        self.uuids.iter()
            .filter(|uuid| {
                uuid.starts_with("0000110") || // Audio profiles
                uuid.starts_with("0000111")    // HFP/HSP
            })
            .cloned()
            .collect()
    }
}

/// Service information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceInfo {
    pub uuid: String,
    pub name: String,
    pub primary: bool,
    pub characteristics: Vec<CharacteristicInfo>,
}

/// Characteristic information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacteristicInfo {
    pub uuid: String,
    pub flags: Vec<String>,
    pub descriptors: Vec<DescriptorInfo>,
}

/// Descriptor information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DescriptorInfo {
    pub uuid: String,
    pub value: Vec<u8>,
}

/// Battery information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatteryInfo {
    pub percentage: u8,
    pub charging: bool,
}

/// Media control
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaControl {
    Play,
    Pause,
    Stop,
    Next,
    Previous,
    FastForward,
    Rewind,
}

/// Volume control
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VolumeControl {
    Up,
    Down,
    Mute,
    Unmute,
}

/// Device connection state
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConnectionState {
    Disconnected,
    Connecting,
    Connected,
    Disconnecting,
}

/// Pairing state
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PairingState {
    Unpaired,
    Pairing,
    Paired,
    Failed,
}

/// Bluetooth adapter information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdapterInfo {
    pub path: String,
    pub address: DeviceAddress,
    pub name: String,
    pub alias: String,
    pub powered: bool,
    pub discoverable: bool,
    pub discoverable_timeout: u32,
    pub pairable: bool,
    pub pairable_timeout: u32,
    pub discovering: bool,
    pub uuids: Vec<String>,
    pub modalias: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_device_address() {
        let addr = DeviceAddress::parse("AA:BB:CC:DD:EE:FF").unwrap();
        assert_eq!(addr.bytes(), &[0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF]);
        assert_eq!(addr.to_string(), "AA:BB:CC:DD:EE:FF");
    }

    #[test]
    fn test_device_class() {
        let class = DeviceClass::AUDIO | DeviceClass::MAJOR_AUDIO | DeviceClass::MINOR_HEADPHONES;
        assert!(class.is_audio());
        assert!(class.is_headphones());
        assert!(!class.is_headset());
    }

    #[test]
    fn test_device_supports() {
        let mut device = BluetoothDevice {
            path: "/test".to_string(),
            address: DeviceAddress::new([0; 6]),
            name: "Test".to_string(),
            alias: "Test".to_string(),
            paired: false,
            trusted: false,
            connected: false,
            uuids: vec!["0000110d-0000-1000-8000-00805f9b34fb".to_string()],
            class: DeviceClass::empty(),
            rssi: None,
            tx_power: None,
            services: HashMap::new(),
        };
        assert!(device.supports_a2dp());
        assert!(!device.supports_hfp());
    }
}