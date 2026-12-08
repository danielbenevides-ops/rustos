//! PulseAudio configuration management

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

/// PulseAudio daemon configuration (daemon.conf)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DaemonConfig {
    #[serde(default = "default_daemonize")]
    pub daemonize: bool,

    #[serde(default = "default_fail")]
    pub fail: bool,

    #[serde(default = "default_disallow_module_loading")]
    pub disallow_module_loading: bool,

    #[serde(default = "default_allow_exit")]
    pub allow_exit: bool,

    #[serde(default = "default_use_pid_file")]
    pub use_pid_file: bool,

    #[serde(default = "default_system_instance")]
    pub system_instance: bool,

    #[serde(default = "default_local_server_type")]
    pub local_server_type: String,

    #[serde(default = "default_enable_shm")]
    pub enable_shm: bool,

    #[serde(default = "default_shm_size_bytes")]
    pub shm_size_bytes: u32,

    #[serde(default = "default_log_level")]
    pub log_level: String,

    #[serde(default = "default_log_target")]
    pub log_target: String,

    #[serde(default = "default_resample_method")]
    pub resample_method: String,

    #[serde(default = "default_avoid_resampling")]
    pub avoid_resampling: bool,

    #[serde(default = "default_enable_remixing")]
    pub enable_remixing: bool,

    #[serde(default = "default_enable_lfe_remixing")]
    pub enable_lfe_remixing: bool,

    #[serde(default = "default_flat_volumes")]
    pub flat_volumes: bool,

    #[serde(default = "default_default_sample_format")]
    pub default_sample_format: String,

    #[serde(default = "default_default_sample_rate")]
    pub default_sample_rate: u32,

    #[serde(default = "default_alternate_sample_rate")]
    pub alternate_sample_rate: u32,

    #[serde(default = "default_default_sample_channels")]
    pub default_sample_channels: u32,

    #[serde(default = "default_default_channel_map")]
    pub default_channel_map: String,

    #[serde(default = "default_default_fragments")]
    pub default_fragments: u32,

    #[serde(default = "default_default_fragment_size_msec")]
    pub default_fragment_size_msec: u32,

    #[serde(default = "default_default_fragment_size")]
    pub default_fragment_size: u32,

    #[serde(default = "default_default_n_fragments")]
    pub default_n_fragments: u32,

    #[serde(default = "default_deferred_volume_safety_margin_usec")]
    pub deferred_volume_safety_margin_usec: u32,

    #[serde(default = "default_deferred_volume_extra_delay_usec")]
    pub deferred_volume_extra_delay_usec: u32,

    #[serde(default)]
    pub modules: Vec<ModuleConfig>,
}

fn default_daemonize() -> bool { true }
fn default_fail() -> bool { true }
fn default_disallow_module_loading() -> bool { false }
fn default_allow_exit() -> bool { true }
fn default_use_pid_file() -> bool { true }
fn default_system_instance() -> bool { false }
fn default_local_server_type() -> String { "user".to_string() }
fn default_enable_shm() -> bool { true }
fn default_shm_size_bytes() -> u32 { 0 }
fn default_log_level() -> String { "notice".to_string() }
fn default_log_target() -> String { "auto".to_string() }
fn default_resample_method() -> String { "speex-float-1".to_string() }
fn default_avoid_resampling() -> bool { false }
fn default_enable_remixing() -> bool { true }
fn default_enable_lfe_remixing() -> bool { false }
fn default_flat_volumes() -> bool { true }
fn default_default_sample_format() -> String { "s16le".to_string() }
fn default_default_sample_rate() -> u32 { 44100 }
fn default_alternate_sample_rate() -> u32 { 48000 }
fn default_default_sample_channels() -> u32 { 2 }
fn default_default_channel_map() -> String { "".to_string() }
fn default_default_fragments() -> u32 { 4 }
fn default_default_fragment_size_msec() -> u32 { 25 }
fn default_default_fragment_size() -> u32 { 0 }
fn default_default_n_fragments() -> u32 { 0 }
fn default_deferred_volume_safety_margin_usec() -> u32 { 8000 }
fn default_deferred_volume_extra_delay_usec() -> u32 { 0 }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuleConfig {
    pub name: String,
    #[serde(default)]
    pub args: String,
    #[serde(default)]
    pub flags: u32,
}

