//! Cursor theme configuration

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use a11y_core::config::{GtkConfig, WaylandConfig, KeybindingConfig};

/// Cursor theme configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CursorThemeConfig {
    /// Manager configuration
    pub manager: ManagerConfig,
    /// GTK configuration
    pub gtk: GtkCursorConfig,
    /// Wayland configuration
    pub wayland: WaylandCursorConfig,
    /// Keybinding configuration
    pub keybindings: KeybindingConfig,
    /// General settings
    pub general: GeneralConfig,
}

/// Manager configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManagerConfig {
    /// Enable cursor manager
    pub enabled: bool,
    /// Default theme
    pub default_theme: String,
    /// Default cursor size
    pub default_size: u32,
    /// Available themes
    pub themes: Vec<String>,
    /// Theme directories
    pub theme_dirs: Vec<String>,
    /// Auto-load system themes
    pub auto_load_system: bool,
    /// Scale factor for HiDPI
    pub scale_factor: f32,
    /// Fallback theme
    pub fallback_theme: String,
}

impl Default for ManagerConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            default_theme: "DMZ-White".to_string(),
            default_size: 24,
            themes: vec![
                "DMZ-White".to_string(),
                "DMZ-Black".to_string(),
                "Adwaita".to_string(),
                "Breeze".to_string(),
                "Oxygen".to_string(),
                "Large".to_string(),
                "ExtraLarge".to_string(),
            ],
            theme_dirs: vec![
                "/usr/share/icons".to_string(),
                "/usr/local/share/icons".to_string(),
                "~/.icons".to_string(),
                "~/.local/share/icons".to_string(),
            ],
            auto_load_system: true,
            scale_factor: 1.0,
            fallback_theme: "DMZ-White".to_string(),
        }
    }
}

/// GTK cursor configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GtkCursorConfig {
    /// Enable GTK cursor theme
    pub enabled: bool,
    /// GTK settings
    pub gtk: GtkConfig,
    /// Cursor theme name
    pub theme: String,
    /// Cursor size
    pub size: u32,
    /// Apply globally
    pub global: bool,
}

impl Default for GtkCursorConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            gtk: GtkConfig::default(),
            theme: "DMZ-White".to_string(),
            size: 24,
            global: true,
        }
    }
}

/// Wayland cursor configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaylandCursorConfig {
    /// Enable Wayland cursor theme
    pub enabled: bool,
    /// Wayland settings
    pub wayland: WaylandConfig,
    /// Cursor theme name
    pub theme: String,
    /// Cursor size
    pub size: u32,
    /// Apply to all Wayland surfaces
    pub global: bool,
}

impl Default for WaylandCursorConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            wayland: WaylandConfig::default(),
            theme: "DMZ-White".to_string(),
            size: 24,
            global: true,
        }
    }
}

/// General settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneralConfig {
    /// Enable cursor themes on startup
    pub enabled: bool,
    /// Auto-scale for HiDPI
    pub auto_scale: bool,
    /// Minimum cursor size
    pub min_size: u32,
    /// Maximum cursor size
    pub max_size: u32,
    /// Size step
    pub size_step: u32,
    /// Enable debug logging
    pub debug: bool,
    /// Configuration file path
    pub config_path: Option<String>,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            auto_scale: true,
            min_size: 16,
            max_size: 96,
            size_step: 4,
            debug: false,
            config_path: None,
        }
    }
}

impl Default for CursorThemeConfig {
    fn default() -> Self {
        Self {
            manager: ManagerConfig::default(),
            gtk: GtkCursorConfig::default(),
            wayland: WaylandCursorConfig::default(),
            keybindings: KeybindingConfig::default(),
            general: GeneralConfig::default(),
        }
    }
}