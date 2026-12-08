//! ALSA configuration management

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum ConfigError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("TOML parse error: {0}")]
    TomlParse(#[from] toml::de::Error),

    #[error("TOML serialize error: {0}")]
    TomlSerialize(#[from] toml::ser::Error),
}

/// ALSA library configuration (asound.conf)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlsaConfig {
    #[serde(default)]
    pub pcm: HashMap<String, PcmConfig>,

    #[serde(default)]
    pub ctl: HashMap<String, CtlConfig>,

    #[serde(default)]
    pub hooks: Vec<HookConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PcmConfig {
    #[serde(rename = "type")]
    pub pcm_type: String,

    #[serde(default)]
    pub slave: Option<SlaveConfig>,

    #[serde(default)]
    pub bindings: Option<BindingsConfig>,

    #[serde(default)]
    pub properties: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlaveConfig {
    pub pcm: String,
    #[serde(default)]
    pub rate: Option<u32>,
    #[serde(default)]
    pub channels: Option<u32>,
    #[serde(default)]
    pub format: Option<String>,
    #[serde(default)]
    pub period_size: Option<u32>,
    #[serde(default)]
    pub buffer_size: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BindingsConfig {
    #[serde(default)]
    pub channels: u32,
    #[serde(default)]
    pub map: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CtlConfig {
    #[serde(rename = "type")]
    pub ctl_type: String,

    #[serde(default)]
    pub properties: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HookConfig {
    pub name: String,
    pub library: String,
    #[serde(default)]
    pub properties: HashMap<String, String>,
}

impl AlsaConfig {
    /// Load configuration from file
    pub fn load<P: AsRef<Path>>(path: P) -> Result<Self, ConfigError> {
        let content = std::fs::read_to_string(path)?;
        Ok(toml::from_str(&content)?)
    }

    /// Save configuration to file
    pub fn save<P: AsRef<Path>>(&self, path: P) -> Result<(), ConfigError> {
        let content = toml::to_string_pretty(self)?;
        std::fs::write(path, content)?;
        Ok(())
    }

    /// Generate default ALSA configuration for PipeWire
    pub fn default_pipewire() -> Self {
        let mut pcm = HashMap::new();

        // Default PCM - routes to PipeWire
        pcm.insert("default".to_string(), PcmConfig {
            pcm_type: "pipewire".to_string(),
            slave: None,
            bindings: None,
            properties: HashMap::new(),
        });

        // Direct hardware access
        pcm.insert("hw".to_string(), PcmConfig {
            pcm_type: "hw".to_string(),
            slave: None,
            bindings: None,
            properties: HashMap::new(),
        });

        // Plughw for format conversion
        pcm.insert("plughw".to_string(), PcmConfig {
            pcm_type: "plug".to_string(),
            slave: Some(SlaveConfig {
                pcm: "hw".to_string(),
                rate: None,
                channels: None,
                format: None,
                period_size: None,
                buffer_size: None,
            }),
            bindings: None,
            properties: HashMap::new(),
        });

        // Dmix for software mixing
        pcm.insert("dmix".to_string(), PcmConfig {
            pcm_type: "dmix".to_string(),
            slave: Some(SlaveConfig {
                pcm: "hw".to_string(),
                rate: Some(48000),
                channels: Some(2),
                format: Some("S16_LE".to_string()),
                period_size: Some(1024),
                buffer_size: Some(4096),
            }),
            bindings: None,
            properties: HashMap::new(),
        });

        // Dsnoop for capture mixing
        pcm.insert("dsnoop".to_string(), PcmConfig {
            pcm_type: "dsnoop".to_string(),
            slave: Some(SlaveConfig {
                pcm: "hw".to_string(),
                rate: Some(48000),
                channels: Some(2),
                format: Some("S16_LE".to_string()),
                period_size: Some(1024),
                buffer_size: Some(4096),
            }),
            bindings: None,
            properties: HashMap::new(),
        });

        // Asym for asymmetric playback/capture
        pcm.insert("asym".to_string(), PcmConfig {
            pcm_type: "asym".to_string(),
            slave: None,
            bindings: None,
            properties: HashMap::from([
                ("playback.pcm".to_string(), "dmix".to_string()),
                ("capture.pcm".to_string(), "dsnoop".to_string()),
            ]),
        });

        // PulseAudio compatibility
        pcm.insert("pulse".to_string(), PcmConfig {
            pcm_type: "pulse".to_string(),
            slave: None,
            bindings: None,
            properties: HashMap::new(),
        });

        // JACK compatibility
        pcm.insert("jack".to_string(), PcmConfig {
            pcm_type: "jack".to_string(),
            slave: None,
            bindings: None,
            properties: HashMap::new(),
        });

        Self {
            pcm,
            ctl: HashMap::new(),
            hooks: vec![
                HookConfig {
                    name: "pipewire".to_string(),
                    library: "libpipewire-module-alsa".to_string(),
                    properties: HashMap::new(),
                },
            ],
        }
    }
}

impl Default for AlsaConfig {
    fn default() -> Self {
        Self::default_pipewire()
    }
}

/// Configuration manager
pub struct ConfigManager {
    config: AlsaConfig,
    config_dir: PathBuf,
}

impl ConfigManager {
    pub fn new<P: AsRef<Path>>(config_dir: P) -> Result<Self, ConfigError> {
        let config_dir = config_dir.as_ref().to_path_buf();
        std::fs::create_dir_all(&config_dir)?;

        let config = AlsaConfig::default_pipewire();

        Ok(Self {
            config,
            config_dir,
        })
    }

    pub fn config(&self) -> &AlsaConfig {
        &self.config
    }

    pub fn config_mut(&mut self) -> &mut AlsaConfig {
        &mut self.config
    }

    pub fn save(&self) -> Result<(), ConfigError> {
        self.config.save(self.config_dir.join("asound.conf"))?;
        Ok(())
    }

    /// Generate asound.conf content
    pub fn generate_asound_conf(&self) -> String {
        let mut out = String::new();
        out.push_str("# RustOS ALSA Configuration\n");
        out.push_str("# Generated for PipeWire integration\n\n");

        for (name, pcm) in &self.config.pcm {
            out.push_str(&format!("pcm.{} {{\n", name));
            out.push_str(&format!("    type {}\n", pcm.pcm_type));

            if let Some(slave) = &pcm.slave {
                out.push_str("    slave {\n");
                out.push_str(&format!("        pcm \"{}\"\n", slave.pcm));
                if let Some(rate) = slave.rate {
                    out.push_str(&format!("        rate {}\n", rate));
                }
                if let Some(channels) = slave.channels {
                    out.push_str(&format!("        channels {}\n", channels));
                }
                if let Some(format) = &slave.format {
                    out.push_str(&format!("        format {}\n", format));
                }
                if let Some(period) = slave.period_size {
                    out.push_str(&format!("        period_size {}\n", period));
                }
                if let Some(buffer) = slave.buffer_size {
                    out.push_str(&format!("        buffer_size {}\n", buffer));
                }
                out.push_str("    }\n");
            }

            if let Some(bindings) = &pcm.bindings {
                out.push_str("    bindings {\n");
                out.push_str(&format!("        channels {}\n", bindings.channels));
                if !bindings.map.is_empty() {
                    out.push_str("        map [ ");
                    for (i, ch) in bindings.map.iter().enumerate() {
                        out.push_str(&ch.to_string());
                        if i < bindings.map.len() - 1 {
                            out.push_str(" ");
                        }
                    }
                    out.push_str(" ]\n");
                }
                out.push_str("    }\n");
            }

            for (k, v) in &pcm.properties {
                out.push_str(&format!("    {} \"{}\"\n", k, v));
            }

            out.push_str("}\n\n");
        }

        for (name, ctl) in &self.config.ctl {
            out.push_str(&format!("ctl.{} {{\n", name));
            out.push_str(&format!("    type {}\n", ctl.ctl_type));
            for (k, v) in &ctl.properties {
                out.push_str(&format!("    {} \"{}\"\n", k, v));
            }
            out.push_str("}\n\n");
        }

        for hook in &self.config.hooks {
            out.push_str(&format!("hook \"{}\" {{\n", hook.name));
            out.push_str(&format!("    library \"{}\"\n", hook.library));
            for (k, v) in &hook.properties {
                out.push_str(&format!("    {} \"{}\"\n", k, v));
            }
            out.push_str("}\n\n");
        }

        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_default_config() {
        let config = AlsaConfig::default_pipewire();
        assert!(config.pcm.contains_key("default"));
        assert!(config.pcm.contains_key("dmix"));
        assert!(config.pcm.contains_key("pulse"));
    }

    #[test]
    fn test_generate_asound_conf() {
        let dir = tempdir().unwrap();
        let mgr = ConfigManager::new(dir.path()).unwrap();
        let content = mgr.generate_asound_conf();
        assert!(content.contains("pcm.default"));
        assert!(content.contains("type pipewire"));
    }
}