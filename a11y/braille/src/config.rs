//! Braille configuration

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use a11y_core::config::{WaylandConfig, KeybindingConfig};

/// Braille configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrailleConfig {
    /// Driver configuration
    pub driver: DriverConfig,
    /// BRLTTY configuration
    pub brltty: BrlttyConfig,
    /// Wayland configuration
    pub wayland: WaylandConfig,
    /// Keybinding configuration
    pub keybindings: KeybindingConfig,
    /// General settings
    pub general: GeneralConfig,
}

/// Driver configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriverConfig {
    /// Enable braille driver
    pub enabled: bool,
    /// Default device
    pub default_device: Option<String>,
    /// Available devices
    pub devices: Vec<BrailleDevice>,
    /// Auto-detect devices
    pub auto_detect: bool,
    /// Refresh rate (Hz)
    pub refresh_rate: u32,
}

impl Default for DriverConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            default_device: None,
            devices: vec![],
            auto_detect: true,
            refresh_rate: 50,
        }
    }
}

/// Braille device
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrailleDevice {
    /// Device name
    pub name: String,
    /// Device path
    pub path: String,
    /// Number of cells
    pub cells: u32,
    /// Has cursor routing
    pub cursor_routing: bool,
    /// Has status cells
    pub status_cells: bool,
    /// Vendor ID
    pub vendor_id: Option<u16>,
    /// Product ID
    pub product_id: Option<u16>,
}

/// BRLTTY configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrlttyConfig {
    /// Enable BRLTTY
    pub enabled: bool,
    /// BRLTTY socket path
    pub socket: Option<String>,
    /// BRLTTY executable path
    pub executable: Option<String>,
    /// Braille table
    pub table: String,
    /// Contracted braille
    pub contracted: bool,
    /// Show cursor
    pub show_cursor: bool,
    /// Cursor blink rate (ms)
    pub cursor_blink: u32,
    /// Wrap lines
    pub wrap_lines: bool,
    /// Show attributes
    pub show_attributes: bool,
}

impl Default for BrlttyConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            socket: None,
            executable: None,
            table: "en-us-g2.ctb".to_string(),
            contracted: true,
            show_cursor: true,
            cursor_blink: 500,
            wrap_lines: true,
            show_attributes: true,
        }
    }
}

/// General settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneralConfig {
    /// Enable braille on startup
    pub enabled: bool,
    /// Auto-start with desktop session
    pub autostart: bool,
    /// Enable debug logging
    pub debug: bool,
    /// Configuration file path
    pub config_path: Option<String>,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            autostart: true,
            debug: false,
            config_path: None,
        }
    }
}

impl Default for BrailleConfig {
    fn default() -> Self {
        Self {
            driver: DriverConfig::default(),
            brltty: BrlttyConfig::default(),
            wayland: WaylandConfig::default(),
            keybindings: KeybindingConfig::default(),
            general: GeneralConfig::default(),
        }
    }
}