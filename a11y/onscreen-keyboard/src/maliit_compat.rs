//! Maliit compatibility layer

use std::sync::Arc;
use tokio::sync::RwLock;
use std::path::PathBuf;
use a11y_core::Result;
use crate::config::MaliitConfig;
use crate::virtual_keyboard::VirtualKeyboard;
use tracing::{info, warn};

/// Maliit compatibility layer
pub struct MaliitCompat {
    config: Arc<RwLock<MaliitConfig>>,
    keyboard: Arc<VirtualKeyboard>,
    maliit_config_dir: Option<PathBuf>,
    plugins: Arc<RwLock<std::collections::HashMap<String, MaliitPlugin>>>,
}

/// Maliit plugin info
#[derive(Debug, Clone)]
pub struct MaliitPlugin {
    pub name: String,
    pub path: PathBuf,
    pub enabled: bool,
    pub metadata: MaliitPluginMetadata,
}

/// Maliit plugin metadata
#[derive(Debug, Clone, Default)]
pub struct MaliitPluginMetadata {
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub languages: Vec<String>,
    pub license: String,
}

impl MaliitCompat {
    /// Create a new Maliit compatibility layer
    pub async fn new(
        config: MaliitConfig,
        keyboard: Arc<VirtualKeyboard>,
    ) -> Result<Self> {
        let maliit_config_dir = config.config_dir.clone()
            .or_else(|| dirs::config_dir().map(|p| p.join("maliit")))
            .or_else(|| dirs::home_dir().map(|p| p.join(".config").join("maliit")));

        let mut compat = Self {
            config: Arc::new(RwLock::new(config)),
            keyboard,
            maliit_config_dir,
            plugins: Arc::new(RwLock::new(std::collections::HashMap::new())),
        };

        compat.load_plugins().await;
        Ok(compat)
    }

    /// Load Maliit plugins
    async fn load_plugins(&self) {
        let config = self.config.read().await;
        if !config.use_plugins {
            return;
        }

        let plugin_dir = config.plugin_dir.clone()
            .or_else(|| self.maliit_config_dir.as_ref().map(|p| p.join("plugins")))
            .or_else(|| dirs::data_dir().map(|p| p.join("maliit").join("plugins")));

        if let Some(dir) = plugin_dir {
            if dir.exists() {
                info!("Loading Maliit plugins from {:?}", dir);
                // Scan directory for plugin files
                if let Ok(entries) = std::fs::read_dir(&dir) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path.extension().map_or(false, |ext| ext == "so" || ext == "dll" || ext == "dylib") {
                            if let Some(name) = path.file_stem().and_then(|s| s.to_str()) {
                                let plugin = MaliitPlugin {
                                    name: name.to_string(),
                                    path: path.clone(),
                                    enabled: true,
                                    metadata: MaliitPluginMetadata::default(),
                                };
                                self.plugins.write().await.insert(name.to_string(), plugin);
                                info!("Found Maliit plugin: {}", name);
                            }
                        }
                    }
                }
            }
        }
    }

    /// Start the compatibility layer
    pub async fn start(&self) -> Result<()> {
        let config = self.config.read().await;
        
        if config.enabled {
            if let Some(dir) = &self.maliit_config_dir {
                if dir.exists() {
                    info!("Found Maliit config directory: {:?}", dir);
                    self.migrate_settings(dir).await?;
                } else {
                    warn!("Maliit config directory not found: {:?}", dir);
                }
            }
        }
        
        Ok(())
    }

    /// Stop the compatibility layer
    pub async fn stop(&self) -> Result<()> {
        Ok(())
    }

    /// Migrate settings from Maliit
    async fn migrate_settings(&self, dir: &PathBuf) -> Result<()> {
        let config = self.config.read().await;
        // Maliit typically uses INI-style config files
        let config_file = dir.join("maliit.conf");
        if config_file.exists() {
            info!("Migrating settings from {:?}", config_file);
            // Parse and migrate settings
        }

        Ok(())
    }

    /// Get loaded plugins
    pub async fn plugins(&self) -> Vec<MaliitPlugin> {
        self.plugins.read().await.values().cloned().collect()
    }

    /// Enable/disable plugin
    pub async fn set_plugin_enabled(&self, name: &str, enabled: bool) -> Result<()> {
        let mut plugins = self.plugins.write().await;
        if let Some(plugin) = plugins.get_mut(name) {
            plugin.enabled = enabled;
            Ok(())
        } else {
            Err(a11y_core::A11yError::NotFound(format!("Plugin not found: {}", name)))
        }
    }

    /// Get plugin metadata
    pub async fn plugin_metadata(&self, name: &str) -> Option<MaliitPluginMetadata> {
        self.plugins.read().await.get(name).map(|p| p.metadata.clone())
    }
}