/// Client configuration (client.conf)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientConfig {
    #[serde(default = "default_default_sink")]
    pub default_sink: String,

    #[serde(default = "default_default_source")]
    pub default_source: String,

    #[serde(default = "default_default_sink_name")]
    pub default_sink_name: String,

    #[serde(default = "default_default_source_name")]
    pub default_source_name: String,

    #[serde(default = "default_autospawn")]
    pub autospawn: bool,

    #[serde(default = "default_daemon_binary")]
    pub daemon_binary: String,

    #[serde(default = "default_extra_arguments")]
    pub extra_arguments: String,

    #[serde(default = "default_cookie_file")]
    pub cookie_file: String,

    #[serde(default = "default_enable_shm")]
    pub enable_shm: bool,

    #[serde(default = "default_shm_size_bytes")]
    pub shm_size_bytes: u32,

    #[serde(default = "default_log_level")]
    pub log_level: String,

    #[serde(default = "default_log_target")]
    pub log_target: String,
}

fn default_default_sink() -> String { "".to_string() }
fn default_default_source() -> String { "".to_string() }
fn default_default_sink_name() -> String { "".to_string() }
fn default_default_source_name() -> String { "".to_string() }
fn default_autospawn() -> bool { true }
fn default_daemon_binary() -> String { "pulseaudio".to_string() }
fn default_extra_arguments() -> String { "".to_string() }
fn default_cookie_file() -> String { "".to_string() }
fn default_enable_shm() -> bool { true }
fn default_shm_size_bytes() -> u32 { 0 }
fn default_log_level() -> String { "notice".to_string() }
fn default_log_target() -> String { "auto".to_string() }

impl DaemonConfig {
    /// Load daemon configuration
    pub fn load<P: AsRef<Path>>(path: P) -> Result<Self, ConfigError> {
        let content = std::fs::read_to_string(path)?;
        Ok(toml::from_str(&content)?)
    }

    /// Save daemon configuration
    pub fn save<P: AsRef<Path>>(&self, path: P) -> Result<(), ConfigError> {
        let content = toml::to_string_pretty(self)?;
        std::fs::write(path, content)?;
        Ok(())
    }

    /// Generate default daemon configuration for PipeWire-Pulse
    pub fn default_pipewire() -> Self {
        Self {
            daemonize: false,  // Run in foreground for PipeWire
            fail: true,
            disallow_module_loading: false,
            allow_exit: true,
            use_pid_file: false,
            system_instance: false,
            local_server_type: "user".to_string(),
            enable_shm: true,
            shm_size_bytes: 0,
            log_level: "notice".to_string(),
            log_target: "journal".to_string(),
            resample_method: "speex-float-1".to_string(),
            avoid_resampling: false,
            enable_remixing: true,
            enable_lfe_remixing: false,
            flat_volumes: true,
            default_sample_format: "float32le".to_string(),
            default_sample_rate: 48000,
            alternate_sample_rate: 44100,
            default_sample_channels: 2,
            default_channel_map: "".to_string(),
            default_fragments: 2,
            default_fragment_size_msec: 125,
            default_fragment_size: 0,
            default_n_fragments: 0,
            deferred_volume_safety_margin_usec: 8000,
            deferred_volume_extra_delay_usec: 0,
            modules: vec![
                ModuleConfig {
                    name: "module-pipewire-pulse".to_string(),
                    args: "".to_string(),
                    flags: 0,
                },
            ],
        }
    }

    /// Generate traditional PulseAudio daemon configuration
    pub fn default_pulseaudio() -> Self {
        Self::default()
    }
}

