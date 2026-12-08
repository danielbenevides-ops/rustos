//! ALSA UCM (Use Case Manager) configuration

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::fs;

use crate::error::{Error, Result};

/// UCM configuration for a device
#[derive(Debug, Clone)]
pub struct UcmConfig {
    pub name: String,
    pub comment: String,
    pub syntax_version: String,
    pub sections: HashMap<String, UcmSection>,
}

/// UCM section (Device, Verb, Modifier, etc.)
#[derive(Debug, Clone)]
pub struct UcmSection {
    pub name: String,
    pub comment: String,
    pub values: HashMap<String, String>,
    pub subsections: HashMap<String, UcmSection>,
}

/// UCM device configuration
#[derive(Debug, Clone)]
pub struct UcmDevice {
    pub name: String,
    pub comment: String,
    pub playback_priority: i32,
    pub capture_priority: i32,
    pub playback_pcm: String,
    pub capture_pcm: String,
    pub playback_channels: u32,
    pub capture_channels: u32,
    pub controls: Vec<UcmControl>,
    pub modifiers: Vec<String>,
    pub enable_sequence: Vec<UcmAction>,
    pub disable_sequence: Vec<UcmAction>,
    pub value: HashMap<String, String>,
}

/// UCM verb configuration
#[derive(Debug, Clone)]
pub struct UcmVerb {
    pub name: String,
    pub comment: String,
    pub devices: Vec<String>,
    pub enable_sequence: Vec<UcmAction>,
    pub disable_sequence: Vec<UcmAction>,
    pub value: HashMap<String, String>,
}

/// UCM modifier configuration
#[derive(Debug, Clone)]
pub struct UcmModifier {
    pub name: String,
    pub comment: String,
    pub devices: Vec<String>,
    pub enable_sequence: Vec<UcmAction>,
    pub disable_sequence: Vec<UcmAction>,
    pub value: HashMap<String, String>,
}

/// UCM control definition
#[derive(Debug, Clone)]
pub struct UcmControl {
    pub name: String,
    pub comment: String,
    pub control_type: ControlType,
    pub device: String,
    pub index: u32,
    pub min: i64,
    pub max: i64,
    pub step: i64,
    pub enum_values: Vec<String>,
}

/// Control types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlType {
    Volume,
    Switch,
    Enum,
    Integer,
    Bytes,
    IEC958,
}

/// UCM action (for enable/disable sequences)
#[derive(Debug, Clone)]
pub enum UcmAction {
    Cset { name: String, value: String },
    Cget { name: String },
    Device { name: String },
    Verb { name: String },
    Modifier { name: String },
    Comment(String),
}

/// UCM parser and generator
pub struct UcmManager {
    config_dir: PathBuf,
    configs: HashMap<String, UcmConfig>,
}

impl UcmManager {
    /// Create new UCM manager
    pub fn new<P: AsRef<Path>>(config_dir: P) -> Result<Self> {
        let config_dir = config_dir.as_ref().to_path_buf();
        fs::create_dir_all(&config_dir)?;
        Ok(Self {
            config_dir,
            configs: HashMap::new(),
        })
    }

    /// Load all UCM configurations
    pub fn load_all(&mut self) -> Result<()> {
        if !self.config_dir.exists() {
            return Ok(());
        }

        for entry in fs::read_dir(&self.config_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("conf") {
                if let Ok(config) = self.parse_config(&path) {
                    self.configs.insert(config.name.clone(), config);
                }
            }
        }
        Ok(())
    }

    /// Parse UCM configuration file
    fn parse_config(&self, path: &Path) -> Result<UcmConfig> {
        let content = fs::read_to_string(path)?;
        let mut lines = content.lines().peekable();

        let mut config = UcmConfig {
            name: String::new(),
            comment: String::new(),
            syntax_version: String::new(),
            sections: HashMap::new(),
        };

        while let Some(line) = lines.next() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }

            if line.starts_with("Syntax") {
                config.syntax_version = line.split_whitespace().nth(1).unwrap_or("").to_string();
            } else if line.starts_with("Section") {
                let section_name = line.split_whitespace().nth(1).unwrap_or("").trim_matches('"');
                let section = self.parse_section(&mut lines, section_name)?;
                config.sections.insert(section_name.to_string(), section);
            }
        }

        Ok(config)
    }

    /// Parse a UCM section
    fn parse_section(&self, lines: &mut std::iter::Peekable<std::str::Lines>, name: &str) -> Result<UcmSection> {
        let mut section = UcmSection {
            name: name.to_string(),
            comment: String::new(),
            values: HashMap::new(),
            subsections: HashMap::new(),
        };

        while let Some(line) = lines.next() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }

            if line == "EndSection" {
                break;
            }

            if line.starts_with("Comment") {
                section.comment = line.split_whitespace().skip(1).collect::<Vec<_>>().join(" ");
            } else if line.starts_with("Value") {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 3 {
                    section.values.insert(parts[1].to_string(), parts[2..].join(" "));
                }
            } else if line.starts_with("Section") {
                let subsection_name = line.split_whitespace().nth(1).unwrap_or("").trim_matches('"');
                let subsection = self.parse_section(lines, subsection_name)?;
                section.subsections.insert(subsection_name.to_string(), subsection);
            }
        }

        Ok(section)
    }

    /// Generate UCM configuration for a device
    pub fn generate_device_config(&self, device: &UcmDevice) -> String {
        let mut out = String::new();
        out.push_str(&format!("SectionDevice.\"{}\" {{\n", device.name));
        out.push_str(&format!("    Comment \"{}\"\n", device.comment));
        out.push_str(&format!("    PlaybackPriority {}\n", device.playback_priority));
        out.push_str(&format!("    CapturePriority {}\n", device.capture_priority));
        out.push_str(&format!("    PlaybackPCM \"{}\"\n", device.playback_pcm));
        out.push_str(&format!("    CapturePCM \"{}\"\n", device.capture_pcm));
        out.push_str(&format!("    PlaybackChannels {}\n", device.playback_channels));
        out.push_str(&format!("    CaptureChannels {}\n", device.capture_channels));

        for control in &device.controls {
            out.push_str(&self.generate_control(control));
        }

        for modifier in &device.modifiers {
            out.push_str(&format!("    Modifier \"{}\"\n", modifier));
        }

        if !device.enable_sequence.is_empty() {
            out.push_str("    EnableSequence [\n");
            for action in &device.enable_sequence {
                out.push_str(&format!("        {}\n", self.action_to_string(action)));
            }
            out.push_str("    ]\n");
        }

        if !device.disable_sequence.is_empty() {
            out.push_str("    DisableSequence [\n");
            for action in &device.disable_sequence {
                out.push_str(&format!("        {}\n", self.action_to_string(action)));
            }
            out.push_str("    ]\n");
        }

        for (k, v) in &device.value {
            out.push_str(&format!("    Value {{ {} {} }}\n", k, v));
        }

        out.push_str("}\n");
        out
    }

    /// Generate control definition
    fn generate_control(&self, control: &UcmControl) -> String {
        let mut out = String::new();
        out.push_str(&format!("    Control \"{}\" {{\n", control.name));
        out.push_str(&format!("        Comment \"{}\"\n", control.comment));
        out.push_str(&format!("        Type {}\n", match control.control_type {
            ControlType::Volume => "Volume",
            ControlType::Switch => "Switch",
            ControlType::Enum => "Enum",
            ControlType::Integer => "Integer",
            ControlType::Bytes => "Bytes",
            ControlType::IEC958 => "IEC958",
        }));
        out.push_str(&format!("        Device \"{}\"\n", control.device));
        out.push_str(&format!("        Index {}\n", control.index));
        out.push_str(&format!("        Min {}\n", control.min));
        out.push_str(&format!("        Max {}\n", control.max));
        if control.step > 0 {
            out.push_str(&format!("        Step {}\n", control.step));
        }
        for val in &control.enum_values {
            out.push_str(&format!("        Enum \"{}\"\n", val));
        }
        out.push_str("    }\n");
        out
    }

    /// Convert action to string
    fn action_to_string(&self, action: &UcmAction) -> String {
        match action {
            UcmAction::Cset { name, value } => format!("cset \"{}\" \"{}\"", name, value),
            UcmAction::Cget { name } => format!("cget \"{}\"", name),
            UcmAction::Device { name } => format!("device \"{}\"", name),
            UcmAction::Verb { name } => format!("verb \"{}\"", name),
            UcmAction::Modifier { name } => format!("modifier \"{}\"", name),
            UcmAction::Comment(c) => format!("# {}", c),
        }
    }

    /// Save device configuration
    pub fn save_device(&self, device: &UcmDevice) -> Result<()> {
        let content = self.generate_device_config(device);
        let path = self.config_dir.join(format!("{}.conf", device.name));
        fs::write(path, content)?;
        Ok(())
    }

    /// Get configuration by name
    pub fn get_config(&self, name: &str) -> Option<&UcmConfig> {
        self.configs.get(name)
    }

    /// List all configurations
    pub fn list_configs(&self) -> Vec<&String> {
        self.configs.keys().collect()
    }
}

