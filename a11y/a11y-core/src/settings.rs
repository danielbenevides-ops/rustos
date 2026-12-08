//! Settings management for accessibility subsystem

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{debug, info, warn};

use crate::{A11yError, Result};
use crate::config::A11yConfig;
use crate::events::{EventBus, A11yEvent};

/// Settings manager for runtime configuration changes
pub struct SettingsManager {
    config: Arc<RwLock<A11yConfig>>,
    event_bus: Arc<EventBus>,
    watchers: Arc<RwLock<HashMap<String, tokio::sync::mpsc::UnboundedSender<A11yConfig>>>>,
    config_path: Option<PathBuf>,
}

impl SettingsManager {
    /// Create a new settings manager
    pub fn new(config: A11yConfig, event_bus: Arc<EventBus>) -> Self {
        Self {
            config: Arc::new(RwLock::new(config)),
            event_bus,
            watchers: Arc::new(RwLock::new(HashMap::new())),
            config_path: None,
        }
    }

    /// Create with config path for auto-save
    pub fn with_path(config: A11yConfig, event_bus: Arc<EventBus>, path: PathBuf) -> Self {
        let mut manager = Self::new(config, event_bus);
        manager.config_path = Some(path);
        manager
    }

    /// Get current configuration
    pub async fn get_config(&self) -> A11yConfig {
        self.config.read().await.clone()
    }

    /// Get a specific config section
    pub async fn get_section<T: serde::de::DeserializeOwned>(&self, path: &str) -> Result<T> {
        let config = self.config.read().await;
        let value = serde_json::to_value(&*config)?;
        let section = value.pointer(path)
            .ok_or_else(|| A11yError::Config(format!("Config path not found: {}", path)))?;
        Ok(serde_json::from_value(section.clone())?)
    }

    /// Update configuration
    pub async fn update_config<F>(&self, f: F) -> Result<()>
    where
        F: FnOnce(&mut A11yConfig),
    {
        let mut config = self.config.write().await;
        let old_config = config.clone();
        f(&mut config);
        let new_config = config.clone();

        // Notify watchers
        self.notify_watchers(&new_config).await;

        // Emit config changed event
        self.event_bus.emit_async(A11yEvent::ConfigChanged(crate::events::A11yConfigSnapshot {
            version: env!("CARGO_PKG_VERSION").to_string(),
            timestamp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
            changed_keys: Self::diff_config(&old_config, &new_config),
        })).await;

        // Auto-save if path configured
        if let Some(path) = &self.config_path {
            self.save_to_path(path, &new_config).await?;
        }

        Ok(())
    }

    /// Set a specific value
    pub async fn set_value(&self, path: &str, value: serde_json::Value) -> Result<()> {
        self.update_config(|config| {
            let mut json = serde_json::to_value(&*config).unwrap();
            if let Some(target) = json.pointer_mut(path) {
                *target = value;
            }
            *config = serde_json::from_value(json).unwrap();
        }).await
    }

    /// Watch for configuration changes
    pub async fn watch(&self, name: &str) -> tokio::sync::mpsc::UnboundedReceiver<A11yConfig> {
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        self.watchers.write().await.insert(name.to_string(), tx);
        rx
    }

    /// Unwatch
    pub async fn unwatch(&self, name: &str) {
        self.watchers.write().await.remove(name);
    }

    /// Notify all watchers
    async fn notify_watchers(&self, config: &A11yConfig) {
        let watchers = self.watchers.read().await;
        for (_, tx) in watchers.iter() {
            let _ = tx.send(config.clone());
        }
    }

    /// Save configuration to file
    pub async fn save(&self) -> Result<()> {
        if let Some(path) = &self.config_path {
            let config = self.config.read().await;
            self.save_to_path(path, &config).await
        } else {
            Err(A11yError::Config("No config path configured".into()))
        }
    }

    /// Save to specific path
    async fn save_to_path(&self, path: &PathBuf, config: &A11yConfig) -> Result<()> {
        let toml = toml::to_string_pretty(config)?;
        tokio::fs::write(path, toml).await?;
        info!("Configuration saved to {:?}", path);
        Ok(())
    }

    /// Load configuration from file
    pub async fn load(&mut self, path: &PathBuf) -> Result<()> {
        let content = tokio::fs::read_to_string(path).await?;
        let config: A11yConfig = toml::from_str(&content)?;
        *self.config.write().await = config;
        self.config_path = Some(path.clone());
        info!("Configuration loaded from {:?}", path);
        Ok(())
    }

    /// Reset to defaults
    pub async fn reset_to_defaults(&self) -> Result<()> {
        self.update_config(|config| {
            *config = A11yConfig::default();
        }).await
    }

