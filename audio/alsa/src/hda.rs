//! HDA (High Definition Audio) codec support

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::error::{Error, Result};

/// HDA codec information
#[derive(Debug, Clone)]
pub struct HdaCodec {
    pub address: u32,
    pub vendor_id: u32,
    pub device_id: u32,
    pub revision_id: u32,
    pub subsystem_id: u32,
    pub nodes: Vec<HdaNode>,
}

/// HDA widget node
#[derive(Debug, Clone)]
pub struct HdaNode {
    pub nid: u32,
    pub widget_type: WidgetType,
    pub name: String,
    pub capabilities: NodeCapabilities,
    pub connections: Vec<u32>,
    pub pin_cap: Option<PinCapabilities>,
    pub amp_caps: Option<AmpCapabilities>,
    pub config_default: u32,
}

/// Widget types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetType {
    AudioOutput = 0,
    AudioInput = 1,
    AudioMixer = 2,
    AudioSelector = 3,
    PinComplex = 4,
    PowerWidget = 5,
    VolumeKnob = 6,
    BeepGenerator = 7,
    VendorDefined = 15,
}

/// Node capabilities
#[derive(Debug, Clone)]
pub struct NodeCapabilities {
    pub stereo: bool,
    pub digital: bool,
    pub conn_list: bool,
    pub unsol: bool,
    pub proc_widget: bool,
    pub stripe: bool,
    pub format_override: bool,
    pub amp_param_override: bool,
    pub out_amp_present: bool,
    pub in_amp_present: bool,
    pub num_channels: u8,
}

/// Pin capabilities
#[derive(Debug, Clone)]
pub struct PinCapabilities {
    pub impedance_sense: bool,
    pub trigger_required: bool,
    pub presence_detect: bool,
    pub headphone_drive: bool,
    pub output_cap: bool,
    pub input_cap: bool,
    pub balanced_io: bool,
    pub hdmi: bool,
    pub vref_caps: u8,
    pub eapd_cap: bool,
    pub dp: bool,
    pub hbr_cap: bool,
}

/// Amplifier capabilities
#[derive(Debug, Clone)]
pub struct AmpCapabilities {
    pub offset: u8,
    pub num_steps: u8,
    pub step_size: u8,
    pub mute: bool,
}

/// HDA verb commands
pub mod verbs {
    pub const GET_PARAMETER: u32 = 0xF00;
    pub const GET_CONNECTION_LIST: u32 = 0xF01;
    pub const GET_CONNECTION_SELECT: u32 = 0xF02;
    pub const SET_CONNECTION_SELECT: u32 = 0x701;
    pub const GET_AMP_GAIN_MUTE: u32 = 0xB00;
    pub const SET_AMP_GAIN_MUTE: u32 = 0x300;
    pub const GET_CONVERTER_FORMAT: u32 = 0xA00;
    pub const SET_CONVERTER_FORMAT: u32 = 0x200;
    pub const GET_PIN_WIDGET_CONTROL: u32 = 0xF07;
    pub const SET_PIN_WIDGET_CONTROL: u32 = 0x707;
    pub const GET_UNSOLICITED_RESPONSE: u32 = 0xF08;
    pub const SET_UNSOLICITED_RESPONSE: u32 = 0x708;
    pub const GET_PIN_SENSE: u32 = 0xF09;
    pub const SET_PIN_SENSE: u32 = 0x709;
    pub const GET_BEEP_CONTROL: u32 = 0xF0A;
    pub const SET_BEEP_CONTROL: u32 = 0x70A;
    pub const GET_EAPD_BTL_ENABLE: u32 = 0xF0C;
    pub const SET_EAPD_BTL_ENABLE: u32 = 0x70C;
    pub const GET_DIGITAL_CONVERTER: u32 = 0xF0D;
    pub const SET_DIGITAL_CONVERTER: u32 = 0x70D.
    pub const GET_POWER_STATE: u32 = 0xF05;
    pub const SET_POWER_STATE: u32 = 0x705.
    pub const GET_CONVERTER_STREAM_CHANNEL: u32 = 0xF06.
    pub const SET_CONVERTER_STREAM_CHANNEL: u32 = 0x706.
}

/// HDA controller for reading codec information
pub struct HdaController {
    codecs: HashMap<u32, HdaCodec>,
    sysfs_path: String,
}

