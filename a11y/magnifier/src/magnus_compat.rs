//! Magnus compatibility layer

use std::sync::Arc;
use tokio::sync::RwLock;
use std::path::PathBuf;
use a11y_core::Result;
use crate::config::MagnusConfig;
use crate::traits::MagnifierEngine;
use crate::types::{MagnifierKeybinding, KeyCombination, ModifierKey, Key, SpecialKey, MagnifierActionHandler, MagnifierMode};
use tracing::{info, warn};

/// Magnus compatibility layer
pub struct MagnusCompat {
    config: Arc<RwLock<MagnusConfig>>,
    engine: Arc<dyn MagnifierEngine>,
    magnus_config_dir: Option<PathBuf>,
    keybinding_map: Arc<RwLock<std::collections::HashMap<String, MagnifierKeybinding>>>,
}

impl MagnusCompat {
    /// Create a new Magnus compatibility layer
    pub async fn new(
        config: MagnusConfig,
        engine: Arc<dyn MagnifierEngine>,
    ) -> Result<Self> {
        let magnus_config_dir = config.config_dir.clone()
            .or_else(|| dirs::config_dir().map(|p| p.join("magnus")))
            .or_else(|| dirs::home_dir().map(|p| p.join(".config").join("magnus")));

        let mut compat = Self {
            config: Arc::new(RwLock::new(config)),
            engine,
            magnus_config_dir,
            keybinding_map: Arc::new(RwLock::new(std::collections::HashMap::new())),
        };

        compat.load_default_keybindings().await;
        Ok(compat)
    }

    /// Load default Magnus-compatible keybindings
    async fn load_default_keybindings(&self) {
        let defaults = Self::default_keybindings();
        let mut map = self.keybinding_map.write().await;
        for kb in defaults {
            map.insert(kb.id.clone(), kb);
        }
    }

