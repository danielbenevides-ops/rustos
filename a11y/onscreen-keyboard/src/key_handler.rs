//! Key handler for on-screen keyboard

use std::sync::Arc;
use tokio::sync::RwLock;
use std::collections::HashMap;
use a11y_core::Result;
use crate::types::{KeyEvent, KeyType, ModifierState, KeyboardKeybinding, KeyCombination, ModifierKey, Key, SpecialKey, KeyboardActionHandler};
use crate::config::KeyHandlerConfig;
use crate::traits::OnScreenKeyboard;
use tracing::{debug, info};

/// Key handler
pub struct KeyHandler {
    config: Arc<RwLock<KeyHandlerConfig>>,
    modifier_state: Arc<RwLock<ModifierState>>,
    keybindings: Arc<RwLock<HashMap<String, KeyboardKeybinding>>>,
    key_map: Arc<RwLock<HashMap<KeyCombination, String>>>,
    running: Arc<RwLock<bool>>,
    callbacks: Arc<RwLock<Vec<Box<dyn Fn(KeyEvent) + Send + Sync>>>>,
    modifier_callbacks: Arc<RwLock<Vec<Box<dyn Fn(String, bool) + Send + Sync>>>>,
}

impl KeyHandler {
    /// Create a new key handler
    pub fn new() -> Self {
        let mut handler = Self {
            config: Arc::new(RwLock::new(KeyHandlerConfig::default())),
            modifier_state: Arc::new(RwLock::new(ModifierState::default())),
            keybindings: Arc::new(RwLock::new(HashMap::new())),
            key_map: Arc::new(RwLock::new(HashMap::new())),
            running: Arc::new(RwLock::new(false)),
            callbacks: Arc::new(RwLock::new(Vec::new())),
            modifier_callbacks: Arc::new(RwLock::new(Vec::new())),
        };
        
        handler.load_default_keybindings();
        handler
    }

    /// Load default keybindings
    fn load_default_keybindings(&mut self) {
        let defaults = Self::default_keybindings();
        let mut map = self.keybindings.blocking_write();
        let mut key_map = self.key_map.blocking_write();
        for kb in defaults {
            key_map.insert(kb.keys.clone(), kb.id.clone());
            map.insert(kb.id.clone(), kb);
        }
    }

    fn default_keybindings() -> Vec<KeyboardKeybinding> {
        vec![
            // Toggle keyboard
            Self::make_kb("toggle_keyboard", "Toggle Keyboard", "Show/hide on-screen keyboard",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::K), KeyboardActionHandler::ToggleKeyboard),
            Self::make_kb("show_keyboard", "Show Keyboard", "Show on-screen keyboard",
                vec![ModifierKey::Super, ModifierKey::Alt, ModifierKey::Shift], Key::Special(SpecialKey::K), KeyboardActionHandler::ShowKeyboard),
            Self::make_kb("hide_keyboard", "Hide Keyboard", "Hide on-screen keyboard",
                vec![ModifierKey::Super, ModifierKey::Alt, ModifierKey::Ctrl], Key::Special(SpecialKey::K), KeyboardActionHandler::HideKeyboard),
            
            // Layout switching
            Self::make_kb("next_layout", "Next Layout", "Switch to next keyboard layout",
                vec![ModifierKey::Super], Key::Special(SpecialKey::Space), KeyboardActionHandler::NextLayout),
            Self::make_kb("prev_layout", "Previous Layout", "Switch to previous keyboard layout",
                vec![ModifierKey::Super, ModifierKey::Shift], Key::Special(SpecialKey::Space), KeyboardActionHandler::PreviousLayout),
            
            // Panel position
            Self::make_kb("toggle_panel", "Toggle Panel Position", "Toggle keyboard panel position",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::P), KeyboardActionHandler::TogglePanelPosition),
            