    /// Apply profile
    pub async fn apply_profile(&self, profile_name: &str) -> Result<()> {
        let config = self.config.read().await;
        let profile = config.profiles.get(profile_name)
            .ok_or_else(|| A11yError::Config(format!("Profile not found: {}", profile_name)))?;

        let overrides = &profile.config_overrides;
        drop(config);

        self.update_config(|config| {
            Self::apply_overrides(config, overrides);
        }).await
    }

    /// Apply JSON overrides to config
    fn apply_overrides(config: &mut A11yConfig, overrides: &serde_json::Value) {
        let mut json = serde_json::to_value(config).unwrap();
        Self::merge_json(&mut json, overrides);
        *config = serde_json::from_value(json).unwrap();
    }

    /// Merge JSON values
    fn merge_json(target: &mut serde_json::Value, source: &serde_json::Value) {
        match (target, source) {
            (serde_json::Value::Object(target), serde_json::Value::Object(source)) => {
                for (key, value) in source {
                    if let Some(target_value) = target.get_mut(key) {
                        Self::merge_json(target_value, value);
                    } else {
                        target.insert(key.clone(), value.clone());
                    }
                }
            }
            (target, source) => {
                *target = source.clone();
            }
        }
    }

    /// Diff two configs
    fn diff_config(old: &A11yConfig, new: &A11yConfig) -> Vec<String> {
        let old_json = serde_json::to_value(old).unwrap();
        let new_json = serde_json::to_value(new).unwrap();
        Self::diff_json("", &old_json, &new_json)
    }

    fn diff_json(prefix: &str, old: &serde_json::Value, new: &serde_json::Value) -> Vec<String> {
        let mut changes = Vec::new();
        match (old, new) {
            (serde_json::Value::Object(old_obj), serde_json::Value::Object(new_obj)) => {
                for (key, new_val) in new_obj {
                    let path = if prefix.is_empty() { key.clone() } else { format!("{}/{}", prefix, key) };
                    if let Some(old_val) = old_obj.get(key) {
                        if old_val != new_val {
                            changes.extend(Self::diff_json(&path, old_val, new_val));
                        }
                    } else {
                        changes.push(path);
                    }
                }
                for key in old_obj.keys() {
                    if !new_obj.contains_key(key) {
                        let path = if prefix.is_empty() { key.clone() } else { format!("{}/{}", prefix, key) };
                        changes.push(path);
                    }
                }
            }
            (old_val, new_val) if old_val != new_val => {
                if !prefix.is_empty() {
                    changes.push(prefix.to_string());
                }
            }
            _ => {}
        }
        changes
    }

    /// Get config path
    pub fn config_path(&self) -> Option<&PathBuf> {
        self.config_path.as_ref()
    }

    /// Validate configuration
    pub async fn validate(&self) -> Result<Vec<String>> {
        let config = self.config.read().await;
        let mut warnings = Vec::new();

        // Check required fields
        if config.screen_reader.enabled && config.screen_reader.engine == crate::config::ScreenReaderEngine::Orca {
            // Check if Orca is available
            if !Self::command_exists("orca") {
                warnings.push("Orca screen reader not found in PATH".into());
            }
        }

        if config.magnifier.enabled {
            match config.magnifier.engine {
                crate::config::MagnifierEngine::Magnus => {
                    if !Self::command_exists("magnus") {
                        warnings.push("Magnus magnifier not found in PATH".into());
                    }
                }
                crate::config::MagnifierEngine::WlMagnifier => {
                    if !Self::command_exists("wl-magnifier") {
                        warnings.push("wl-magnifier not found in PATH".into());
                    }
                }
                _ => {}
            }
        }

        if config.onscreen_keyboard.enabled {
            match config.onscreen_keyboard.engine {
                crate::config::OnscreenKeyboardEngine::Squeekboard => {
                    if !Self::command_exists("squeekboard") {
                        warnings.push("Squeekboard not found in PATH".into());
                    }
                }
                crate::config::OnscreenKeyboardEngine::Maliit => {
                    if !Self::command_exists("maliit-server") {
                        warnings.push("Maliit not found in PATH".into());
                    }
                }
                _ => {}
            }
        }

        if config.voice_control.enabled {
            match config.voice_control.engine {
                crate::config::VoiceControlEngine::Talon => {
                    if !Self::command_exists("talon") {
                        warnings.push("Talon not found in PATH".into());
                    }
                }
                crate::config::VoiceControlEngine::Simon => {
                    if !Self::command_exists("simon") {
                        warnings.push("Simon not found in PATH".into());
                    }
                }
                _ => {}
            }
        }

        if config.braille.enabled {
            if !Self::command_exists("brltty") {
                warnings.push("BRLTTY not found in PATH".into());
            }
        }

        if config.sign_language.enabled {
            // Check for Jester
        }

        Ok(warnings)
    }

    fn command_exists(cmd: &str) -> bool {
        std::process::Command::new("which")
            .arg(cmd)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }
}