/// Predefined UCM configurations for common hardware
pub mod presets {
    use super::*;

    /// Generate UCM for a simple stereo codec
    pub fn stereo_codec(name: &str, card: &str) -> UcmDevice {
        UcmDevice {
            name: name.to_string(),
            comment: format!("{} stereo device", name),
            playback_priority: 100,
            capture_priority: 100,
            playback_pcm: format!("hw:{},0", card),
            capture_pcm: format!("hw:{},0", card),
            playback_channels: 2,
            capture_channels: 2,
            controls: vec![
                UcmControl {
                    name: "Master Playback Volume".to_string(),
                    comment: "Master playback volume".to_string(),
                    control_type: ControlType::Volume,
                    device: card.to_string(),
                    index: 0,
                    min: 0,
                    max: 64,
                    step: 1,
                    enum_values: vec![],
                },
                UcmControl {
                    name: "Master Playback Switch".to_string(),
                    comment: "Master playback switch".to_string(),
                    control_type: ControlType::Switch,
                    device: card.to_string(),
                    index: 0,
                    min: 0,
                    max: 1,
                    step: 0,
                    enum_values: vec![],
                },
                UcmControl {
                    name: "Capture Volume".to_string(),
                    comment: "Capture volume".to_string(),
                    control_type: ControlType::Volume,
                    device: card.to_string(),
                    index: 0,
                    min: 0,
                    max: 31,
                    step: 1,
                    enum_values: vec![],
                },
                UcmControl {
                    name: "Capture Switch".to_string(),
                    comment: "Capture switch".to_string(),
                    control_type: ControlType::Switch,
                    device: card.to_string(),
                    index: 0,
                    min: 0,
                    max: 1,
                    step: 0,
                    enum_values: vec![],
                },
            ],
            modifiers: vec![],
            enable_sequence: vec![
                UcmAction::Cset { name: "Master Playback Switch".to_string(), value: "1".to_string() },
                UcmAction::Cset { name: "Capture Switch".to_string(), value: "1".to_string() },
            ],
            disable_sequence: vec![
                UcmAction::Cset { name: "Master Playback Switch".to_string(), value: "0".to_string() },
            ],
            value: HashMap::new(),
        }
    }

    /// Generate UCM for HDMI/DP audio
    pub fn hdmi_audio(name: &str, card: &str, device: u32) -> UcmDevice {
        UcmDevice {
            name: name.to_string(),
            comment: format!("{} HDMI/DP audio", name),
            playback_priority: 200,
            capture_priority: 0,
            playback_pcm: format!("hw:{},{}", card, device),
            capture_pcm: "".to_string(),
            playback_channels: 8,
            capture_channels: 0,
            controls: vec![
                UcmControl {
                    name: "IEC958 Playback Con Mask".to_string(),
                    comment: "IEC958 consumer mask".to_string(),
                    control_type: ControlType::IEC958,
                    device: card.to_string(),
                    index: device,
                    min: 0,
                    max: 0,
                    step: 0,
                    enum_values: vec![],
                },
                UcmControl {
                    name: "IEC958 Playback Pro Mask".to_string(),
                    comment: "IEC958 professional mask".to_string(),
                    control_type: ControlType::IEC958,
                    device: card.to_string(),
                    index: device,
                    min: 0,
                    max: 0,
                    step: 0,
                    enum_values: vec![],
                },
                UcmControl {
                    name: "IEC958 Playback Default".to_string(),
                    comment: "IEC958 default".to_string(),
                    control_type: ControlType::IEC958,
                    device: card.to_string(),
                    index: device,
                    min: 0,
                    max: 0,
                    step: 0,
                    enum_values: vec![],
                },
                UcmControl {
                    name: "IEC958 Playback Switch".to_string(),
                    comment: "IEC958 switch".to_string(),
                    control_type: ControlType::Switch,
                    device: card.to_string(),
                    index: device,
                    min: 0,
                    max: 1,
                    step: 0,
                    enum_values: vec![],
                },
            ],
            modifiers: vec![],
            enable_sequence: vec![
                UcmAction::Cset { name: "IEC958 Playback Switch".to_string(), value: "1".to_string() },
            ],
            disable_sequence: vec![
                UcmAction::Cset { name: "IEC958 Playback Switch".to_string(), value: "0".to_string() },
            ],
            value: HashMap::new(),
        }
    }