            // Visual
            Self::make_kb("toggle_theme", "Toggle Theme", "Toggle keyboard theme",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::T), KeyboardActionHandler::ToggleTheme),
            Self::make_kb("cycle_theme", "Cycle Theme", "Cycle through themes",
                vec![ModifierKey::Super, ModifierKey::Alt, ModifierKey::Shift], Key::Special(SpecialKey::T), KeyboardActionHandler::CycleTheme),
            Self::make_kb("increase_key_size", "Increase Key Size", "Increase key size",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::Equal), KeyboardActionHandler::IncreaseKeySize),
            Self::make_kb("decrease_key_size", "Decrease Key Size", "Decrease key size",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::Minus), KeyboardActionHandler::DecreaseKeySize),
            Self::make_kb("reset_key_size", "Reset Key Size", "Reset key size to default",
                vec![ModifierKey::Super, ModifierKey::Alt, ModifierKey::Shift], Key::Special(SpecialKey::Equal), KeyboardActionHandler::ResetKeySize),
            Self::make_kb("toggle_high_contrast", "Toggle High Contrast", "Toggle high contrast mode",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::H), KeyboardActionHandler::ToggleHighContrast),
            
            // Feedback
            Self::make_kb("toggle_sound", "Toggle Sound Feedback", "Toggle key press sound",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::S), KeyboardActionHandler::ToggleSoundFeedback),
            Self::make_kb("toggle_haptic", "Toggle Haptic Feedback", "Toggle haptic feedback",
                vec![ModifierKey::Super, ModifierKey::Alt, ModifierKey::Shift], Key::Special(SpecialKey::S), KeyboardActionHandler::ToggleHapticFeedback),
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

    /// Initialize key handler
    pub async fn initialize(&self, config: &KeyHandlerConfig) -> Result<()> {
        *self.config.write().await = config.clone();
        info!("Key handler initialized");
        Ok(())
    }

    /// Start key handler
    pub async fn start(&self) -> Result<()> {
        *self.running.write().await = true;
        info!("Key handler started");
        Ok(())
    }

    /// Stop key handler
    pub async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;
        info!("Key handler stopped");
        Ok(())
    }

    /// Handle key press from virtual keyboard
    pub async fn handle_key_press(&self, key_event: KeyEvent) -> Result<()> {
        // Update modifier state
        self.update_modifier_state(&key_event, true).await;
        
        // Apply compose/dead keys if enabled
        let processed_event = if *self.config.read().await.handle_compose {
            self.process_compose(key_event).await
        } else {
            key_event
        };
        
        // Notify callbacks
        self.notify_key_event(&processed_event).await;
        
        // Send to compositor (would use virtual keyboard protocol)
        self.send_key_event(&processed_event, true).await?;
        
        Ok(())
    }

    /// Handle key release
    pub async fn handle_key_release(&self, key_event: KeyEvent) -> Result<()> {
        // Update modifier state
        self.update_modifier_state(&key_event, false).await;
        
        // Notify callbacks
        self.notify_key_event(&key_event).await;
        
        // Send to compositor
        self.send_key_event(&key_event, false).await?;
        
        Ok(())
    }

    /// Handle key repeat
    pub async fn handle_key_repeat(&self, key_event: KeyEvent) -> Result<()> {
        let mut event = key_event;
        event.is_repeat = true;
        self.notify_key_event(&event).await;
        self.send_key_event(&event, true).await?;
        Ok(())
    }

    /// Update modifier state
    async fn update_modifier_state(&self, event: &KeyEvent, pressed: bool) {
        if event.key_type != KeyType::Modifier {
            return;
        }
        
        let mut state = self.modifier_state.write().await;
        match event.code.as_str() {
            "ShiftLeft" | "ShiftRight" => state.shift = pressed,
            "CapsLock" => {
                if pressed {
                    state.caps_lock = !state.caps_lock;
                    self.notify_modifier("CapsLock", state.caps_lock).await;
                }
            }
            "ControlLeft" | "ControlRight" => state.ctrl = pressed,
            "AltLeft" => state.alt = pressed,
            "AltRight" => state.alt_gr = pressed,
            "MetaLeft" | "MetaRight" => state.super_key = pressed,
            _ => {
                if let Some(custom) = state.custom.get_mut(&event.code) {
                    *custom = pressed;
                    self.notify_modifier(&event.code, pressed).await;
                }
            }
        }
    }

    /// Notify modifier change
    async fn notify_modifier(&self, modifier: &str, active: bool) {
        let callbacks = self.modifier_callbacks.read().await;
        for callback in callbacks.iter() {
            callback(modifier.to_string(), active);
        }
    }

    /// Process compose sequences
    async fn process_compose(&self, mut event: KeyEvent) -> KeyEvent {
        // Simplified compose processing
        // In reality, this would track compose key sequences
        event
    }

    /// Process dead keys
    async fn process_dead_keys(&self, mut event: KeyEvent) -> KeyEvent {
        // Simplified dead key processing
        event
    }

    /// Send key event to compositor
    async fn send_key_event(&self, event: &KeyEvent, pressed: bool) -> Result<()> {
        // Would send via virtual keyboard protocol (zwp_virtual_keyboard_v1)
        debug!("Send key event: {} (pressed: {})", event.code, pressed);
        Ok(())
    }

    /// Notify key event callbacks
    async fn notify_key_event(&self, event: &KeyEvent) {
        let callbacks = self.callbacks.read().await;
        for callback in callbacks.iter() {
            callback(event.clone());
        }
    }

    /// Register key event callback
    pub async fn on_key_event(&self, callback: Box<dyn Fn(KeyEvent) + Send + Sync>) {
        self.callbacks.write().await.push(callback);
    }

    /// Register modifier change callback
    pub async fn on_modifier_change(&self, callback: Box<dyn Fn(String, bool) + Send + Sync>) {
        self.modifier_callbacks.write().await.push(callback);
    }

    /// Get current modifier state
    pub async fn modifier_state(&self) -> ModifierState {
        self.modifier_state.read().await.clone()
    }

    /// Set modifier state
    pub async fn set_modifier(&self, modifier: &str, active: bool) -> Result<()> {
        let mut state = self.modifier_state.write().await;
        match modifier {
            "Shift" => state.shift = active,
            "CapsLock" => state.caps_lock = active,
            "Ctrl" => state.ctrl = active,
            "Alt" => state.alt = active,
            "Super" => state.super_key = active,
            "AltGr" => state.alt_gr = active,
            _ => {
                state.custom.insert(modifier.to_string(), active);
            }
        }
        self.notify_modifier(modifier, active).await;
        Ok(())
    }

    /// Toggle modifier
    pub async fn toggle_modifier(&self, modifier: &str) -> Result<()> {
        let current = self.modifier_state.read().await;
        let active = match modifier {
            "Shift" => current.shift,
            "CapsLock" => current.caps_lock,
            "Ctrl" => current.ctrl,
            "Alt" => current.alt,
            "Super" => current.super_key,
            "AltGr" => current.alt_gr,
            _ => *current.custom.get(modifier).unwrap_or(&false),
        };
        drop(current);
        self.set_modifier(modifier, !active).await
    }

    /// Handle keybinding
    pub async fn handle_keybinding(&self, combination: KeyCombination) -> Result<bool> {
        if !*self.running.read().await {
            return Ok(false);
        }

        let key_map = self.key_map.read().await;
        if let Some(action_id) = key_map.get(&combination) {
            let keybindings = self.keybindings.read().await;
            if let Some(kb) = keybindings.get(action_id) {
                if kb.enabled {
                    return self.execute_action(&kb.handler).await;
                }
            }
        }
        Ok(false)
    }

    /// Execute action
    async fn execute_action(&self, handler: &KeyboardActionHandler) -> Result<bool> {
        match handler {
            KeyboardActionHandler::ToggleKeyboard => {
                // Would toggle keyboard visibility
            }
            KeyboardActionHandler::ShowKeyboard => {
                // Would show keyboard
            }
            KeyboardActionHandler::HideKeyboard => {
                // Would hide keyboard
            }
            KeyboardActionHandler::NextLayout => {
                // Would switch to next layout
            }
            KeyboardActionHandler::PreviousLayout => {
                // Would switch to previous layout
            }
            KeyboardActionHandler::SwitchLayout(layout) => {
                // Would switch to specific layout
            }
            KeyboardActionHandler::TogglePanelPosition => {
                // Would toggle panel position
            }
            KeyboardActionHandler::SetPanelPosition(pos) => {
                // Would set panel position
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

impl Default for KeyHandler {
    fn default() -> Self {
        Self::new()
    }
}