    /// Default Magnus keybindings
    fn default_keybindings() -> Vec<MagnifierKeybinding> {
        vec![
            // Toggle magnifier
            Self::make_kb("toggle", "Toggle Magnifier", "Enable/disable magnifier",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::M), MagnifierActionHandler::Toggle),
            
            // Zoom control
            Self::make_kb("zoom_in", "Zoom In", "Increase magnification",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::Plus), MagnifierActionHandler::ZoomIn),
            Self::make_kb("zoom_out", "Zoom Out", "Decrease magnification",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::Minus), MagnifierActionHandler::ZoomOut),
            Self::make_kb("reset_zoom", "Reset Zoom", "Reset to 1.0x",
                vec![ModifierKey::Super, ModifierKey::Alt, ModifierKey::Shift], Key::Special(SpecialKey::M), MagnifierActionHandler::ResetZoom),
            
            // Mode switching
            Self::make_kb("toggle_fullscreen", "Toggle Fullscreen", "Toggle fullscreen mode",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::F), MagnifierActionHandler::ToggleFullscreen),
            Self::make_kb("toggle_lens", "Toggle Lens", "Toggle lens mode",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::L), MagnifierActionHandler::ToggleLens),
            Self::make_kb("toggle_docked", "Toggle Docked", "Toggle docked mode",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::D), MagnifierActionHandler::ToggleDocked),
            Self::make_kb("cycle_mode", "Cycle Mode", "Cycle through modes",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::Tab), MagnifierActionHandler::CycleMode),
            
            // Tracking
            Self::make_kb("toggle_follow_cursor", "Toggle Follow Cursor", "Toggle cursor following",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::C), MagnifierActionHandler::ToggleFollowCursor),
            Self::make_kb("toggle_follow_focus", "Toggle Follow Focus", "Toggle focus following",
                vec![ModifierKey::Super, ModifierKey::Alt, ModifierKey::Shift], Key::Special(SpecialKey::C), MagnifierActionHandler::ToggleFollowFocus),
            
            // Visual
            Self::make_kb("toggle_crosshair", "Toggle Crosshair", "Toggle crosshair",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::X), MagnifierActionHandler::ToggleCrosshair),
            Self::make_kb("toggle_color_filter", "Toggle Color Filter", "Toggle color filter",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::V), MagnifierActionHandler::ToggleColorFilter),
            Self::make_kb("cycle_color_filter", "Cycle Color Filter", "Cycle through color filters",
                vec![ModifierKey::Super, ModifierKey::Alt, ModifierKey::Shift], Key::Special(SpecialKey::V), MagnifierActionHandler::CycleColorFilter),
            
            // Contrast/Brightness
            Self::make_kb("increase_contrast", "Increase Contrast", "Increase contrast",
                vec![ModifierKey::Super, ModifierKey::Alt, ModifierKey::Shift], Key::Special(SpecialKey::Up), MagnifierActionHandler::IncreaseContrast),
            Self::make_kb("decrease_contrast", "Decrease Contrast", "Decrease contrast",
                vec![ModifierKey::Super, ModifierKey::Alt, ModifierKey::Shift], Key::Special(SpecialKey::Down), MagnifierActionHandler::DecreaseContrast),
            Self::make_kb("increase_brightness", "Increase Brightness", "Increase brightness",
                vec![ModifierKey::Super, ModifierKey::Alt, ModifierKey::Ctrl], Key::Special(SpecialKey::Up), MagnifierActionHandler::IncreaseBrightness),
            Self::make_kb("decrease_brightness", "Decrease Brightness", "Decrease brightness",
                vec![ModifierKey::Super, ModifierKey::Alt, ModifierKey::Ctrl], Key::Special(SpecialKey::Down), MagnifierActionHandler::DecreaseBrightness),
            
            // Window control
            Self::make_kb("toggle_window", "Toggle Window", "Show/hide magnifier window",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::W), MagnifierActionHandler::ToggleWindow),
            
            // Reset
            Self::make_kb("reset", "Reset", "Reset all settings to defaults",
                vec![ModifierKey::Super, ModifierKey::Alt, ModifierKey::Ctrl, ModifierKey::Shift], Key::Special(SpecialKey::R), MagnifierActionHandler::Reset),
        ]
    }

    fn make_kb(
        id: &str,
        name: &str,
        description: &str,
        modifiers: Vec<ModifierKey>,
        key: Key,
        handler: MagnifierActionHandler,
    ) -> MagnifierKeybinding {
        MagnifierKeybinding {
            id: id.to_string(),
            name: name.to_string(),
            description: description.to_string(),
            keys: KeyCombination { modifiers, key },
            handler,
            enabled: true,
        }
    }

    /// Start the compatibility layer
    pub async fn start(&self) -> Result<()> {
        let config = self.config.read().await;
        
        if config.enabled {
            if let Some(dir) = &self.magnus_config_dir {
                if dir.exists() {
                    info!("Found Magnus config directory: {:?}", dir);
                    self.migrate_settings(dir).await?;
                    self.load_keybindings(dir).await?;
                } else {
                    warn!("Magnus config directory not found: {:?}", dir);
                }
            }
        }
        
        Ok(())
    }

    /// Stop the compatibility layer
    pub async fn stop(&self) -> Result<()> {
        Ok(())
    }

    /// Migrate settings from Magnus
    async fn migrate_settings(&self, dir: &PathBuf) -> Result<()> {
        let config = self.config.read().await;
        if !config.migrate_settings {
            return Ok(());
        }

        // Read magnus config file (typically TOML or similar)
        let config_file = dir.join("magnus.toml");
        if config_file.exists() {
            info!("Migrating settings from {:?}", config_file);
            // Parse and migrate settings
        }

        Ok(())
    }

    /// Load keybindings from Magnus
    async fn load_keybindings(&self, dir: &PathBuf) -> Result<()> {
        let config = self.config.read().await;
        if !config.use_magnus_keybindings {
            return Ok(());
        }

        // Magnus typically uses a keybindings file
        let keybindings_file = dir.join("keybindings.toml");
        if keybindings_file.exists() {
            info!("Loading keybindings from {:?}", keybindings_file);
            // Parse keybindings
        }

        Ok(())
    }

    /// Get mapped keybindings
    pub async fn keybindings(&self) -> Vec<MagnifierKeybinding> {
        self.keybinding_map.read().await.values().cloned().collect()
    }

    /// Handle key press
    pub async fn handle_key(&self, combination: KeyCombination) -> Result<bool> {
        let map = self.keybinding_map.read().await;
        for kb in map.values() {
            if kb.enabled && kb.keys == combination {
                return self.execute_action(&kb.handler).await;
            }
        }
        Ok(false)
    }

    /// Execute action
    async fn execute_action(&self, handler: &MagnifierActionHandler) -> Result<bool> {
        match handler {
            MagnifierActionHandler::Toggle => {
                self.engine.toggle().await?;
            }
            MagnifierActionHandler::ZoomIn => {
                let zoom = self.engine.zoom().await;
                self.engine.set_zoom(zoom * 1.25).await?;
            }
            MagnifierActionHandler::ZoomOut => {
                let zoom = self.engine.zoom().await;
                self.engine.set_zoom(zoom / 1.25).await?;
            }
            MagnifierActionHandler::ResetZoom => {
                self.engine.set_zoom(1.0).await?;
            }
            MagnifierActionHandler::SetZoom(z) => {
                self.engine.set_zoom(*z).await?;
            }
            MagnifierActionHandler::ToggleFullscreen => {
                let mode = self.engine.mode().await;
                if mode == MagnifierMode::Fullscreen {
                    self.engine.set_mode(MagnifierMode::Lens).await?;
                } else {
                    self.engine.set_mode(MagnifierMode::Fullscreen).await?;
                }
            }
            MagnifierActionHandler::ToggleLens => {
                let mode = self.engine.mode().await;
                if mode == MagnifierMode::Lens {
                    self.engine.set_mode(MagnifierMode::Fullscreen).await?;
                } else {
                    self.engine.set_mode(MagnifierMode::Lens).await?;
                }
            }
            MagnifierActionHandler::ToggleDocked => {
                let mode = self.engine.mode().await;
                if mode == MagnifierMode::Docked {
                    self.engine.set_mode(MagnifierMode::Fullscreen).await?;
                } else {
                    self.engine.set_mode(MagnifierMode::Docked).await?;
                }
            }
            MagnifierActionHandler::CycleMode => {
                let mode = self.engine.mode().await;
                let next = match mode {
                    MagnifierMode::Fullscreen => MagnifierMode::Lens,
                    MagnifierMode::Lens => MagnifierMode::Docked,
                    MagnifierMode::Docked => MagnifierMode::Fullscreen,
                    MagnifierMode::Custom => MagnifierMode::Fullscreen,
                };
                self.engine.set_mode(next).await?;
            }
            MagnifierActionHandler::ToggleFollowCursor => {
                // Would toggle cursor tracking
            }
            MagnifierActionHandler::ToggleFollowFocus => {
                // Would toggle focus tracking
            }
            MagnifierActionHandler::ToggleCrosshair => {
                // Would toggle crosshair
            }
            MagnifierActionHandler::ToggleColorFilter => {
                // Would toggle color filter
            }
            MagnifierActionHandler::CycleColorFilter => {
                // Would cycle color filters
            }
            MagnifierActionHandler::IncreaseContrast => {
                // Would increase contrast
            }
            MagnifierActionHandler::DecreaseContrast => {
                // Would decrease contrast
            }
            MagnifierActionHandler::IncreaseBrightness => {
                // Would increase brightness
            }
            MagnifierActionHandler::DecreaseBrightness => {
                // Would decrease brightness
            }
            MagnifierActionHandler::ToggleWindow => {
                // Would toggle window visibility
            }
            MagnifierActionHandler::MoveWindow { .. } => {
                // Would move window
            }
            MagnifierActionHandler::ResizeWindow { .. } => {
                // Would resize window
            }
            MagnifierActionHandler::Reset => {
                // Would reset all settings
            }
            MagnifierActionHandler::Custom(_) => {
                // Custom command
            }
        }
        Ok(true)
    }
}