impl HdaController {
    /// Create new HDA controller
    pub fn new() -> Result<Self> {
        let sysfs_path = "/sys/class/sound".to_string();
        let mut controller = Self {
            codecs: HashMap::new(),
            sysfs_path,
        };
        controller.scan_codecs()?;
        Ok(controller)
    }

    /// Scan for HDA codecs
    fn scan_codecs(&mut self) -> Result<()> {
        let entries = fs::read_dir(&self.sysfs_path)?;
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name();
            let name_str = name.to_string_lossy();

            if name_str.starts_with("card") {
                let card_path = entry.path();
                self.scan_card_codecs(&card_path)?;
            }
        }
        Ok(())
    }

    /// Scan codecs for a specific card
    fn scan_card_codecs(&mut self, card_path: &Path) -> Result<()> {
        let codec_dir = card_path.join("codec#*");
        for entry in glob::glob(&codec_dir.to_string_lossy()).unwrap_or_else(|_| glob::glob("").unwrap()) {
            let entry = entry?;
            if let Ok(codec) = self.parse_codec(&entry) {
                self.codecs.insert(codec.address, codec);
            }
        }
        Ok(())
    }

    /// Parse codec information from sysfs
    fn parse_codec(&self, path: &Path) -> Result<HdaCodec> {
        let content = fs::read_to_string(path)?;
        let lines: Vec<&str> = content.lines().collect();

        let mut codec = HdaCodec {
            address: 0,
            vendor_id: 0,
            device_id: 0,
            revision_id: 0,
            subsystem_id: 0,
            nodes: Vec::new(),
        };

        let mut current_node: Option<HdaNode> = None;

        for line in lines {
            let line = line.trim();
            if line.starts_with("Codec:") {
                // Parse: Codec: Realtek ALC256
                // Or: Codec: Address: 0
                // We'll parse the detailed info from the file
            } else if line.starts_with("Address:") {
                codec.address = line.split(':').nth(1).unwrap_or("0").trim().parse().unwrap_or(0);
            } else if line.starts_with("Vendor Id:") {
                codec.vendor_id = u32::from_str_radix(
                    line.split(':').nth(1).unwrap_or("0x0").trim().trim_start_matches("0x"),
                    16
                ).unwrap_or(0);
            } else if line.starts_with("Device Id:") {
                codec.device_id = u32::from_str_radix(
                    line.split(':').nth(1).unwrap_or("0x0").trim().trim_start_matches("0x"),
                    16
                ).unwrap_or(0);
            } else if line.starts_with("Revision Id:") {
                codec.revision_id = u32::from_str_radix(
                    line.split(':').nth(1).unwrap_or("0x0").trim().trim_start_matches("0x"),
                    16
                ).unwrap_or(0);
            } else if line.starts_with("Subsystem Id:") {
                codec.subsystem_id = u32::from_str_radix(
                    line.split(':').nth(1).unwrap_or("0x0").trim().trim_start_matches("0x"),
                    16
                ).unwrap_or(0);
            } else if line.starts_with("Node ") || line.starts_with("Widget ") {
                // Save previous node
                if let Some(node) = current_node.take() {
                    codec.nodes.push(node);
                }
                // Parse node header
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 3 {
                    let nid = parts[1].trim_end_matches(':').parse().unwrap_or(0);
                    let widget_type = match parts[2] {
                        "AudioOutput" => WidgetType::AudioOutput,
                        "AudioInput" => WidgetType::AudioInput,
                        "AudioMixer" => WidgetType::AudioMixer,
                        "AudioSelector" => WidgetType::AudioSelector,
                        "PinComplex" => WidgetType::PinComplex,
                        "PowerWidget" => WidgetType::PowerWidget,
                        "VolumeKnob" => WidgetType::VolumeKnob,
                        "BeepGenerator" => WidgetType::BeepGenerator,
                        _ => WidgetType::VendorDefined,
                    };
                    current_node = Some(HdaNode {
                        nid,
                        widget_type,
                        name: parts[2].to_string(),
                        capabilities: NodeCapabilities::default(),
                        connections: Vec::new(),
                        pin_cap: None,
                        amp_caps: None,
                        config_default: 0,
                    });
                }
            } else if let Some(ref mut node) = current_node {
                if line.starts_with("Caps:") {
                    node.capabilities = self.parse_caps(line)?;
                } else if line.starts_with("Connections:") {
                    let conn_str = line.split(':').nth(1).unwrap_or("");
                    node.connections = conn_str.split_whitespace()
                        .filter_map(|s| s.parse().ok())
                        .collect();
                } else if line.starts_with("Pin Cap:") {
                    node.pin_cap = Some(self.parse_pin_cap(line)?);
                } else if line.starts_with("Amp Caps:") {
                    node.amp_caps = Some(self.parse_amp_cap(line)?);
                } else if line.starts_with("Config Default:") {
                    node.config_default = u32::from_str_radix(
                        line.split(':').nth(1).unwrap_or("0x0").trim().trim_start_matches("0x"),
                        16
                    ).unwrap_or(0);
                }
            }
        }

        // Save last node
        if let Some(node) = current_node {
            codec.nodes.push(node);
        }

        Ok(codec)
    }

    fn parse_caps(&self, line: &str) -> Result<NodeCapabilities> {
        let caps_str = line.split(':').nth(1).unwrap_or("").trim();
        // Parse capabilities bitfield
        let caps = u32::from_str_radix(caps_str.trim_start_matches("0x"), 16).unwrap_or(0);

        Ok(NodeCapabilities {
            stereo: caps & 0x1 != 0,
            digital: caps & 0x2 != 0,
            conn_list: caps & 0x4 != 0,
            unsol: caps & 0x8 != 0,
            proc_widget: caps & 0x10 != 0,
            stripe: caps & 0x20 != 0,
            format_override: caps & 0x40 != 0,
            amp_param_override: caps & 0x80 != 0,
            out_amp_present: caps & 0x100 != 0,
            in_amp_present: caps & 0x200 != 0,
            num_channels: ((caps >> 10) & 0xF) as u8,
        })
    }

    fn parse_pin_cap(&self, line: &str) -> Result<PinCapabilities> {
        let caps_str = line.split(':').nth(1).unwrap_or("").trim();
        let caps = u32::from_str_radix(caps_str.trim_start_matches("0x"), 16).unwrap_or(0);

        Ok(PinCapabilities {
            impedance_sense: caps & 0x1 != 0,
            trigger_required: caps & 0x2 != 0,
            presence_detect: caps & 0x4 != 0,
            headphone_drive: caps & 0x8 != 0,
            output_cap: caps & 0x10 != 0,
            input_cap: caps & 0x20 != 0,
            balanced_io: caps & 0x40 != 0,
            hdmi: caps & 0x80 != 0,
            vref_caps: ((caps >> 8) & 0xFF) as u8,
            eapd_cap: caps & 0x10000 != 0,
            dp: caps & 0x20000 != 0,
            hbr_cap: caps & 0x40000 != 0,
        })
    }

    fn parse_amp_cap(&self, line: &str) -> Result<AmpCapabilities> {
        let caps_str = line.split(':').nth(1).unwrap_or("").trim();
        let caps = u32::from_str_radix(caps_str.trim_start_matches("0x"), 16).unwrap_or(0);

        Ok(AmpCapabilities {
            offset: (caps & 0x7F) as u8,
            num_steps: ((caps >> 8) & 0x7F) as u8,
            step_size: ((caps >> 16) & 0x7F) as u8,
            mute: caps & 0x80000000 != 0,
        })
    }

    /// Get all codecs
    pub fn codecs(&self) -> &HashMap<u32, HdaCodec> {
        &self.codecs
    }

    /// Get codec by address
    pub fn codec(&self, address: u32) -> Option<&HdaCodec> {
        self.codecs.get(&address)
    }

    /// Find codec by vendor/device ID
    pub fn find_codec(&self, vendor_id: u32, device_id: u32) -> Option<&HdaCodec> {
        self.codecs.values().find(|c| c.vendor_id == vendor_id && c.device_id == device_id)
    }

    /// Get all output pins
    pub fn output_pins(&self) -> Vec<(&u32, &HdaNode)> {
        self.codecs.values()
            .flat_map(|c| &c.nodes)
            .filter(|n| n.widget_type == WidgetType::PinComplex)
            .filter(|n| n.pin_cap.as_ref().map(|p| p.output_cap).unwrap_or(false))
            .map(|n| (&n.nid, n))
            .collect()
    }

    /// Get all input pins
    pub fn input_pins(&self) -> Vec<(&u32, &HdaNode)> {
        self.codecs.values()
            .flat_map(|c| &c.nodes)
            .filter(|n| n.widget_type == WidgetType::PinComplex)
            .filter(|n| n.pin_cap.as_ref().map(|p| p.input_cap).unwrap_or(false))
            .map(|n| (&n.nid, n))
            .collect()
    }

    /// Get audio outputs (DACs)
    pub fn audio_outputs(&self) -> Vec<(&u32, &HdaNode)> {
        self.codecs.values()
            .flat_map(|c| &c.nodes)
            .filter(|n| n.widget_type == WidgetType::AudioOutput)
            .map(|n| (&n.nid, n))
            .collect()
    }

    /// Get audio inputs (ADCs)
    pub fn audio_inputs(&self) -> Vec<(&u32, &HdaNode)> {
        self.codecs.values()
            .flat_map(|c| &c.nodes)
            .filter(|n| n.widget_type == WidgetType::AudioInput)
            .map(|n| (&n.nid, n))
            .collect()
    }

    /// Print codec tree
    pub fn print_codec_tree(&self) {
        for (addr, codec) in &self.codecs {
            println!("Codec 0x{:02x}: {:08x}:{:08x} (rev {:08x})",
                addr, codec.vendor_id, codec.device_id, codec.revision_id);
            for node in &codec.nodes {
                println!("  Node 0x{:02x}: {} ({:?})", node.nid, node.name, node.widget_type);
                if let Some(pin) = &node.pin_cap {
                    println!("    Pin: out={} in={} hp={} vref={:02x}",
                        pin.output_cap, pin.input_cap, pin.headphone_drive, pin.vref_caps);
                }
            }
        }
    }
}

