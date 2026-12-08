//! ALSA device enumeration and management

use alsa::card::Card;
use alsa::ctl::Ctl;
use alsa::pcm::{PCM, HwParams, Format, Access, State};
use std::collections::HashMap;

use crate::error::{Error, Result};

/// ALSA sound card information
#[derive(Debug, Clone)]
pub struct CardInfo {
    pub id: String,
    pub name: String,
    pub long_name: String,
    pub driver: String,
    pub components: String,
    pub devices: Vec<DeviceInfo>,
}

/// PCM device information
#[derive(Debug, Clone)]
pub struct DeviceInfo {
    pub card: i32,
    pub device: i32,
    pub subdevice: i32,
    pub name: String,
    pub direction: DeviceDirection,
    pub stream: StreamInfo,
}

/// Device direction
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceDirection {
    Playback,
    Capture,
}

/// Stream capabilities
#[derive(Debug, Clone)]
pub struct StreamInfo {
    pub formats: Vec<Format>,
    pub rates: Vec<u32>,
    pub min_channels: u32,
    pub max_channels: u32,
    pub min_period_size: u32,
    pub max_period_size: u32,
    pub min_buffer_size: u32,
    pub max_buffer_size: u32,
}

/// Enumerate all sound cards
pub fn enumerate_cards() -> Result<Vec<CardInfo>> {
    let mut cards = Vec::new();
    let mut card_num = -1;

    loop {
        card_num = Card::next(card_num)?;
        if card_num < 0 {
            break;
        }

        let card = Card::new(card_num)?;
        let info = card.get_id()?;
        let name = card.get_name()?;
        let long_name = card.get_longname()?;
        let driver = card.get_driver()?;
        let components = card.get_components()?;

        let devices = enumerate_devices(card_num)?;

        cards.push(CardInfo {
            id: info,
            name,
            long_name,
            driver,
            components,
            devices,
        });
    }

    Ok(cards)
}

/// Enumerate PCM devices for a card
pub fn enumerate_devices(card: i32) -> Result<Vec<DeviceInfo>> {
    let mut devices = Vec::new();
    let ctl = Ctl::new(&format!("hw:{}", card), false)?;

    let mut device_num = -1;
    loop {
        device_num = ctl.pcm_next_device(device_num)?;
        if device_num < 0 {
            break;
        }

        // Get playback devices
        if let Ok(pcm_info) = ctl.pcm_info(device_num, alsa::Direction::Playback) {
            let name = pcm_info.get_name()?.to_string();
            let subdevices = pcm_info.get_subdevices_count();
            let stream_info = get_stream_info(card, device_num, alsa::Direction::Playback)?;

            for subdevice in 0..subdevices {
                devices.push(DeviceInfo {
                    card,
                    device: device_num,
                    subdevice,
                    name: name.clone(),
                    direction: DeviceDirection::Playback,
                    stream: stream_info.clone(),
                });
            }
        }

        // Get capture devices
        if let Ok(pcm_info) = ctl.pcm_info(device_num, alsa::Direction::Capture) {
            let name = pcm_info.get_name()?.to_string();
            let subdevices = pcm_info.get_subdevices_count();
            let stream_info = get_stream_info(card, device_num, alsa::Direction::Capture)?;

            for subdevice in 0..subdevices {
                devices.push(DeviceInfo {
                    card,
                    device: device_num,
                    subdevice,
                    name: name.clone(),
                    direction: DeviceDirection::Capture,
                    stream: stream_info.clone(),
                });
            }
        }
    }

    Ok(devices)
}

