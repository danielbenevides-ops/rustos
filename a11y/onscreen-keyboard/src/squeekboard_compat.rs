//! Squeekboard compatibility layer

use std::sync::Arc;
use tokio::sync::RwLock;
use std::path::PathBuf;
use a11y_core::Result;
use crate::config::SqueekboardConfig;
use crate::virtual_keyboard::VirtualKeyboard;
use crate::key_layout::KeyLayoutManager;
use crate::types::{KeyboardKeybinding, KeyCombination, ModifierKey, Key, SpecialKey, KeyboardActionHandler, PanelPosition};
use tracing::{info, warn};

/// Squeekboard compatibility layer
pub struct SqueekboardCompat {
    config: Arc<RwLock<SqueekboardConfig>>,
    keyboard: Arc<VirtualKeyboard>,
    squeekboard_config_dir: Option<PathBuf>,
    keybinding_map: Arc<RwLock<std::collections::HashMap<String, KeyboardKeybinding>>>,
}

impl SqueekboardCompat {
    /// Create a new Squeekboard compatibility layer
    pub async fn new(
        config: SqueekboardConfig,
        keyboard: Arc<VirtualKeyboard>,
    ) -> Result<Self> {
        let squeekboard_config_dir = config.config_dir.clone()
            .or_else(|| dirs::config_dir().map(|p| p.join("squeekboard")))
            .or_else(|| dirs::home_dir().map(|p| p.join(".config").join("squeekboard")));

        let mut compat = Self {
            config: Arc::new(RwLock::new(config)),
            keyboard,
            squeekboard_config_dir,
            keybinding_map: Arc::new(RwLock::new(std::collections::HashMap::new())),
        };

        compat.load_default_keybindings().await;
        Ok(compat)
    }

    /// Load default Squeekboard-compatible keybindings
    async fn load_default_keybindings(&self) {
        let defaults = Self::default_keybindings();
        let mut map = self.keybinding_map.write().await;
        for kb in defaults {
            map.insert(kb.id.clone(), kb);
        }
    }

    /// Default Squeekboard keybindings
    fn default_keybindings() -> Vec<KeyboardKeybinding> {
        vec![
            // Toggle keyboard
            Self::make_kb("toggle", "Toggle Keyboard", "Show/hide on-screen keyboard",
                vec![ModifierKey::Super], Key::Special(SpecialKey::K), KeyboardActionHandler::ToggleKeyboard),
            
            // Panel position
            Self::make_kb("toggle_panel", "Toggle Panel", "Toggle panel position",
                vec![ModifierKey::Super, ModifierKey::Shift], Key::Special(SpecialKey::K), KeyboardActionHandler::TogglePanelPosition),
            
            // Layout
            Self::make_kb("next_layout", "Next Layout", "Next keyboard layout",
                vec![ModifierKey::Super], Key::Special(SpecialKey::Space), KeyboardActionHandler::NextLayout),
        ]
    }

    fn make_kb(
        id: &str,
        name: &str,
        description: &str,
        modifiers: Vec<ModifierKey>,
        key: Key,
        handler: KeyboardActionHandler,
    ) -> KeyboardKeybinding {
        KeyboardKeybinding {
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
            if let Some(dir) = &self.squeekboard_config_dir {
                if dir.exists() {
                    info!("Found Squeekboard config directory: {:?}", dir);
                    self.migrate_settings(dir).await?;
                    self.load_keybindings(dir).await?;
                    self.apply_panel_config(dir).await?;
                } else {
                    warn!("Squeekboard config directory not found: {:?}", dir);
                }
            }
        }
        
        Ok(())
    }

    /// Stop the compatibility layer
    pub async fn stop(&self) -> Result<()> {
        Ok(())
    }

    /// Migrate settings from Squeekboard
    async fn migrate_settings(&self, dir: &PathBuf) -> Result<()> {
        let config = self.config.read().await;
        if !config.migrate_settings {
            return Ok(());
        }

        // Read squeekboard config (typically JSON or similar)
        let config_file = dir.join("squeekboard.json");
        if config_file.exists() {
            info!("Migrating settings from {:?}", config_file);
            // Parse and migrate settings
        }

        Ok(())
    }

