//! Configuration management for PipeWire and WirePlumber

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

    #[error("Missing required field: {0}")]
    MissingField(String),
}

/// PipeWire main configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipeWireConfig {
    #[serde(default = "default_context")]
    pub context: ContextConfig,

    #[serde(default)]
    pub modules: Vec<ModuleConfig>,

    #[serde(default)]
    pub properties: HashMap<String, String>,
}

fn default_context() -> ContextConfig {
    ContextConfig::default()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContextConfig {
    #[serde(default = "default_clock_properties")]
    pub clock: ClockProperties,

    #[serde(default)]
    pub modules: Vec<ModuleConfig>,

    #[serde(default)]
    pub properties: HashMap<String, String>,
}

fn default_clock_properties() -> ClockProperties {
    ClockProperties::default()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClockProperties {
    #[serde(default = "default_clock_allowed_rates")]
    pub allowed_rates: Vec<u32>,

    #[serde(default = "default_clock_rate")]
    pub rate: u32,

    #[serde(default = "default_clock_quantum")]
    pub quantum: u32,

    #[serde(default = "default_clock_min_quantum")]
    pub min_quantum: u32,

    #[serde(default = "default_clock_max_quantum")]
    pub max_quantum: u32,
}

impl Default for ClockProperties {
    fn default() -> Self {
        Self {
            allowed_rates: vec![48000, 44100, 96000, 192000],
            rate: 48000,
            quantum: 1024,
            min_quantum: 32,
            max_quantum: 8192,
        }
    }
}

fn default_clock_allowed_rates() -> Vec<u32> {
    vec![48000, 44100, 96000, 192000]
}
fn default_clock_rate() -> u32 { 48000 }
fn default_clock_quantum() -> u32 { 1024 }
fn default_clock_min_quantum() -> u32 { 32 }
fn default_clock_max_quantum() -> u32 { 8192 }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuleConfig {
    pub name: String,
    #[serde(default)]
    pub args: HashMap<String, String>,
    #[serde(default)]
    pub flags: ModuleFlags,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModuleFlags {
    #[serde(default)]
    pub ifexists: bool,
    #[serde(default)]
    pub noinject: bool,
}

/// WirePlumber configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WirePlumberConfig {
    #[serde(default)]
    pub components: Vec<ComponentConfig>,

    #[serde(default)]
    pub properties: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComponentConfig {
    pub name: String,
    #[serde(default)]
    pub args: HashMap<String, String>,
}

impl PipeWireConfig {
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

    /// Generate default PipeWire configuration
    pub fn default_config() -> Self {
        Self {
            context: ContextConfig {
                clock: ClockProperties::default(),
                modules: vec![
                    ModuleConfig {
                        name: "libpipewire-module-alsa".to_string(),
                        args: HashMap::new(),
                        flags: ModuleFlags::default(),
                    },
                    ModuleConfig {
                        name: "libpipewire-module-pulse".to_string(),
                        args: HashMap::new(),
                        flags: ModuleFlags::default(),
                    },
                    ModuleConfig {
                        name: "libpipewire-module-jack".to_string(),
                        args: HashMap::new(),
                        flags: ModuleFlags::default(),
                    },
                    ModuleConfig {
                        name: "libpipewire-module-metadata".to_string(),
                        args: HashMap::new(),
                        flags: ModuleFlags::default(),
                    },
                    ModuleConfig {
                        name: "libpipewire-module-device-reserve".to_string(),
                        args: HashMap::new(),
                        flags: ModuleFlags::default(),
                    },
                ],
                properties: HashMap::from([
                    ("pipewire.min.req".to_string(), "1024/48000".to_string()),
                    ("pipewire.default.req".to_string(), "1024/48000".to_string()),
                    ("pipewire.max.req".to_string(), "8192/48000".to_string()),
                ]),
            },
            modules: vec![],
            properties: HashMap::new(),
        }
    }

    /// Generate WirePlumber configuration
    pub fn wireplumber_config() -> WirePlumberConfig {
        WirePlumberConfig {
            components: vec![
                ComponentConfig {
                    name: "wireplumber.component".to_string(),
                    args: HashMap::from([
                        ("rules".to_string(), "main".to_string()),
                        ("config".to_string(), "wireplumber.conf".to_string()),
                    ]),
                },
                ComponentConfig {
                    name: "wireplumber.module".to_string(),
                    args: HashMap::from([
                        ("name".to_string(), "module-rt".to_string()),
                    ]),
                },
                ComponentConfig {
                    name: "wireplumber.module".to_string(),
                    args: HashMap::from([
                        ("name".to_string(), "module-bluetooth".to_string()),
                    ]),
                },
                ComponentConfig {
                    name: "wireplumber.module".to_string(),
                    args: HashMap::from([
                        ("name".to_string(), "module-mixer".to_string()),
                    ]),
                },
            ],
            properties: HashMap::from([
                ("wireplumber.debug".to_string(), "false".to_string()),
            ]),
        }
    }
}

impl Default for PipeWireConfig {
    fn default() -> Self {
        Self::default_config()
    }
}

/// Configuration manager for runtime config updates
pub struct ConfigManager {
    pipewire_config: PipeWireConfig,
    wireplumber_config: WirePlumberConfig,
    config_dir: PathBuf,
}

impl ConfigManager {
    pub fn new<P: AsRef<Path>>(config_dir: P) -> Result<Self, ConfigError> {
        let config_dir = config_dir.as_ref().to_path_buf();
        std::fs::create_dir_all(&config_dir)?;

        let pipewire_config = PipeWireConfig::default_config();
        let wireplumber_config = PipeWireConfig::wireplumber_config();

        Ok(Self {
            pipewire_config,
            wireplumber_config,
            config_dir,
        })
    }

    pub fn pipewire_config(&self) -> &PipeWireConfig {
        &self.pipewire_config
    }

    pub fn wireplumber_config(&self) -> &WirePlumberConfig {
        &self.wireplumber_config
    }

    pub fn save_all(&self) -> Result<(), ConfigError> {
        self.pipewire_config.save(self.config_dir.join("pipewire.conf"))?;
        self.wireplumber_config.save(self.config_dir.join("wireplumber.conf"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_default_config() {
        let config = PipeWireConfig::default_config();
        assert_eq!(config.context.clock.rate, 48000);
        assert_eq!(config.context.clock.quantum, 1024);
        assert!(!config.context.modules.is_empty());
    }

    #[test]
    fn test_config_save_load() {
        let dir = tempdir().unwrap();
        let config = PipeWireConfig::default_config();
        config.save(dir.path().join("pipewire.conf")).unwrap();

        let loaded = PipeWireConfig::load(dir.path().join("pipewire.conf")).unwrap();
        assert_eq!(config.context.clock.rate, loaded.context.clock.rate);
    }
}