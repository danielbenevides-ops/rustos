//! Orca compatibility layer

use std::sync::Arc;
use tokio::sync::RwLock;
use std::path::PathBuf;
use a11y_core::Result;
use crate::config::OrcaCompatConfig;
use crate::types::KeybindingAction;
use tracing::{info, warn};

/// Orca compatibility manager
pub struct OrcaCompat {
    config: Arc<RwLock<OrcaCompatConfig>>,
    orca_config_dir: Option<PathBuf>,
    keybinding_map: Arc<RwLock<std::collections::HashMap<String, KeybindingAction>>>,
}

impl OrcaCompat {
    /// Create a new Orca compatibility manager
    pub fn new(config: OrcaCompatConfig) -> Self {
        let orca_config_dir = config.config_dir.clone()
            .or_else(|| dirs::config_dir().map(|p| p.join("orca")))
            .or_else(|| dirs::home_dir().map(|p| p.join(".config").join("orca")));

        Self {
            config: Arc::new(RwLock::new(config)),
            orca_config_dir,
            keybinding_map: Arc::new(RwLock::new(std::collections::HashMap::new())),
        }
    }

    /// Initialize Orca compatibility
    pub async fn initialize(&self) -> Result<()> {
        let config = self.config.read().await;
        
        if !config.enabled {
            info!("Orca compatibility disabled");
            return Ok(());
        }

        if let Some(dir) = &self.orca_config_dir {
            if dir.exists() {
                info!("Found Orca config directory: {:?}", dir);
                self.migrate_settings(dir).await?;
                self.load_keybindings(dir).await?;
            } else {
                warn!("Orca config directory not found: {:?}", dir);
            }
        }

        Ok(())
    }

    /// Migrate settings from Orca
    async fn migrate_settings(&self, dir: &PathBuf) -> Result<()> {
        let config = self.config.read().await;
        if !config.migrate_settings {
            return Ok(());
        }

        // Read orca-settings.conf
        let settings_file = dir.join("orca-settings.conf");
        if settings_file.exists() {
            info!("Migrating settings from {:?}", settings_file);
            // Parse and migrate settings
            // This would read the INI-style config and convert to our format
        }

        // Read user-settings.py (Orca uses Python for some settings)
        let user_settings = dir.join("user-settings.py");
        if user_settings.exists() {
            info!("Found user-settings.py at {:?}", user_settings);
            // Parse Python config (simplified)
        }

        Ok(())
    }

    /// Load keybindings from Orca
    async fn load_keybindings(&self, dir: &PathBuf) -> Result<()> {
        let config = self.config.read().await;
        if !config.use_orca_keybindings {
            return Ok(());
        }

        // Orca stores keybindings in keybindings.py or similar
        let keybindings_file = dir.join("keybindings.py");
        if keybindings_file.exists() {
            info!("Loading keybindings from {:?}", keybindings_file);
            // Parse Python keybindings
        }

        Ok(())
    }

    /// Convert Orca keybinding to our format
    fn convert_keybinding(&self, orca_binding: &str) -> Option<KeybindingAction> {
        // Orca keybinding format: "KP_Enter: speak_line"
        // This is a simplified conversion
        None
    }

    /// Get mapped keybindings
    pub async fn keybindings(&self) -> Vec<KeybindingAction> {
        self.keybinding_map.read().await.values().cloned().collect()
    }

    /// Apply Orca speech settings
    pub async fn apply_speech_settings(&self, speech_config: &mut crate::config::SpeechConfig) -> Result<()> {
        let config = self.config.read().await;
        if !config.use_orca_speech {
            return Ok(());
        }

        // Apply migrated speech settings
        // This would set rate, pitch, volume, voice from Orca config
        Ok(())
    }

    /// Apply Orca braille settings
    #[cfg(feature = "braille")]
    pub async fn apply_braille_settings(&self, braille_config: &mut crate::config::BrailleConfig) -> Result<()> {
        let config = self.config.read().await;
        if !config.use_orca_braille {
            return Ok(());
        }

        // Apply migrated braille settings
        Ok(())
    }
}