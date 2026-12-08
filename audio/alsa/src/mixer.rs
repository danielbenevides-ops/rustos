//! ALSA Mixer control

use alsa::mixer::{Mixer, SelemId, SelemChannelId, Element};
use std::collections::HashMap;

use crate::error::{Error, Result};

/// Mixer control types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlType {
    Volume,
    Switch,
    Enum,
    Integer,
    Bytes,
    IEC958,
}

/// Mixer element info
#[derive(Debug, Clone)]
pub struct ElementInfo {
    pub name: String,
    pub index: u32,
    pub control_type: ControlType,
    pub channels: Vec<SelemChannelId>,
    pub min: i64,
    pub max: i64,
    pub enum_items: Vec<String>,
}

/// ALSA Mixer wrapper
pub struct AlsaMixer {
    mixer: Mixer,
    elements: HashMap<String, ElementInfo>,
}

impl AlsaMixer {
    /// Open mixer for a card
    pub fn new(card: &str) -> Result<Self> {
        let mixer = Mixer::new(card, false)?;
        let mut elements = HashMap::new();
        Self::load_elements(&mixer, &mut elements)?;
        Ok(Self { mixer, elements })
    }

    /// Load all mixer elements
    fn load_elements(mixer: &Mixer, elements: &mut HashMap<String, ElementInfo>) -> Result<()> {
        let mut elem = mixer.first_elem()?;
        while let Some(e) = elem {
            let sid = e.get_id();
            let name = sid.get_name().to_string();
            let index = sid.get_index();

            let control_type = match e.get_type() {
                alsa::mixer::ElemType::Volume => ControlType::Volume,
                alsa::mixer::ElemType::Switch => ControlType::Switch,
                alsa::mixer::ElemType::Enumerated => ControlType::Enum,
                alsa::mixer::ElemType::Integer => ControlType::Integer,
                alsa::mixer::ElemType::Bytes => ControlType::Bytes,
                alsa::mixer::ElemType::IEC958 => ControlType::IEC958,
                _ => ControlType::Integer,
            };

            let channels = e.get_channels()?;
            let (min, max) = e.get_range()?;

            let enum_items = if control_type == ControlType::Enum {
                e.get_enum_items()?
                    .iter()
                    .map(|s| s.to_string())
                    .collect()
            } else {
                Vec::new()
            };

            elements.insert(name.clone(), ElementInfo {
                name,
                index,
                control_type,
                channels,
                min,
                max,
                enum_items,
            });

            elem = mixer.next_elem()?;
        }
        Ok(())
    }

    /// Get all elements
    pub fn elements(&self) -> &HashMap<String, ElementInfo> {
        &self.elements
    }

    /// Find element by name
    pub fn find_element(&self, name: &str) -> Option<&ElementInfo> {
        self.elements.get(name)
    }

    /// Get playback volume
    pub fn playback_volume(&self, name: &str, channel: SelemChannelId) -> Result<i64> {
        let elem = self.find_elem(name)?;
        elem.get_playback_volume(channel)
    }

    /// Set playback volume
    pub fn set_playback_volume(&self, name: &str, channel: SelemChannelId, value: i64) -> Result<()> {
        let elem = self.find_elem(name)?;
        elem.set_playback_volume(channel, value)
    }

    /// Get playback volume range
    pub fn playback_volume_range(&self, name: &str) -> Result<(i64, i64)> {
        let elem = self.find_elem(name)?;
        elem.get_playback_volume_range()
    }

    /// Get playback switch (mute)
    pub fn playback_switch(&self, name: &str, channel: SelemChannelId) -> Result<bool> {
        let elem = self.find_elem(name)?;
        Ok(elem.get_playback_switch(channel)? != 0)
    }

    /// Set playback switch (mute)
    pub fn set_playback_switch(&self, name: &str, channel: SelemChannelId, value: bool) -> Result<()> {
        let elem = self.find_elem(name)?;
        elem.set_playback_switch(channel, if value { 1 } else { 0 })
    }

    /// Get capture volume
    pub fn capture_volume(&self, name: &str, channel: SelemChannelId) -> Result<i64> {
        let elem = self.find_elem(name)?;
        elem.get_capture_volume(channel)
    }

    /// Set capture volume
    pub fn set_capture_volume(&self, name: &str, channel: SelemChannelId, value: i64) -> Result<()> {
        let elem = self.find_elem(name)?;
        elem.set_capture_volume(channel, value)
    }

    /// Get capture switch
    pub fn capture_switch(&self, name: &str, channel: SelemChannelId) -> Result<bool> {
        let elem = self.find_elem(name)?;
        Ok(elem.get_capture_switch(channel)? != 0)
    }

    /// Set capture switch
    pub fn set_capture_switch(&self, name: &str, channel: SelemChannelId, value: bool) -> Result<()> {
        let elem = self.find_elem(name)?;
        elem.set_capture_switch(channel, if value { 1 } else { 0 })
    }

    /// Get enum item
    pub fn enum_item(&self, name: &str) -> Result<usize> {
        let elem = self.find_elem(name)?;
        elem.get_enum_item()
    }

    /// Set enum item
    pub fn set_enum_item(&self, name: &str, item: usize) -> Result<()> {
        let elem = self.find_elem(name)?;
        elem.set_enum_item(item)
    }

