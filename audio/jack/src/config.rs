//! JACK configuration management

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

/// JACK server configuration (jackd.conf)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JackServerConfig {
    #[serde(default = "default_driver")]
    pub driver: String,

    #[serde(default = "default_realtime")]
    pub realtime: bool,

    #[serde(default = "default_realtime_priority")]
    pub realtime_priority: i32,

    #[serde(default = "default_no_memory_lock")]
    pub no_memory_lock: bool,

    #[serde(default = "default_softmode")]
    pub softmode: bool,

    #[serde(default = "default_sync")]
    pub sync: bool,

    #[serde(default = "default_sample_rate")]
    pub sample_rate: u32,

    #[serde(default = "default_period")]
    pub period: u32,

    #[serde(default = "default_nperiods")]
    pub nperiods: u32,

    #[serde(default = "default_midi_driver")]
    pub midi_driver: String,

    #[serde(default = "default_audio_driver")]
    pub audio_driver: String,

    #[serde(default = "default_alsa_device")]
    pub alsa_device: String,

    #[serde(default = "default_alsa_hw_params")]
    pub alsa_hw_params: String,

    #[serde(default)]
    pub ports_max: u32,

    #[serde(default = "default_timeout")]
    pub timeout: u32,

    #[serde(default)]
    pub properties: HashMap<String, String>,
}

fn default_driver() -> String { "alsa".to_string() }
fn default_realtime() -> bool { true }
fn default_realtime_priority() -> i32 { 80 }
fn default_no_memory_lock() -> bool { false }
fn default_softmode() -> bool { false }
fn default_sync() -> bool { false }
fn default_sample_rate() -> u32 { 48000 }
fn default_period() -> u32 { 1024 }
fn default_nperiods() -> u32 { 2 }
fn default_midi_driver() -> String { "seq".to_string() }
fn default_audio_driver() -> String { "alsa".to_string() }
fn default_alsa_device() -> String { "hw:0".to_string() }
fn default_alsa_hw_params() -> String { "".to_string() }
fn default_timeout() -> u32 { 5000 }

/// JACK client configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JackClientConfig {
    pub name: String,
    #[serde(default)]
    pub server_name: Option<String>,
    #[serde(default = "default_client_options")]
    pub options: Vec<ClientOption>,
    #[serde(default)]
    pub ports: Vec<PortConfig>,
    #[serde(default)]
    pub metadata: HashMap<String, String>,
}

