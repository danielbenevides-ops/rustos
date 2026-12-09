//! High contrast configuration

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use a11y_core::config::{GtkConfig, WaylandConfig, KeybindingConfig};

/// High contrast configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HighContrastConfig {
    /// Engine configuration
    pub engine: EngineConfig,
    /// GTK configuration
    pub gtk: GtkHighContrastConfig,
    /// Qt configuration
    pub qt: QtHighContrastConfig,
    /// Wayland configuration
    pub wayland: WaylandHighContrastConfig,
    /// Keybinding configuration
    pub keybindings: KeybindingConfig,
    /// General settings
    pub general: GeneralConfig,
}

/// Engine configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineConfig {
    /// Enable high contrast engine
    pub enabled: bool,
    /// Default theme
    pub default_theme: String,
    /// Available themes
    pub themes: Vec<String>,
    /// Auto-apply on startup
    pub auto_apply: bool,
    /// Persist theme selection
    pub persist: bool,
    /// Theme directory
    pub theme_dir: Option<String>,
    /// Custom CSS directory
    pub css_dir: Option<String>,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            default_theme: "high-contrast".to_string(),
            themes: vec![
                "high-contrast".to_string(),
                "high-contrast-inverse".to_string(),
                "high-contrast-large-print".to_string(),
            ],
            auto_apply: true,
            persist: true,
            theme_dir: None,
            css_dir: None,
        }
    }
}

/// GTK high contrast configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GtkHighContrastConfig {
    /// Enable GTK high contrast
    pub enabled: bool,
    /// GTK settings
    pub gtk: GtkConfig,
    /// Theme variant
    pub variant: GtkThemeVariant,
    /// Custom GTK CSS
    pub custom_css: Option<String>,
    /// Apply to all GTK apps
    pub global: bool,
    /// Override application themes
    pub override_apps: bool,
}

/// GTK theme variant
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GtkThemeVariant {
    /// Standard high contrast
    Standard,
    /// Inverse (dark on light)
    Inverse,
    /// Large print
    LargePrint,
    /// Custom
    Custom,
}

impl Default for GtkHighContrastConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            gtk: GtkConfig::default(),
            variant: GtkThemeVariant::Standard,
            custom_css: None,
            global: true,
            override_apps: true,
        }
    }
}

/// Qt high contrast configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QtHighContrastConfig {
    /// Enable Qt high contrast
    pub enabled: bool,
    /// Theme variant
    pub variant: QtThemeVariant,
    /// Custom Qt stylesheet
    pub custom_stylesheet: Option<String>,
    /// Apply to all Qt apps
    pub global: bool,
    /// Use palette-based theming
    pub use_palette: bool,
    /// Force raster paint engine
    pub force_raster: bool,
}

/// Qt theme variant
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum QtThemeVariant {
    /// Standard high contrast
    Standard,
    /// Inverse
    Inverse,
    /// Large print
    LargePrint,
    /// Windows high contrast compatible
    WindowsCompatible,
    /// Custom
    Custom,
}

impl Default for QtHighContrastConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            variant: QtThemeVariant::Standard,
            custom_stylesheet: None,
            global: true,
            use_palette: true,
            force_raster: false,
        }
    }
}

/// Wayland high contrast configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaylandHighContrastConfig {
    /// Enable Wayland high contrast
    pub enabled: bool,
    /// Wayland settings
    pub wayland: WaylandConfig,
    /// Apply to compositor decorations
    pub decorator: bool,
    /// Apply to layer shell surfaces
    pub layer_shell: bool,
    /// Custom compositor CSS
    pub custom_css: Option<String>,
}

impl Default for WaylandHighContrastConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            wayland: WaylandConfig::default(),
            decorator: true,
            layer_shell: true,
            custom_css: None,
        }
    }
}

/// General settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneralConfig {
    /// Enable high contrast on startup
    pub enabled: bool,
    /// Auto-toggle based on time
    pub auto_toggle: bool,
    /// Day theme
    pub day_theme: String,
    /// Night theme
    pub night_theme: String,
    /// Toggle keybinding
    pub toggle_keybinding: Option<String>,
    /// Enable debug logging
    pub debug: bool,
    /// Configuration file path
    pub config_path: Option<String>,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            auto_toggle: false,
            day_theme: "high-contrast".to_string(),
            night_theme: "high-contrast-inverse".to_string(),
            toggle_keybinding: Some("Super+Alt+H".to_string()),
            debug: false,
            config_path: None,
        }
    }
}

impl Default for HighContrastConfig {
    fn default() -> Self {
        Self {
            engine: EngineConfig::default(),
            gtk: GtkHighContrastConfig::default(),
            qt: QtHighContrastConfig::default(),
            wayland: WaylandHighContrastConfig::default(),
            keybindings: KeybindingConfig::default(),
            general: GeneralConfig::default(),
        }
    }
}