impl Default for DaemonConfig {
    fn default() -> Self {
        Self::default_pulseaudio()
    }
}

impl ClientConfig {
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

    /// Generate default client configuration for PipeWire-Pulse
    pub fn default_pipewire() -> Self {
        Self {
            default_sink: "@DEFAULT_SINK@".to_string(),
            default_source: "@DEFAULT_SOURCE@".to_string(),
            default_sink_name: "".to_string(),
            default_source_name: "".to_string(),
            autospawn: false,  // PipeWire handles spawning
            daemon_binary: "pipewire-pulse".to_string(),
            extra_arguments: "".to_string(),
            cookie_file: "".to_string(),
            enable_shm: true,
            shm_size_bytes: 0,
            log_level: "notice".to_string(),
            log_target: "journal".to_string(),
        }
    }

    /// Generate traditional PulseAudio client configuration
    pub fn default_pulseaudio() -> Self {
        Self::default()
    }
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self::default_pulseaudio()
    }
}

/// Configuration manager
pub struct ConfigManager {
    daemon_config: DaemonConfig,
    client_config: ClientConfig,
    config_dir: PathBuf,
}

impl ConfigManager {
    pub fn new<P: AsRef<Path>>(config_dir: P) -> Result<Self, ConfigError> {
        let config_dir = config_dir.as_ref().to_path_buf();
        std::fs::create_dir_all(&config_dir)?;

        let daemon_config = DaemonConfig::default_pipewire();
        let client_config = ClientConfig::default_pipewire();

        Ok(Self {
            daemon_config,
            client_config,
            config_dir,
        })
    }

    pub fn daemon_config(&self) -> &DaemonConfig {
        &self.daemon_config
    }

    pub fn client_config(&self) -> &ClientConfig {
        &self.client_config
    }

    pub fn save_all(&self) -> Result<(), ConfigError> {
        self.daemon_config.save(self.config_dir.join("daemon.conf"))?;
        self.client_config.save(self.config_dir.join("client.conf"))?;
        Ok(())
    }

    /// Generate daemon.conf content
    pub fn generate_daemon_conf(&self) -> String {
        let mut out = String::new();
        out.push_str("# RustOS PulseAudio Daemon Configuration\n");
        out.push_str("# Generated for PipeWire-Pulse compatibility\n\n");

        let dc = &self.daemon_config;
        out.push_str(&format!("daemonize = {}\n", if dc.daemonize { "yes" } else { "no" }));
        out.push_str(&format!("fail = {}\n", if dc.fail { "yes" } else { "no" }));
        out.push_str(&format!("disallow-module-loading = {}\n", if dc.disallow_module_loading { "yes" } else { "no" }));
        out.push_str(&format!("allow-exit = {}\n", if dc.allow_exit { "yes" } else { "no" }));
        out.push_str(&format!("use-pid-file = {}\n", if dc.use_pid_file { "yes" } else { "no" }));
        out.push_str(&format!("system-instance = {}\n", if dc.system_instance { "yes" } else { "no" }));
        out.push_str(&format!("local-server-type = {}\n", dc.local_server_type));
        out.push_str(&format!("enable-shm = {}\n", if dc.enable_shm { "yes" } else { "no" }));
        out.push_str(&format!("shm-size-bytes = {}\n", dc.shm_size_bytes));
        out.push_str(&format!("log-level = {}\n", dc.log_level));
        out.push_str(&format!("log-target = {}\n", dc.log_target));
        out.push_str(&format!("resample-method = {}\n", dc.resample_method));
        out.push_str(&format!("avoid-resampling = {}\n", if dc.avoid_resampling { "yes" } else { "no" }));
        out.push_str(&format!("enable-remixing = {}\n", if dc.enable_remixing { "yes" } else { "no" }));
        out.push_str(&format!("enable-lfe-remixing = {}\n", if dc.enable_lfe_remixing { "yes" } else { "no" }));
        out.push_str(&format!("flat-volumes = {}\n", if dc.flat_volumes { "yes" } else { "no" }));
        out.push_str(&format!("default-sample-format = {}\n", dc.default_sample_format));
        out.push_str(&format!("default-sample-rate = {}\n", dc.default_sample_rate));
        out.push_str(&format!("alternate-sample-rate = {}\n", dc.alternate_sample_rate));
        out.push_str(&format!("default-sample-channels = {}\n", dc.default_sample_channels));
        if !dc.default_channel_map.is_empty() {
            out.push_str(&format!("default-channel-map = {}\n", dc.default_channel_map));
        }
        out.push_str(&format!("default-fragments = {}\n", dc.default_fragments));
        out.push_str(&format!("default-fragment-size-msec = {}\n", dc.default_fragment_size_msec));
        if dc.default_fragment_size > 0 {
            out.push_str(&format!("default-fragment-size = {}\n", dc.default_fragment_size));
        }
        if dc.default_n_fragments > 0 {
            out.push_str(&format!("default-n-fragments = {}\n", dc.default_n_fragments));
        }
        out.push_str(&format!("deferred-volume-safety-margin-usec = {}\n", dc.deferred_volume_safety_margin_usec));
        out.push_str(&format!("deferred-volume-extra-delay-usec = {}\n", dc.deferred_volume_extra_delay_usec));

        for module in &dc.modules {
            if !module.args.is_empty() {
                out.push_str(&format!("load-module = {} {}\n", module.name, module.args));
            } else {
                out.push_str(&format!("load-module = {}\n", module.name));
            }
        }

        out
    }

