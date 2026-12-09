//! High contrast traits

use async_trait::async_trait;
use a11y_core::Result;
use crate::types::{HighContrastEvent, HighContrastStatus, HighContrastKeybinding, KeyCombination, HighContrastTheme, ThemeVariant};

/// High contrast manager trait
#[async_trait]
pub trait HighContrastManager: Send + Sync {
    /// Start the manager
    async fn start(&self) -> Result<()>;

    /// Stop the manager
    async fn stop(&self) -> Result<()>;

    /// Check if running
    async fn is_running(&self) -> bool;

    /// Get status
    async fn status(&self) -> HighContrastStatus;

    /// Toggle high contrast
    async fn toggle(&self) -> Result<bool>;

    /// Enable high contrast
    async fn enable(&self) -> Result<()>;

    /// Disable high contrast
    async fn disable(&self) -> Result<()>;

    /// Set theme
    async fn set_theme(&self, theme: &str) -> Result<()>;

    /// Get current theme
    async fn current_theme(&self) -> String;

    /// Get available themes
    async fn available_themes(&self) -> Vec<String>;

    /// Add theme
    async fn add_theme(&self, theme: HighContrastTheme) -> Result<()>;

    /// Remove theme
    async fn remove_theme(&self, name: &str) -> Result<()>;

    /// Set variant
    async fn set_variant(&self, variant: ThemeVariant) -> Result<()>;

    /// Register event listener
    async fn on_event(&self, listener: Box<dyn Fn(HighContrastEvent) + Send + Sync>);

    /// Trigger keybinding action
    async fn trigger_action(&self, action_id: &str) -> Result<()>;
}

/// Theme engine trait
#[async_trait]
pub trait ThemeEngine: Send + Sync {
    /// Initialize engine
    async fn initialize(&self, config: &crate::config::EngineConfig) -> Result<()>;

    /// Start engine
    async fn start(&self) -> Result<()>;

    /// Stop engine
    async fn stop(&self) -> Result<()>;

    /// Toggle high contrast
    async fn toggle(&self) -> Result<bool>;

    /// Enable
    async fn enable(&self) -> Result<()>;

    /// Disable
    async fn disable(&self) -> Result<()>;

    /// Set theme
    async fn set_theme(&self, theme: &str) -> Result<()>;

    /// Get current theme
    async fn current_theme(&self) -> String;

    /// Get available themes
    async fn available_themes(&self) -> Vec<String>;

    /// Add theme
    async fn add_theme(&self, theme: HighContrastTheme) -> Result<()>;

    /// Remove theme
    async fn remove_theme(&self, name: &str) -> Result<()>;

    /// Generate CSS for theme
    async fn generate_css(&self, theme: &str) -> Result<String>;

    /// Apply theme to GTK
    async fn apply_gtk(&self, theme: &str) -> Result<()>;

    /// Apply theme to Qt
    async fn apply_qt(&self, theme: &str) -> Result<()>;

    /// Apply theme to Wayland
    async fn apply_wayland(&self, theme: &str) -> Result<()>;
}

/// GTK high contrast trait
#[async_trait]
pub trait GtkHighContrast: Send + Sync {
    /// Initialize
    async fn initialize(&self, config: &crate::config::GtkHighContrastConfig) -> Result<()>;

    /// Start
    async fn start(&self) -> Result<()>;

    /// Stop
    async fn stop(&self) -> Result<()>;

    /// Apply theme
    async fn apply_theme(&self, theme: &str, variant: crate::config::GtkThemeVariant) -> Result<()>;

    /// Generate GTK CSS
    async fn generate_css(&self, theme: &str) -> Result<String>;

    /// Reload GTK settings
    async fn reload_settings(&self) -> Result<()>;
}

/// Qt high contrast trait
#[async_trait]
pub trait QtHighContrast: Send + Sync {
    /// Initialize
    async fn initialize(&self, config: &crate::config::QtHighContrastConfig) -> Result<()>;

    /// Start
    async fn start(&self) -> Result<()>;

    /// Stop
    async fn stop(&self) -> Result<()>;

    /// Apply theme
    async fn apply_theme(&self, theme: &str, variant: crate::config::QtThemeVariant) -> Result<()>;

    /// Generate Qt stylesheet
    async fn generate_stylesheet(&self, theme: &str) -> Result<String>;

    /// Set palette
    async fn set_palette(&self, palette: &crate::types::QtPalette) -> Result<()>;
}

/// Wayland high contrast trait
#[async_trait]
pub trait WaylandHighContrast: Send + Sync {
    /// Initialize
    async fn initialize(&self, config: &crate::config::WaylandHighContrastConfig) -> Result<()>;

    /// Start
    async fn start(&self) -> Result<()>;

    /// Stop
    async fn stop(&self) -> Result<()>;

    /// Apply theme to compositor
    async fn apply_compositor_theme(&self, theme: &str) -> Result<()>;

    /// Apply theme to decorations
    async fn apply_decoration_theme(&self, theme: &str) -> Result<()>;

    /// Generate Wayland CSS
    async fn generate_css(&self, theme: &str) -> Result<String>;
}