//! Keybinding manager for screen reader

use std::sync::Arc;
use tokio::sync::RwLock;
use std::collections::HashMap;
use a11y_core::Result;
use crate::types::{KeybindingAction, KeyCombination, ModifierKey, Key, SpecialKey, ActionHandler};
use crate::config::KeybindingConfig;
use crate::traits::KeybindingManager;
use tracing::{debug, info, warn};

/// Keybinding manager implementation
pub struct KeybindingManagerImpl {
    keybindings: Arc<RwLock<HashMap<String, KeybindingAction>>>,
    key_map: Arc<RwLock<HashMap<KeyCombination, String>>>,
    running: Arc<RwLock<bool>>,
    handlers: Arc<RwLock<HashMap<String, Box<dyn Fn() + Send + Sync>>>>,
}

impl KeybindingManagerImpl {
    /// Create a new keybinding manager
    pub fn new() -> Self {
        Self {
            keybindings: Arc::new(RwLock::new(HashMap::new())),
            key_map: Arc::new(RwLock::new(HashMap::new())),
            running: Arc::new(RwLock::new(false)),
            handlers: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Register a handler for an action
    pub async fn register_handler<F>(&self, action_id: &str, handler: F)
    where
        F: Fn() + Send + Sync + 'static,
    {
        self.handlers.write().await.insert(action_id.to_string(), Box::new(handler));
    }

    /// Execute action by ID
    pub async fn execute_action(&self, action_id: &str) -> Result<()> {
        let handlers = self.handlers.read().await;
        if let Some(handler) = handlers.get(action_id) {
            handler();
            Ok(())
        } else {
            warn!("No handler for action: {}", action_id);
            Err(a11y_core::A11yError::NotFound(format!("Action not found: {}", action_id)))
        }
    }

    /// Get action by key combination
    async fn get_action_for_keys(&self, combination: &KeyCombination) -> Option<String> {
        self.key_map.read().await.get(combination).cloned()
    }
}

#[async_trait::async_trait]
impl KeybindingManager for KeybindingManagerImpl {
    async fn initialize(&self, config: &KeybindingConfig) -> Result<()> {
        // Clear existing
        self.keybindings.write().await.clear();
        self.key_map.write().await.clear();

        // Register default keybindings
        let defaults = Self::default_keybindings();
        for action in defaults {
            self.register(action).await?;
        }

        // Register custom keybindings from config
        for (action_id, combination) in &config.custom_bindings {
            if let Some(action) = self.keybindings.read().await.get(action_id).cloned() {
                let mut action = action;
                action.keys = combination.clone();
                self.register(action).await?;
            }
        }

        info!("Keybinding manager initialized with {} bindings", self.keybindings.read().await.len());
        Ok(())
    }

    async fn start(&self) -> Result<()> {
        *self.running.write().await = true;
        info!("Keybinding manager started");
        Ok(())
    }

    async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;
        info!("Keybinding manager stopped");
        Ok(())
    }

    async fn register(&self, action: KeybindingAction) -> Result<()> {
        let action_id = action.id.clone();
        let combination = action.keys.clone();
        
        self.keybindings.write().await.insert(action_id.clone(), action);
        self.key_map.write().await.insert(combination, action_id);
        
        Ok(())
    }

    async fn unregister(&self, action_id: &str) -> Result<()> {
        if let Some(action) = self.keybindings.write().await.remove(action_id) {
            self.key_map.write().await.remove(&action.keys);
            Ok(())
        } else {
            Err(a11y_core::A11yError::NotFound(format!("Action not found: {}", action_id)))
        }
    }

    async fn keybindings(&self) -> Vec<KeybindingAction> {
        self.keybindings.read().await.values().cloned().collect()
    }

    async fn handle_key(&self, combination: KeyCombination) -> Result<bool> {
        if !*self.running.read().await {
            return Ok(false);
        }

        if let Some(action_id) = self.get_action_for_keys(&combination).await {
            self.execute_action(&action_id).await?;
            return Ok(true);
        }

        Ok(false)
    }
}

impl KeybindingManagerImpl {
    /// Create default keybindings (Orca-compatible)
    fn default_keybindings() -> Vec<KeybindingAction> {
        vec![
            // Screen reader control
            Self::make_action("toggle_screen_reader", "Toggle Screen Reader", "Enable/disable screen reader", 
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::S), ActionHandler::ToggleScreenReader),
            Self::make_action("toggle_speech", "Toggle Speech", "Enable/disable speech output",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::V), ActionHandler::ToggleSpeech),
            