    /// Generate client.conf content
    pub fn generate_client_conf(&self) -> String {
        let mut out = String::new();
        out.push_str("# RustOS PulseAudio Client Configuration\n");
        out.push_str("# Generated for PipeWire-Pulse compatibility\n\n");

        let cc = &self.client_config;
        if !cc.default_sink.is_empty() {
            out.push_str(&format!("default-sink = {}\n", cc.default_sink));
        }
        if !cc.default_source.is_empty() {
            out.push_str(&format!("default-source = {}\n", cc.default_source));
        }
        if !cc.default_sink_name.is_empty() {
            out.push_str(&format!("default-sink-name = {}\n", cc.default_sink_name));
        }
        if !cc.default_source_name.is_empty() {
            out.push_str(&format!("default-source-name = {}\n", cc.default_source_name));
        }
        out.push_str(&format!("autospawn = {}\n", if cc.autospawn { "yes" } else { "no" }));
        out.push_str(&format!("daemon-binary = {}\n", cc.daemon_binary));
        if !cc.extra_arguments.is_empty() {
            out.push_str(&format!("extra-arguments = {}\n", cc.extra_arguments));
        }
        if !cc.cookie_file.is_empty() {
            out.push_str(&format!("cookie-file = {}\n", cc.cookie_file));
        }
        out.push_str(&format!("enable-shm = {}\n", if cc.enable_shm { "yes" } else { "no" }));
        out.push_str(&format!("shm-size-bytes = {}\n", cc.shm_size_bytes));
        out.push_str(&format!("log-level = {}\n", cc.log_level));
        out.push_str(&format!("log-target = {}\n", cc.log_target));

        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_daemon_config_default() {
        let config = DaemonConfig::default_pipewire();
        assert!(!config.daemonize);
        assert_eq!(config.default_sample_rate, 48000);
        assert!(!config.modules.is_empty());
    }

    #[test]
    fn test_client_config_default() {
        let config = ClientConfig::default_pipewire();
        assert!(!config.autospawn);
        assert_eq!(config.daemon_binary, "pipewire-pulse");
    }

    #[test]
    fn test_generate_daemon_conf() {
        let dir = tempdir().unwrap();
        let mgr = ConfigManager::new(dir.path()).unwrap();
        let content = mgr.generate_daemon_conf();
        assert!(content.contains("module-pipewire-pulse"));
    }
}