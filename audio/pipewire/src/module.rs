//! PipeWire module management (ALSA, Pulse, JACK, Bluetooth)

use pipewire::core::Core;
use pipewire::properties::Properties;
use std::collections::HashMap;

use crate::error::{Error, Result};

/// Module types supported by PipeWire
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleType {
    /// ALSA backend module
    Alsa,
    /// PulseAudio compatibility module
    Pulse,
    /// JACK backend module
    Jack,
    /// Metadata module
    Metadata,
    /// Device reservation module
    DeviceReserve,
    /// Real-time module
    Rt,
    /// Bluetooth module (via WirePlumber)
    Bluetooth,
    /// Mixer module
    Mixer,
    /// Session manager module
    SessionManager,
    /// Custom module
    Custom(&'static str),
}

impl ModuleType {
    /// Get the library name for this module type
    pub fn library_name(&self) -> &'static str {
        match self {
            ModuleType::Alsa => "libpipewire-module-alsa",
            ModuleType::Pulse => "libpipewire-module-pulse",
            ModuleType::Jack => "libpipewire-module-jack",
            ModuleType::Metadata => "libpipewire-module-metadata",
            ModuleType::DeviceReserve => "libpipewire-module-device-reserve",
            ModuleType::Rt => "libpipewire-module-rt",
            ModuleType::Bluetooth => "libwireplumber-module-bluetooth",
            ModuleType::Mixer => "libwireplumber-module-mixer",
            ModuleType::SessionManager => "libwireplumber-module-session-manager",
            ModuleType::Custom(name) => name,
        }
    }

    /// Get default arguments for this module
    pub fn default_args(&self) -> HashMap<String, String> {
        let mut args = HashMap::new();
        match self {
            ModuleType::Alsa => {
                args.insert("alsa.rule".to_string(), "defaults".to_string());
            }
            ModuleType::Pulse => {
                args.insert("pulse.cmd".to_string(), "/usr/bin/pulseaudio".to_string());
                args.insert("pulse.args".to_string(), "--daemonize=no".to_string());
            }
            ModuleType::Jack => {
                args.insert("jack.cmd".to_string(), "/usr/bin/jackd".to_string());
            }
            ModuleType::Rt => {
                args.insert("rt.prio".to_string(), "80".to_string());
                args.insert("rt.nice".to_string(), "-10".to_string());
            }
            _ => {}
        }
        args
    }
}

/// Module configuration
#[derive(Debug, Clone)]
pub struct ModuleConfig {
    pub module_type: ModuleType,
    pub name: String,
    pub args: HashMap<String, String>,
    pub flags: ModuleFlags,
    pub enabled: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ModuleFlags {
    pub ifexists: bool,
    pub noinject: bool,
}

/// Module manager for loading/unloading PipeWire modules
pub struct ModuleManager {
    core: Core,
    loaded_modules: HashMap<String, u32>,
}

impl ModuleManager {
    /// Create a new module manager
    pub fn new(core: Core) -> Self {
        Self {
            core,
            loaded_modules: HashMap::new(),
        }
    }

    /// Load a module
    pub fn load(&mut self, config: ModuleConfig) -> Result<u32> {
        let props = Properties::new()?;
        for (k, v) in &config.args {
            props.set(k.as_str(), v.as_str());
        }

        let flags = if config.flags.ifexists {
            pipewire::core::ModuleFlags::IFEXISTS
        } else {
            pipewire::core::ModuleFlags::empty()
        };

        let module_id = self.core.load_module(
            config.module_type.library_name(),
            Some(config.name.as_str()),
            &props,
        )?;

        self.loaded_modules.insert(config.name, module_id);
        Ok(module_id)
    }

    /// Unload a module by name
    pub fn unload(&mut self, name: &str) -> Result<()> {
        if let Some(module_id) = self.loaded_modules.remove(name) {
            self.core.unload_module(module_id)?;
        }
        Ok(())
    }

    /// Unload all modules
    pub fn unload_all(&mut self) -> Result<()> {
        for (_, module_id) in self.loaded_modules.drain() {
            let _ = self.core.unload_module(module_id);
        }
        Ok(())
    }

    /// Check if a module is loaded
    pub fn is_loaded(&self, name: &str) -> bool {
        self.loaded_modules.contains_key(name)
    }

    /// Get loaded module ID
    pub fn module_id(&self, name: &str) -> Option<u32> {
        self.loaded_modules.get(name).copied()
    }

    /// Load essential modules for audio stack
    pub fn load_essential(&mut self) -> Result<()> {
        // Load RT module first
        self.load(ModuleConfig {
            module_type: ModuleType::Rt,
            name: "rt".to_string(),
            args: ModuleType::Rt.default_args(),
            flags: ModuleFlags::default(),
            enabled: true,
        })?;

        // Load metadata
        self.load(ModuleConfig {
            module_type: ModuleType::Metadata,
            name: "metadata".to_string(),
            args: ModuleType::Metadata.default_args(),
            flags: ModuleFlags::default(),
            enabled: true,
        })?;

        // Load device reserve
        self.load(ModuleConfig {
            module_type: ModuleType::DeviceReserve,
            name: "device-reserve".to_string(),
            args: ModuleType::DeviceReserve.default_args(),
            flags: ModuleFlags::default(),
            enabled: true,
        })?;

        // Load ALSA backend
        self.load(ModuleConfig {
            module_type: ModuleType::Alsa,
            name: "alsa".to_string(),
            args: ModuleType::Alsa.default_args(),
            flags: ModuleFlags::default(),
            enabled: true,
        })?;

        // Load PulseAudio compatibility
        self.load(ModuleConfig {
            module_type: ModuleType::Pulse,
            name: "pulse".to_string(),
            args: ModuleType::Pulse.default_args(),
            flags: ModuleFlags::default(),
            enabled: true,
        })?;

        // Load JACK backend
        self.load(ModuleConfig {
            module_type: ModuleType::Jack,
            name: "jack".to_string(),
            args: ModuleType::Jack.default_args(),
            flags: ModuleFlags::default(),
            enabled: true,
        })?;

        Ok(())
    }
}

impl Drop for ModuleManager {
    fn drop(&mut self) {
        let _ = self.unload_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_module_type_names() {
        assert_eq!(ModuleType::Alsa.library_name(), "libpipewire-module-alsa");
        assert_eq!(ModuleType::Pulse.library_name(), "libpipewire-module-pulse");
        assert_eq!(ModuleType::Jack.library_name(), "libpipewire-module-jack");
    }

    #[test]
    fn test_default_args() {
        let args = ModuleType::Rt.default_args();
        assert!(args.contains_key("rt.prio"));
        assert_eq!(args.get("rt.prio"), Some(&"80".to_string()));
    }
}