            // Speech control
            Self::make_action("increase_rate", "Increase Speech Rate", "Increase speech rate",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::PageUp), ActionHandler::IncreaseRate),
            Self::make_action("decrease_rate", "Decrease Speech Rate", "Decrease speech rate",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::PageDown), ActionHandler::DecreaseRate),
            Self::make_action("increase_volume", "Increase Volume", "Increase speech volume",
                vec![ModifierKey::Super, ModifierKey::Alt, ModifierKey::Shift], Key::Special(SpecialKey::Up), ActionHandler::IncreaseVolume),
            Self::make_action("decrease_volume", "Decrease Volume", "Decrease speech volume",
                vec![ModifierKey::Super, ModifierKey::Alt, ModifierKey::Shift], Key::Special(SpecialKey::Down), ActionHandler::DecreaseVolume),
            Self::make_action("next_voice", "Next Voice", "Switch to next voice",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::Right), ActionHandler::NextVoice),
            Self::make_action("previous_voice", "Previous Voice", "Switch to previous voice",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::Left), ActionHandler::PreviousVoice),
            
            // Reading commands
            Self::make_action("read_all", "Read All", "Read all from current position",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::A), ActionHandler::ReadAll),
            Self::make_action("read_line", "Read Line", "Read current line",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::L), ActionHandler::ReadLine),
            Self::make_action("read_word", "Read Word", "Read current word",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::W), ActionHandler::ReadWord),
            Self::make_action("read_char", "Read Character", "Read current character",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::C), ActionHandler::ReadCharacter),
            
            // Navigation
            Self::make_action("next_object", "Next Object", "Move to next object",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::Tab), ActionHandler::NextObject),
            Self::make_action("prev_object", "Previous Object", "Move to previous object",
                vec![ModifierKey::Super, ModifierKey::Alt, ModifierKey::Shift], Key::Special(SpecialKey::Tab), ActionHandler::PreviousObject),
            Self::make_action("next_heading", "Next Heading", "Move to next heading",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::H), ActionHandler::NextHeading),
            Self::make_action("prev_heading", "Previous Heading", "Move to previous heading",
                vec![ModifierKey::Super, ModifierKey::Alt, ModifierKey::Shift], Key::Special(SpecialKey::H), ActionHandler::PreviousHeading),
            Self::make_action("next_link", "Next Link", "Move to next link",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::K), ActionHandler::NextLink),
            Self::make_action("prev_link", "Previous Link", "Move to previous link",
                vec![ModifierKey::Super, ModifierKey::Alt, ModifierKey::Shift], Key::Special(SpecialKey::K), ActionHandler::PreviousLink),
            
            // Interaction
            Self::make_action("activate", "Activate", "Activate current object",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::Enter), ActionHandler::Activate),
            Self::make_action("context_menu", "Context Menu", "Show context menu",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::Menu), ActionHandler::ContextMenu),
            
            // Information
            Self::make_action("speak_window_title", "Speak Window Title", "Speak current window title",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::T), ActionHandler::SpeakWindowTitle),
            Self::make_action("speak_datetime", "Speak Date/Time", "Speak current date and time",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::D), ActionHandler::SpeakDateTime),
            Self::make_action("speak_battery", "Speak Battery", "Speak battery status",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::B), ActionHandler::SpeakBattery),
            Self::make_action("speak_network", "Speak Network", "Speak network status",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::N), ActionHandler::SpeakNetwork),
            
            // Help
            Self::make_action("show_help", "Show Help", "Show screen reader help",
                vec![ModifierKey::Super, ModifierKey::Alt], Key::Special(SpecialKey::F1), ActionHandler::ShowHelp),
        ]
    }

    fn make_action(
        id: &str,
        name: &str,
        description: &str,
        modifiers: Vec<ModifierKey>,
        key: Key,
        handler: ActionHandler,
    ) -> KeybindingAction {
        KeybindingAction {
            id: id.to_string(),
            name: name.to_string(),
            description: description.to_string(),
            keys: KeyCombination { modifiers, key },
            handler,
            enabled: true,
        }
    }
}

impl Default for KeybindingManagerImpl {
    fn default() -> Self {
        Self::new()
    }
}

/// Key combination parsing utilities
pub mod parsing {
    use super::*;
    use std::str::FromStr;

    /// Parse key combination from string (e.g., "Super+Alt+S")
    pub fn parse_key_combination(s: &str) -> Result<KeyCombination> {
        let parts: Vec<&str> = s.split('+').collect();
        let mut modifiers = Vec::new();
        let mut key = None;

        for part in parts {
            let part = part.trim();
            match part.to_lowercase().as_str() {
                "ctrl" | "control" => modifiers.push(ModifierKey::Ctrl),
                "shift" => modifiers.push(ModifierKey::Shift),
                "alt" => modifiers.push(ModifierKey::Alt),
                "super" | "win" | "cmd" | "command" => modifiers.push(ModifierKey::Super),
                "hyper" => modifiers.push(ModifierKey::Hyper),
                "meta" => modifiers.push(ModifierKey::Meta),
                _ => {
                    if part.len() == 1 {
                        key = Some(Key::Char(part.chars().next().unwrap()));
                    } else if let Ok(special) = SpecialKey::from_str(part) {
                        key = Some(Key::Special(special));
                    } else if part.starts_with('f') && part.len() > 1 {
                        if let Ok(num) = part[1..].parse::<u8>() {
                            if num >= 1 && num <= 24 {
                                key = Some(Key::F(num));
                            }
                        }
                    }
                }
            }
        }

        key.ok_or_else(|| a11y_core::A11yError::InvalidInput("No key in combination".to_string()))
            .map(|k| KeyCombination { modifiers, key: k })
    }
}