fn default_client_options() -> Vec<ClientOption> {
    vec![ClientOption::NoStartServer]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ClientOption {
    NoStartServer,
    UseExactName,
    ServerName,
    LoadName,
    LoadInit,
    SessionId,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortConfig {
    pub name: String,
    pub port_type: PortTypeConfig,
    pub flags: Vec<PortFlagConfig>,
    #[serde(default)]
    pub channels: u32,
    #[serde(default)]
    pub metadata: HashMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PortTypeConfig {
    Audio,
    Midi,
    Cv,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PortFlagConfig {
    Input,
    Output,
    Physical,
    Terminal,
    CanMonitor,
    IsTerminal,
}

impl JackServerConfig {
    /// Load server configuration
    pub fn load<P: AsRef<Path>>(path: P) -> Result<Self, ConfigError> {
        let content = std::fs::read_to_string(path)?;
        Ok(toml::from_str(&content)?)
    }

    /// Save server configuration
    pub fn save<P: AsRef<Path>>(&self, path: P) -> Result<(), ConfigError> {
        let content = toml::to_string_pretty(self)?;
        std::fs::write(path, content)?;
        Ok(())
    }

    /// Generate default server configuration for professional audio
    pub fn default_pro() -> Self {
        Self {
            driver: "alsa".to_string(),
            realtime: true,
            realtime_priority: 80,
            no_memory_lock: false,
            softmode: false,
            sync: false,
            sample_rate: 48000,
            period: 1024,
            nperiods: 2,
            midi_driver: "seq".to_string(),
            audio_driver: "alsa".to_string(),
            alsa_device: "hw:0".to_string(),
            alsa_hw_params: "".to_string(),
            ports_max: 256,
            timeout: 5000,
            properties: HashMap::new(),
        }
    }

    /// Generate low-latency configuration
    pub fn low_latency() -> Self {
        let mut config = Self::default_pro();
        config.period = 64;
        config.nperiods = 2;
        config.realtime_priority = 90;
        config
    }

    /// Generate configuration for PipeWire JACK
    pub fn pipewire() -> Self {
        let mut config = Self::default_pro();
        config.driver = "pipewire".to_string();
        config.realtime = false; // PipeWire handles RT
        config
    }

    /// Generate command line arguments for jackd
    pub fn to_args(&self) -> Vec<String> {
        let mut args = Vec::new();
        args.push("-d".to_string());
        args.push(self.driver.clone());
        args.push("-r".to_string());
        args.push(self.sample_rate.to_string());
        args.push("-p".to_string());
        args.push(self.period.to_string());
        args.push("-n".to_string());
        args.push(self.nperiods.to_string());

        if self.realtime {
            args.push("-R".to_string());
            args.push("-P".to_string());
            args.push(self.realtime_priority.to_string());
        }

        if self.no_memory_lock {
            args.push("-u".to_string());
        }

        if self.softmode {
            args.push("-S".to_string());
        }

        if self.sync {
            args.push("-s".to_string());
        }

        args.push("-t".to_string());
        args.push(self.timeout.to_string());

        if self.driver == "alsa" {
            args.push("-d".to_string());
            args.push("alsa".to_string());
            args.push("-d".to_string());
            args.push(self.alsa_device.clone());
            if !self.alsa_hw_params.is_empty() {
                args.push("-H".to_string());
                args.push(self.alsa_hw_params.clone());
            }
        }

        args
    }
}

impl Default for JackServerConfig {
    fn default() -> Self {
        Self::default_pro()
    }
}

impl JackClientConfig {
    /// Load client configuration
    pub fn load<P: AsRef<Path>>(path: P) -> Result<Self, ConfigError> {
        let content = std::fs::read_to_string(path)?;
        Ok(toml::from_str(&content)?)
    }

    /// Save client configuration
    pub fn save<P: AsRef<Path>>(&self, path: P) -> Result<(), ConfigError> {
        let content = toml::to_string_pretty(self)?;
        std::fs::write(path, content)?;
        Ok(())
    }

    /// Convert to JACK client options
    pub fn to_client_options(&self) -> jack::ClientOptions {
        let mut opts = jack::ClientOptions::empty();
        for opt in &self.options {
            match opt {
                ClientOption::NoStartServer => opts |= jack::ClientOptions::NO_START_SERVER,
                ClientOption::UseExactName => opts |= jack::ClientOptions::USE_EXACT_NAME,
                ClientOption::ServerName => opts |= jack::ClientOptions::SERVER_NAME,
                ClientOption::LoadName => opts |= jack::ClientOptions::LOAD_NAME,
                ClientOption::LoadInit => opts |= jack::ClientOptions::LOAD_INIT,
                ClientOption::SessionId => opts |= jack::ClientOptions::SESSION_ID,
            }
        }
        opts
    }
}

/// Configuration manager
pub struct ConfigManager {
    server_config: JackServerConfig,
    client_config: JackClientConfig,
    config_dir: PathBuf,
}

impl ConfigManager {
    pub fn new<P: AsRef<Path>>(config_dir: P) -> Result<Self, ConfigError> {
        let config_dir = config_dir.as_ref().to_path_buf();
        std::fs::create_dir_all(&config_dir)?;

        let server_config = JackServerConfig::default_pro();
        let client_config = JackClientConfig {
            name: "rustos-audio".to_string(),
            server_name: None,
            options: vec![ClientOption::NoStartServer],
            ports: Vec::new(),
            metadata: HashMap::new(),
        };

        Ok(Self {
            server_config,
            client_config,
            config_dir,
        })
    }

    pub fn server_config(&self) -> &JackServerConfig {
        &self.server_config
    }

    pub fn server_config_mut(&mut self) -> &mut JackServerConfig {
        &mut self.server_config
    }

    pub fn client_config(&self) -> &JackClientConfig {
        &self.client_config
    }

    pub fn client_config_mut(&mut self) -> &mut JackClientConfig {
        &mut self.client_config
    }

    pub fn save_all(&self) -> Result<(), ConfigError> {
        self.server_config.save(self.config_dir.join("jackd.conf"))?;
        self.client_config.save(self.config_dir.join("client.conf"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_server_config_default() {
        let config = JackServerConfig::default_pro();
        assert_eq!(config.sample_rate, 48000);
        assert_eq!(config.period, 1024);
        assert!(config.realtime);
    }

    #[test]
    fn test_low_latency_config() {
        let config = JackServerConfig::low_latency();
        assert_eq!(config.period, 64);
        assert_eq!(config.realtime_priority, 90);
    }

    #[test]
    fn test_pipewire_config() {
        let config = JackServerConfig::pipewire();
        assert_eq!(config.driver, "pipewire");
        assert!(!config.realtime);
    }

    #[test]
    fn test_to_args() {
        let config = JackServerConfig::default_pro();
        let args = config.to_args();
        assert!(args.contains(&"-d".to_string()));
        assert!(args.contains(&"alsa".to_string()));
    }
}