//! Accerciser compatibility layer

use std::sync::Arc;
use tokio::sync::RwLock;
use std::path::PathBuf;
use a11y_core::Result;
use crate::config::AccerciserConfig;
use crate::accessibility_inspector::AccessibilityInspector;
use crate::event_monitor::EventMonitor;
use tracing::{info, warn};

/// Accerciser compatibility layer
pub struct AccerciserCompat {
    config: Arc<RwLock<AccerciserConfig>>,
    inspector: Arc<AccessibilityInspector>,
    event_monitor: Arc<EventMonitor>,
    accerciser_config_dir: Option<PathBuf>,
    plugins: Arc<RwLock<std::collections::HashMap<String, AccerciserPlugin>>>,
}

/// Accerciser plugin
#[derive(Debug, Clone)]
pub struct AccerciserPlugin {
    pub name: String,
    pub path: PathBuf,
    pub enabled: bool,
    pub metadata: AccerciserPluginMetadata,
}

/// Accerciser plugin metadata
#[derive(Debug, Clone, Default)]
pub struct AccerciserPluginMetadata {
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub license: String,
}

impl AccerciserCompat {
    /// Create a new Accerciser compatibility layer
    pub async fn new(
        config: AccerciserConfig,
        inspector: Arc<AccessibilityInspector>,
        event_monitor: Arc<EventMonitor>,
    ) -> Result<Self> {
        let accerciser_config_dir = config.config_dir.clone()
            .or_else(|| dirs::config_dir().map(|p| p.join("accerciser")))
            .or_else(|| dirs::home_dir().map(|p| p.join(".config").join("accerciser")));

        let mut compat = Self {
            config: Arc::new(RwLock::new(config)),
            inspector,
            event_monitor,
            accerciser_config_dir,
            plugins: Arc::new(RwLock::new(std::collections::HashMap::new())),
        };

        compat.load_plugins().await;
        Ok(compat)
    }

    /// Load Accerciser plugins
    async fn load_plugins(&self) {
        let config = self.config.read().await;
        if !config.use_plugins {
            return;
        }

        let plugin_dir = config.plugin_dir.clone()
            .or_else(|| self.accerciser_config_dir.as_ref().map(|p| p.join("plugins")))
            .or_else(|| dirs::data_dir().map(|p| p.join("accerciser").join("plugins")));

        if let Some(dir) = plugin_dir {
            if dir.exists() {
                info!("Loading Accerciser plugins from {:?}", dir);
                // Scan directory for plugin files
                if let Ok(entries) = std::fs::read_dir(&dir) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path.extension().map_or(false, |ext| ext == "py" || ext == "so") {
                            if let Some(name) = path.file_stem().and_then(|s| s.to_str()) {
                                let plugin = AccerciserPlugin {
                                    name: name.to_string(),
                                    path: path.clone(),
                                    enabled: true,
                                    metadata: AccerciserPluginMetadata::default(),
                                };
                                self.plugins.write().await.insert(name.to_string(), plugin);
                                info!("Found Accerciser plugin: {}", name);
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
            if let Some(dir) = &self.accerciser_config_dir {
                if dir.exists() {
                    info!("Found Accerciser config directory: {:?}", dir);
                    self.migrate_settings(dir).await?;
                } else {
                    warn!("Accerciser config directory not found: {:?}", dir);
                }
            }
        }
        
        Ok(())
    }

    /// Stop the compatibility layer
    pub async fn stop(&self) -> Result<()> {
        Ok(())
    }

    /// Migrate settings from Accerciser
    async fn migrate_settings(&self, dir: &PathBuf) -> Result<()> {
        // Accerciser uses gsettings and config files
        let config_file = dir.join("config");
        if config_file.exists() {
            info!("Migrating settings from {:?}", config_file);
            // Parse and migrate settings
        }
        Ok(())
    }

    /// Get loaded plugins
    pub async fn plugins(&self) -> Vec<AccerciserPlugin> {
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
}