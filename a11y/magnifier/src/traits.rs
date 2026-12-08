//! Magnifier traits

use async_trait::async_trait;
use a11y_core::Result;
use crate::types::{MagnifierEvent, MagnifierStatus, MagnifierKeybinding, KeyCombination, MagnifierState, MagnifierMode};

/// Magnifier trait
#[async_trait]
pub trait Magnifier: Send + Sync {
    /// Start the magnifier
    async fn start(&self) -> Result<()>;

    /// Stop the magnifier
    async fn stop(&self) -> Result<()>;

    /// Check if running
    async fn is_running(&self) -> bool;

    /// Get current status
    async fn status(&self) -> MagnifierStatus;

    /// Set zoom level
    async fn set_zoom(&self, zoom: f32) -> Result<()>;

    /// Get zoom level
    async fn zoom(&self) -> f32;

    /// Set mode
    async fn set_mode(&self, mode: MagnifierMode) -> Result<()>;

    /// Get mode
    async fn mode(&self) -> MagnifierMode;

    /// Toggle magnifier
    async fn toggle(&self) -> Result<bool>;

    /// Register event listener
    async fn on_event(&self, listener: Box<dyn Fn(MagnifierEvent) + Send + Sync>);

    /// Trigger keybinding action
    async fn trigger_action(&self, action_id: &str) -> Result<()>;
}

/// Magnifier engine trait
#[async_trait]
pub trait MagnifierEngine: Send + Sync {
    /// Initialize engine
    async fn initialize(&self, config: &crate::config::EngineConfig) -> Result<()>;

    /// Start engine
    async fn start(&self) -> Result<()>;

    /// Stop engine
    async fn stop(&self) -> Result<()>;

    /// Set zoom
    async fn set_zoom(&self, zoom: f32) -> Result<()>;

    /// Get zoom
    async fn zoom(&self) -> f32;

    /// Set mode
    async fn set_mode(&self, mode: MagnifierMode) -> Result<()>;

    /// Get mode
    async fn mode(&self) -> MagnifierMode;

    /// Toggle
    async fn toggle(&self) -> Result<bool>;

    /// Set source region
    async fn set_source_region(&self, region: a11y_core::types::Rectangle) -> Result<()>;

    /// Get source region
    async fn source_region(&self) -> a11y_core::types::Rectangle;

    /// Set visual settings
    async fn set_visual(&self, visual: &crate::config::VisualConfig) -> Result<()>;

    /// Get shader uniforms
    async fn shader_uniforms(&self) -> crate::types::ShaderUniforms;

    /// Render frame
    async fn render(&self) -> Result<()>;
}

/// Cursor tracker trait
#[async_trait]
pub trait CursorTracker: Send + Sync {
    /// Start tracking
    async fn start(&self) -> Result<()>;

    /// Stop tracking
    async fn stop(&self) -> Result<()>;

    /// Get current cursor position
    async fn position(&self) -> Option<a11y_core::types::Point>;

    /// Subscribe to cursor changes
    async fn subscribe(&self, callback: Box<dyn Fn(a11y_core::types::Point) + Send + Sync>);
}

/// Keybinding manager trait
#[async_trait]
pub trait KeybindingManager: Send + Sync {
    /// Initialize keybindings
    async fn initialize(&self, config: &crate::config::KeybindingConfig) -> Result<()>;

    /// Start listening
    async fn start(&self) -> Result<()>;

    /// Stop listening
    async fn stop(&self) -> Result<()>;

    /// Register keybinding
    async fn register(&self, action: MagnifierKeybinding) -> Result<()>;

    /// Unregister keybinding
    async fn unregister(&self, action_id: &str) -> Result<()>;

    /// Get all keybindings
    async fn keybindings(&self) -> Vec<MagnifierKeybinding>;

    /// Handle key press
    async fn handle_key(&self, combination: KeyCombination) -> Result<bool>;
}