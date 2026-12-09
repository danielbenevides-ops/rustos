//! Cursor theme traits

use async_trait::async_trait;
use a11y_core::Result;
use crate::types::{CursorThemeEvent, CursorThemeStatus, CursorThemeKeybinding, KeyCombination, CursorTheme, CursorShape};

/// Cursor theme manager trait
#[async_trait]
pub trait CursorThemeManager: Send + Sync {
    /// Start the manager
    async fn start(&self) -> Result<()>;

    /// Stop the manager
    async fn stop(&self) -> Result<()>;

    /// Check if running
    async fn is_running(&self) -> bool;

    /// Get status
    async fn status(&self) -> CursorThemeStatus;

    /// Set theme
    async fn set_theme(&self, theme: &str, size: u32) -> Result<()>;

    /// Get current theme
    async fn current_theme(&self) -> String;

    /// Get current size
    async fn current_size(&self) -> u32;

    /// Set size
    async fn set_size(&self, size: u32) -> Result<()>;

    /// Get available themes
    async fn available_themes(&self) -> Vec<String>;

    /// Get available sizes for theme
    async fn available_sizes(&self, theme: &str) -> Vec<u32>;

    /// Load theme
    async fn load_theme(&self, name: &str) -> Result<CursorTheme>;

    /// Register event listener
    async fn on_event(&self, listener: Box<dyn Fn(CursorThemeEvent) + Send + Sync>);

    /// Trigger keybinding action
    async fn trigger_action(&self, action_id: &str) -> Result<()>;
}

/// Cursor loader trait
#[async_trait]
pub trait CursorLoader: Send + Sync {
    /// Load cursor theme from directory
    async fn load_theme(&self, path: &str) -> Result<CursorTheme>;

    /// Load system themes
    async fn load_system_themes(&self, dirs: &[String]) -> Result<Vec<CursorTheme>>;

    /// Get cursor image
    async fn get_cursor_image(&self, theme: &str, cursor: &str, size: u32) -> Result<CursorImage>;

    /// Get cursor for shape
    async fn get_cursor_for_shape(&self, shape: CursorShape, size: u32) -> Result<CursorImage>;
}

/// Cursor image
#[derive(Debug, Clone)]
pub struct CursorImage {
    /// Image data (RGBA)
    pub data: Vec<u8>,
    /// Width
    pub width: u32,
    /// Height
    pub height: u32,
    /// Hotspot X
    pub hotspot_x: u32,
    /// Hotspot Y
    pub hotspot_y: u32,
    /// Delay (for animated cursors)
    pub delay: u32,
}

/// GTK cursor theme trait
#[async_trait]
pub trait GtkCursorTheme: Send + Sync {
    /// Initialize
    async fn initialize(&self, config: &crate::config::GtkCursorConfig) -> Result<()>;

    /// Start
    async fn start(&self) -> Result<()>;

    /// Stop
    async fn stop(&self) -> Result<()>;

    /// Apply cursor theme
    async fn apply_theme(&self, theme: &str, size: u32) -> Result<()>;

    /// Get current theme
    async fn current_theme(&self) -> String;

    /// Get current size
    async fn current_size(&self) -> u32;
}

/// Wayland cursor theme trait
#[async_trait]
pub trait WaylandCursorTheme: Send + Sync {
    /// Initialize
    async fn initialize(&self, config: &crate::config::WaylandCursorConfig) -> Result<()>;

    /// Start
    async fn start(&self) -> Result<()>;

    /// Stop
    async fn stop(&self) -> Result<()>;

    /// Apply cursor theme
    async fn apply_theme(&self, theme: &str, size: u32) -> Result<()>;

    /// Get current theme
    async fn current_theme(&self) -> String;

    /// Get current size
    async fn current_size(&self) -> u32;

    /// Set cursor for surface
    async fn set_cursor(&self, surface_id: u32, cursor: CursorShape) -> Result<()>;
}