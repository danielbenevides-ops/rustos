//! On-screen keyboard traits

use async_trait::async_trait;
use a11y_core::Result;
use crate::types::{KeyboardEvent, KeyboardStatus, KeyboardKeybinding, KeyCombination, KeyboardState, PanelPosition, Rectangle, VirtualKeyboardMessage};

/// On-screen keyboard trait
#[async_trait]
pub trait OnScreenKeyboard: Send + Sync {
    /// Start the keyboard
    async fn start(&self) -> Result<()>;

    /// Stop the keyboard
    async fn stop(&self) -> Result<()>;

    /// Check if running
    async fn is_running(&self) -> bool;

    /// Show keyboard
    async fn show(&self) -> Result<()>;

    /// Hide keyboard
    async fn hide(&self) -> Result<()>;

    /// Toggle keyboard visibility
    async fn toggle(&self) -> Result<bool>;

    /// Set layout
    async fn set_layout(&self, layout: &str) -> Result<()>;

    /// Get current layout
    async fn current_layout(&self) -> String;

    /// Get available layouts
    async fn available_layouts(&self) -> Vec<String>;

    /// Get status
    async fn status(&self) -> KeyboardStatus;

    /// Set bounds
    async fn set_bounds(&self, bounds: Rectangle);

    /// Set input rectangle
    async fn set_input_rectangle(&self, rect: Rectangle);

    /// Set panel position
    async fn set_panel_position(&self, position: PanelPosition);

    /// Register event listener
    async fn on_event(&self, listener: Box<dyn Fn(KeyboardEvent) + Send + Sync>);

    /// Register state change listener
    async fn on_state_change(&self, listener: Box<dyn Fn(KeyboardState) + Send + Sync>);

    /// Handle virtual keyboard protocol message
    async fn handle_message(&self, message: VirtualKeyboardMessage) -> Result<Option<VirtualKeyboardMessage>>;
}

/// Virtual keyboard protocol trait
#[async_trait]
pub trait VirtualKeyboardProtocol: Send + Sync {
    /// Handle protocol message
    async fn handle_message(&self, message: VirtualKeyboardMessage) -> Result<Option<VirtualKeyboardMessage>>;
    
    /// Send event to client
    async fn send_event(&self, event: KeyboardEvent) -> Result<()>;
}

/// Key handler trait
#[async_trait]
pub trait KeyHandler: Send + Sync {
    /// Initialize
    async fn initialize(&self, config: &crate::config::KeyHandlerConfig) -> Result<()>;

    /// Start
    async fn start(&self) -> Result<()>;

    /// Stop
    async fn stop(&self) -> Result<()>;

    /// Handle key press
    async fn handle_key_press(&self, event: crate::types::KeyEvent) -> Result<()>;

    /// Handle key release
    async fn handle_key_release(&self, event: crate::types::KeyEvent) -> Result<()>;

    /// Handle key repeat
    async fn handle_key_repeat(&self, event: crate::types::KeyEvent) -> Result<()>;

    /// Register key event callback
    async fn on_key_event(&self, callback: Box<dyn Fn(crate::types::KeyEvent) + Send + Sync>);

    /// Register modifier change callback
    async fn on_modifier_change(&self, callback: Box<dyn Fn(String, bool) + Send + Sync>);

    /// Get modifier state
    async fn modifier_state(&self) -> crate::types::ModifierState;

    /// Set modifier
    async fn set_modifier(&self, modifier: &str, active: bool) -> Result<()>;

    /// Toggle modifier
    async fn toggle_modifier(&self, modifier: &str) -> Result<()>;

    /// Handle keybinding
    async fn handle_keybinding(&self, combination: KeyCombination) -> Result<bool>;
}

/// Key layout manager trait
#[async_trait]
pub trait KeyLayoutManager: Send + Sync {
    /// Get layout
    async fn get_layout(&self, name: &str) -> Option<crate::types::RuntimeKeyLayout>;

    /// Get current layout
    async fn current_layout(&self) -> crate::types::RuntimeKeyLayout;

    /// Set current layout
    async fn set_layout(&self, name: &str) -> Result<()>;

    /// Get available layouts
    async fn available_layouts(&self) -> Vec<String>;

    /// Add custom layout
    async fn add_layout(&self, name: String, layout: crate::types::RuntimeKeyLayout);

    /// Remove layout
    async fn remove_layout(&self, name: &str) -> Result<()>;
}