impl Default for NodeCapabilities {
    fn default() -> Self {
        Self {
            stereo: false,
            digital: false,
            conn_list: false,
            unsol: false,
            proc_widget: false,
            stripe: false,
            format_override: false,
            amp_param_override: false,
            out_amp_present: false,
            in_amp_present: false,
            num_channels: 0,
        }
    }
}

/// HDA verb sender for runtime control
pub struct HdaVerbSender {
    card: i32,
}

impl HdaVerbSender {
    /// Create verb sender for a card
    pub fn new(card: i32) -> Self {
        Self { card }
    }

    /// Send a verb to a codec
    pub fn send_verb(&self, nid: u32, verb: u32, param: u32) -> Result<u32> {
        let path = format!("/sys/class/sound/hwC{}D{}/user_pin_configs", self.card, nid);
        // This would require writing to the HDA verb interface
        // Implementation depends on kernel support
        Err(Error::Hda("HDA verb sending not implemented".to_string()))
    }

    /// Get parameter
    pub fn get_parameter(&self, nid: u32, param: u32) -> Result<u32> {
        self.send_verb(nid, verbs::GET_PARAMETER, param)
    }

    /// Set amplifier gain/mute
    pub fn set_amp_gain_mute(&self, nid: u32, index: u32, direction: u32, mute: bool, gain: u32) -> Result<()> {
        let mut param = (index & 0xF) << 24 | (direction & 0x1) << 23;
        if mute {
            param |= 1 << 22;
        }
        param |= gain & 0xFF;
        self.send_verb(nid, verbs::SET_AMP_GAIN_MUTE, param)?;
        Ok(())
    }

    /// Set pin widget control
    pub fn set_pin_widget_control(&self, nid: u32, control: u32) -> Result<()> {
        self.send_verb(nid, verbs::SET_PIN_WIDGET_CONTROL, control)?;
        Ok(())
    }

    /// Set power state
    pub fn set_power_state(&self, nid: u32, state: u32) -> Result<()> {
        self.send_verb(nid, verbs::SET_POWER_STATE, state)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_widget_type() {
        assert_eq!(WidgetType::AudioOutput as u32, 0);
        assert_eq!(WidgetType::PinComplex as u32, 4);
    }

    #[test]
    fn test_node_capabilities_default() {
        let caps = NodeCapabilities::default();
        assert!(!caps.stereo);
        assert_eq!(caps.num_channels, 0);
    }
}