/// Get stream capabilities
fn get_stream_info(card: i32, device: i32, direction: alsa::Direction) -> Result<StreamInfo> {
    let pcm = PCM::new(&format!("hw:{},{}", card, device), direction, false)?;
    let hw_params = HwParams::any(&pcm)?;

    let mut formats = Vec::new();
    for format in [
        Format::S16LE, Format::S24LE, Format::S32LE,
        Format::F32LE, Format::F64LE,
        Format::S16BE, Format::S24BE, Format::S32BE,
        Format::F32BE, Format::F64BE,
        Format::MU_LAW, Format::A_LAW,
    ] {
        if hw_params.test_format(format).is_ok() {
            formats.push(format);
        }
    }

    let rates = hw_params.get_rate_range()?;
    let channels = hw_params.get_channels_range()?;
    let period_size = hw_params.get_period_size_range()?;
    let buffer_size = hw_params.get_buffer_size_range()?;

    Ok(StreamInfo {
        formats,
        rates: (rates.0..=rates.1).collect(),
        min_channels: channels.0,
        max_channels: channels.1,
        min_period_size: period_size.0,
        max_period_size: period_size.1,
        min_buffer_size: buffer_size.0,
        max_buffer_size: buffer_size.1,
    })
}

/// Find device by name
pub fn find_device(name: &str) -> Result<Option<DeviceInfo>> {
    let cards = enumerate_cards()?;
    for card in cards {
        for device in card.devices {
            if device.name == name {
                return Ok(Some(device));
            }
        }
    }
    Ok(None)
}

/// Find device by card and device number
pub fn find_device_by_id(card: i32, device: i32, direction: DeviceDirection) -> Result<Option<DeviceInfo>> {
    let devices = enumerate_devices(card)?;
    for d in devices {
        if d.device == device && d.direction == direction {
            return Ok(Some(d));
        }
    }
    Ok(None)
}

/// Get default playback device
pub fn default_playback_device() -> Result<Option<DeviceInfo>> {
    let cards = enumerate_cards()?;
    for card in cards {
        for device in card.devices {
            if device.direction == DeviceDirection::Playback {
                return Ok(Some(device));
            }
        }
    }
    Ok(None)
}

/// Get default capture device
pub fn default_capture_device() -> Result<Option<DeviceInfo>> {
    let cards = enumerate_cards()?;
    for card in cards {
        for device in card.devices {
            if device.direction == DeviceDirection::Capture {
                return Ok(Some(device));
            }
        }
    }
    Ok(None)
}

/// Device manager for caching and monitoring
pub struct DeviceManager {
    cards: HashMap<i32, CardInfo>,
    default_playback: Option<DeviceInfo>,
    default_capture: Option<DeviceInfo>,
}

impl DeviceManager {
    pub fn new() -> Result<Self> {
        let cards = enumerate_cards()?
            .into_iter()
            .map(|c| (c.id.parse::<i32>().unwrap_or(0), c))
            .collect();

        let default_playback = default_playback_device()?;
        let default_capture = default_capture_device()?;

        Ok(Self {
            cards,
            default_playback,
            default_capture,
        })
    }

    pub fn refresh(&mut self) -> Result<()> {
        self.cards = enumerate_cards()?
            .into_iter()
            .map(|c| (c.id.parse::<i32>().unwrap_or(0), c))
            .collect();
        self.default_playback = default_playback_device()?;
        self.default_capture = default_capture_device()?;
        Ok(())
    }

    pub fn cards(&self) -> &HashMap<i32, CardInfo> {
        &self.cards
    }

    pub fn card(&self, id: i32) -> Option<&CardInfo> {
        self.cards.get(&id)
    }

    pub fn default_playback(&self) -> Option<&DeviceInfo> {
        self.default_playback.as_ref()
    }

    pub fn default_capture(&self) -> Option<&DeviceInfo> {
        self.default_capture.as_ref()
    }

    pub fn all_devices(&self) -> Vec<&DeviceInfo> {
        self.cards.values()
            .flat_map(|c| &c.devices)
            .collect()
    }

    pub fn playback_devices(&self) -> Vec<&DeviceInfo> {
        self.all_devices()
            .into_iter()
            .filter(|d| d.direction == DeviceDirection::Playback)
            .collect()
    }

    pub fn capture_devices(&self) -> Vec<&DeviceInfo> {
        self.all_devices()
            .into_iter()
            .filter(|d| d.direction == DeviceDirection::Capture)
            .collect()
    }
}

impl Default for DeviceManager {
    fn default() -> Self {
        Self::new().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_enumerate_cards() {
        let cards = enumerate_cards();
        assert!(cards.is_ok());
    }

    #[test]
    fn test_device_manager() {
        let mgr = DeviceManager::new();
        assert!(mgr.is_ok());
    }
}