    /// Get enum items
    pub fn enum_items(&self, name: &str) -> Result<Vec<String>> {
        let elem = self.find_elem(name)?;
        Ok(elem.get_enum_items()?
            .iter()
            .map(|s| s.to_string())
            .collect())
    }

    /// Find element by name (internal)
    fn find_elem(&self, name: &str) -> Result<Element> {
        let sid = SelemId::new(name, 0);
        self.mixer.find_selem(&sid)
            .ok_or_else(|| Error::Mixer(format!("Element not found: {}", name)))
    }

    /// Get all playback volume controls
    pub fn playback_volumes(&self) -> Vec<String> {
        self.elements.iter()
            .filter(|(_, info)| info.control_type == ControlType::Volume)
            .map(|(name, _)| name.clone())
            .collect()
    }

    /// Get all capture volume controls
    pub fn capture_volumes(&self) -> Vec<String> {
        self.elements.iter()
            .filter(|(_, info)| info.control_type == ControlType::Volume)
            .map(|(name, _)| name.clone())
            .collect()
    }

    /// Get all switches
    pub fn switches(&self) -> Vec<String> {
        self.elements.iter()
            .filter(|(_, info)| info.control_type == ControlType::Switch)
            .map(|(name, _)| name.clone())
            .collect()
    }

    /// Handle mixer events
    pub fn handle_events(&self) -> Result<()> {
        self.mixer.handle_events()
    }

    /// Get poll descriptors
    pub fn poll_descriptors(&self) -> Result<Vec<std::os::unix::io::RawFd>> {
        self.mixer.poll_descriptors()
    }
}

/// High-level mixer controller for common operations
pub struct MixerController {
    mixer: AlsaMixer,
    default_playback: Option<String>,
    default_capture: Option<String>,
}

impl MixerController {
    /// Create a new mixer controller
    pub fn new(card: &str) -> Result<Self> {
        let mixer = AlsaMixer::new(card)?;
        let default_playback = mixer.playback_volumes().first().cloned();
        let default_capture = mixer.capture_volumes().first().cloned();
        Ok(Self {
            mixer,
            default_playback,
            default_capture,
        })
    }

    /// Get master playback volume (0.0 to 1.0)
    pub fn master_playback_volume(&self) -> Result<f32> {
        let name = self.default_playback.as_ref()
            .ok_or_else(|| Error::Mixer("No playback volume control".to_string()))?;
        let (min, max) = self.mixer.playback_volume_range(name)?;
        let vol = self.mixer.playback_volume(name, SelemChannelId::FrontLeft)?;
        Ok((vol - min) as f32 / (max - min) as f32)
    }

    /// Set master playback volume (0.0 to 1.0)
    pub fn set_master_playback_volume(&self, volume: f32) -> Result<()> {
        let name = self.default_playback.as_ref()
            .ok_or_else(|| Error::Mixer("No playback volume control".to_string()))?;
        let (min, max) = self.mixer.playback_volume_range(name)?;
        let value = min + (volume * (max - min) as f32) as i64;
        for channel in [SelemChannelId::FrontLeft, SelemChannelId::FrontRight] {
            self.mixer.set_playback_volume(name, channel, value)?;
        }
        Ok(())
    }

    /// Get master mute state
    pub fn master_mute(&self) -> Result<bool> {
        let name = self.default_playback.as_ref()
            .ok_or_else(|| Error::Mixer("No playback switch control".to_string()))?;
        self.mixer.playback_switch(name, SelemChannelId::FrontLeft)
    }

    /// Set master mute state
    pub fn set_master_mute(&self, mute: bool) -> Result<()> {
        let name = self.default_playback.as_ref()
            .ok_or_else(|| Error::Mixer("No playback switch control".to_string()))?;
        for channel in [SelemChannelId::FrontLeft, SelemChannelId::FrontRight] {
            self.mixer.set_playback_switch(name, channel, mute)?;
        }
        Ok(())
    }

    /// Toggle mute
    pub fn toggle_mute(&self) -> Result<bool> {
        let muted = self.master_mute()?;
        self.set_master_mute(!muted)?;
        Ok(!muted)
    }

    /// Get capture volume
    pub fn capture_volume(&self) -> Result<f32> {
        let name = self.default_capture.as_ref()
            .ok_or_else(|| Error::Mixer("No capture volume control".to_string()))?;
        let (min, max) = self.mixer.playback_volume_range(name)?;
        let vol = self.mixer.capture_volume(name, SelemChannelId::FrontLeft)?;
        Ok((vol - min) as f32 / (max - min) as f32)
    }

    /// Set capture volume
    pub fn set_capture_volume(&self, volume: f32) -> Result<()> {
        let name = self.default_capture.as_ref()
            .ok_or_else(|| Error::Mixer("No capture volume control".to_string()))?;
        let (min, max) = self.mixer.playback_volume_range(name)?;
        let value = min + (volume * (max - min) as f32) as i64;
        for channel in [SelemChannelId::FrontLeft, SelemChannelId::FrontRight] {
            self.mixer.set_capture_volume(name, channel, value)?;
        }
        Ok(())
    }

    /// Get underlying mixer
    pub fn mixer(&self) -> &AlsaMixer {
        &self.mixer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mixer_creation() {
        // This would require actual ALSA hardware
        // let mixer = AlsaMixer::new("default");
        // assert!(mixer.is_ok());
    }
}