    /// Load keybindings from Squeekboard
    async fn load_keybindings(&self, dir: &PathBuf) -> Result<()> {
        let config = self.config.read().await;
        if !config.use_squeekboard_keybindings {
            return Ok(());
        }

        // Squeekboard uses keybindings in config
        let keybindings_file = dir.join("keybindings.json");
        if keybindings_file.exists() {
            info!("Loading keybindings from {:?}", keybindings_file);
            // Parse keybindings
        }

        Ok(())
    }

    /// Apply panel configuration
    async fn apply_panel_config(&self, dir: &PathBuf) -> Result<()> {
        let config = self.config.read().await;
        let panel_config = &config.panel;
        
        // Set panel position
        self.keyboard.set_panel_position(panel_config.position).await;
        
        // Apply other panel settings
        // Width/height would be handled by the compositor
        
        Ok(())
    }

    /// Get mapped keybindings
    pub async fn keybindings(&self) -> Vec<KeyboardKeybinding> {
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
    async fn execute_action(&self, handler: &KeyboardActionHandler) -> Result<bool> {
        match handler {
            KeyboardActionHandler::ToggleKeyboard => {
                self.keyboard.toggle().await?;
            }
            KeyboardActionHandler::ShowKeyboard => {
                self.keyboard.show().await?;
            }
            KeyboardActionHandler::HideKeyboard => {
                self.keyboard.hide().await?;
            }
            KeyboardActionHandler::NextLayout => {
                let layouts = self.keyboard.available_layouts().await;
                let current = self.keyboard.current_layout().await;
                if let Some(idx) = layouts.iter().position(|l| l == &current) {
                    let next = layouts[(idx + 1) % layouts.len()].clone();
                    self.keyboard.set_layout(&next).await?;
                }
            }
            KeyboardActionHandler::PreviousLayout => {
                let layouts = self.keyboard.available_layouts().await;
                let current = self.keyboard.current_layout().await;
                if let Some(idx) = layouts.iter().position(|l| l == &current) {
                    let prev = if idx == 0 { layouts.len() - 1 } else { idx - 1 };
                    self.keyboard.set_layout(&layouts[prev]).await?;
                }
            }
            KeyboardActionHandler::SwitchLayout(layout) => {
                self.keyboard.set_layout(layout).await?;
            }
            KeyboardActionHandler::TogglePanelPosition => {
                let current = self.keyboard.panel_position().await;
                let next = match current {
                    PanelPosition::Bottom => PanelPosition::Top,
                    PanelPosition::Top => PanelPosition::Bottom,
                    PanelPosition::Left => PanelPosition::Right,
                    PanelPosition::Right => PanelPosition::Left,
                };
                self.keyboard.set_panel_position(next).await;
            }
            KeyboardActionHandler::SetPanelPosition(pos) => {
                self.keyboard.set_panel_position(*pos).await;
            }
            KeyboardActionHandler::ToggleTheme => {
                // Would toggle theme
            }
            KeyboardActionHandler::CycleTheme => {
                // Would cycle theme
            }
            KeyboardActionHandler::IncreaseKeySize => {
                // Would increase key size
            }
            KeyboardActionHandler::DecreaseKeySize => {
                // Would decrease key size
            }
            KeyboardActionHandler::ResetKeySize => {
                // Would reset key size
            }
            KeyboardActionHandler::ToggleHighContrast => {
                // Would toggle high contrast
            }
            KeyboardActionHandler::ToggleSoundFeedback => {
                // Would toggle sound feedback
            }
            KeyboardActionHandler::ToggleHapticFeedback => {
                // Would toggle haptic feedback
            }
            KeyboardActionHandler::Custom(_) => {
                // Custom action
            }
        }
        Ok(true)
    }
}