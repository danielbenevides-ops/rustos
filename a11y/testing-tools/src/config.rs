//! Testing tools configuration

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use a11y_core::config::{WaylandConfig, KeybindingConfig};

/// Testing tools configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestingToolsConfig {
    /// Inspector configuration
    pub inspector: InspectorConfig,
    /// Event monitor configuration
    pub event_monitor: EventMonitorConfig,
    /// Tree inspector configuration
    pub tree_inspector: TreeInspectorConfig,
    /// Automated testing configuration
    pub automated: AutomatedTestingConfig,
    /// Wayland configuration
    pub wayland: WaylandConfig,
    /// Accerciser compatibility
    pub accerciser: AccerciserConfig,
    /// Keybinding configuration
    pub keybindings: KeybindingConfig,
    /// General settings
    pub general: GeneralConfig,
}

/// Inspector configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InspectorConfig {
    /// Enable inspector
    pub enabled: bool,
    /// Show all objects
    pub show_all: bool,
    /// Highlight focused object
    pub highlight_focus: bool,
    /// Show object properties
    pub show_properties: bool,
    /// Show object relations
    pub show_relations: bool,
    /// Auto-refresh interval (ms)
    pub auto_refresh: u32,
}

impl Default for InspectorConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            show_all: true,
            highlight_focus: true,
            show_properties: true,
            show_relations: false,
            auto_refresh: 1000,
        }
    }
}

/// Event monitor configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventMonitorConfig {
    /// Enable event monitor
    pub enabled: bool,
    /// Event types to monitor
    pub event_types: Vec<String>,
    /// Filter by application
    pub app_filter: Option<String>,
    /// Buffer size
    pub buffer_size: usize,
    /// Log to file
    pub log_file: Option<String>,
}

impl Default for EventMonitorConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            event_types: vec![
                "focus".to_string(),
                "state-change".to_string(),
                "property-change".to_string(),
                "children-changed".to_string(),
                "text-changed".to_string(),
                "selection".to_string(),
            ],
            app_filter: None,
            buffer_size: 10000,
            log_file: None,
        }
    }
}

/// Tree inspector configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TreeInspectorConfig {
    /// Enable tree inspector
    pub enabled: bool,
    /// Max depth
    pub max_depth: usize,
    /// Show invisible objects
    pub show_invisible: bool,
    /// Show offscreen objects
    pub show_offscreen: bool,
    /// Expand all by default
    pub expand_all: bool,
}

impl Default for TreeInspectorConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            max_depth: 10,
            show_invisible: false,
            show_offscreen: false,
            expand_all: false,
        }
    }
}

/// Automated testing configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutomatedTestingConfig {
    /// Enable automated testing
    pub enabled: bool,
    /// Test suite directory
    pub test_dir: Option<String>,
    /// Run on startup
    pub run_on_startup: bool,
    /// Report format
    pub report_format: ReportFormat,
    /// Output directory
    pub output_dir: Option<String>,
}

impl Default for AutomatedTestingConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            test_dir: None,
            run_on_startup: false,
            report_format: ReportFormat::Json,
            output_dir: None,
        }
    }
}

/// Report format
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReportFormat {
    Json,
    Xml,
    Html,
    Junit,
}

/// Accerciser compatibility configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccerciserConfig {
    /// Enable Accerciser compatibility
    pub enabled: bool,
    /// Accerciser configuration directory
    pub config_dir: Option<String>,
    /// Use Accerciser plugins
    pub use_plugins: bool,
    /// Plugin directory
    pub plugin_dir: Option<String>,
}

impl Default for AccerciserConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            config_dir: None,
            use_plugins: true,
            plugin_dir: None,
        }
    }
}

/// General settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneralConfig {
    /// Enable testing tools on startup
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

impl Default for TestingToolsConfig {
    fn default() -> Self {
        Self {
            inspector: InspectorConfig::default(),
            event_monitor: EventMonitorConfig::default(),
            tree_inspector: TreeInspectorConfig::default(),
            automated: AutomatedTestingConfig::default(),
            wayland: WaylandConfig::default(),
            accerciser: AccerciserConfig::default(),
            keybindings: KeybindingConfig::default(),
            general: GeneralConfig::default(),
        }
    }
}