    /// Generate UCM for USB audio device
    pub fn usb_audio(name: &str, card: &str) -> UcmDevice {
        UcmDevice {
            name: name.to_string(),
            comment: format!("{} USB audio", name),
            playback_priority: 150,
            capture_priority: 150,
            playback_pcm: format!("hw:{},0", card),
            capture_pcm: format!("hw:{},0", card),
            playback_channels: 2,
            capture_channels: 2,
            controls: vec![
                UcmControl {
                    name: "Playback Volume".to_string(),
                    comment: "Playback volume".to_string(),
                    control_type: ControlType::Volume,
                    device: card.to_string(),
                    index: 0,
                    min: 0,
                    max: 127,
                    step: 1,
                    enum_values: vec![],
                },
                UcmControl {
                    name: "Capture Volume".to_string(),
                    comment: "Capture volume".to_string(),
                    control_type: ControlType::Volume,
                    device: card.to_string(),
                    index: 0,
                    min: 0,
                    max: 127,
                    step: 1,
                    enum_values: vec![],
                },
            ],
            modifiers: vec![],
            enable_sequence: vec![],
            disable_sequence: vec![],
            value: HashMap::new(),
        }
    }

    /// Generate UCM for Bluetooth headset
    pub fn bluetooth_headset(name: &str, card: &str) -> UcmDevice {
        UcmDevice {
            name: name.to_string(),
            comment: format!("{} Bluetooth headset", name),
            playback_priority: 100,
            capture_priority: 100,
            playback_pcm: format!("hw:{},0", card),
            capture_pcm: format!("hw:{},0", card),
            playback_channels: 1,
            capture_channels: 1,
            controls: vec![
                UcmControl {
                    name: "Headset Playback Volume".to_string(),
                    comment: "Headset playback volume".to_string(),
                    control_type: ControlType::Volume,
                    device: card.to_string(),
                    index: 0,
                    min: 0,
                    max: 15,
                    step: 1,
                    enum_values: vec![],
                },
                UcmControl {
                    name: "Headset Capture Volume".to_string(),
                    comment: "Headset capture volume".to_string(),
                    control_type: ControlType::Volume,
                    device: card.to_string(),
                    index: 0,
                    min: 0,
                    max: 15,
                    step: 1,
                    enum_values: vec![],
                },
            ],
            modifiers: vec!["Headset".to_string(), "A2DP".to_string()],
            enable_sequence: vec![],
            disable_sequence: vec![],
            value: HashMap::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_ucm_device_generation() {
        let device = presets::stereo_codec("test", "0");
        let manager = UcmManager::new(tempdir().unwrap().path()).unwrap();
        let config = manager.generate_device_config(&device);
        assert!(config.contains("SectionDevice"));
        assert!(config.contains("Master Playback Volume"));
    }

    #[test]
    fn test_presets() {
        let hdmi = presets::hdmi_audio("hdmi", "0", 3);
        assert_eq!(hdmi.playback_channels, 8);

        let usb = presets::usb_audio("usb", "1");
        assert_eq!(usb.playback_priority, 150);

        let bt = presets::bluetooth_headset("bt", "2");
        assert!(bt.modifiers.contains(&"A2DP".to_string()));
    }
}