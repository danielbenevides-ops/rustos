//! On-screen keyboard configuration

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use a11y_core::config::{WaylandConfig, GtkConfig, KeybindingConfig};

/// On-screen keyboard configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OnScreenKeyboardConfig {
    /// Virtual keyboard configuration
    pub virtual_keyboard: VirtualKeyboardConfig,
    /// Key handler configuration
    pub key_handler: KeyHandlerConfig,
    /// Wayland configuration
    pub wayland: WaylandConfig,
    /// GTK configuration
    pub gtk: GtkConfig,
    /// Squeekboard compatibility configuration
    pub squeekboard: SqueekboardConfig,
    /// Maliit compatibility configuration
    pub maliit: MaliitConfig,
    /// Keybinding configuration
    pub keybindings: KeybindingConfig,
    /// General settings
    pub general: GeneralConfig,
    /// Visual settings
    pub visual: VisualConfig,
    /// Layout settings
    pub layout: LayoutConfig,
}

/// Virtual keyboard configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VirtualKeyboardConfig {
    /// Enable virtual keyboard
    pub enabled: bool,
    /// Default layout
    pub default_layout: String,
    /// Available layouts
    pub layouts: Vec<String>,
    /// Key repeat delay (ms)
    pub repeat_delay: u32,
    /// Key repeat rate (ms)
    pub repeat_rate: u32,
    /// Enable key preview popup
    pub key_preview: bool,
    /// Preview delay (ms)
    pub preview_delay: u32,
    /// Haptic feedback
    pub haptic_feedback: bool,
    /// Sound feedback
    pub sound_feedback: bool,
}

impl Default for VirtualKeyboardConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            default_layout: "us".to_string(),
            layouts: vec!["us".to_string(), "us-intl".to_string(), "dvorak".to_string()],
            repeat_delay: 500,
            repeat_rate: 50,
            key_preview: true,
            preview_delay: 100,
            haptic_feedback: false,
            sound_feedback: false,
        }
    }
}

/// Key handler configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyHandlerConfig {
    /// Enable key handler
    pub enabled: bool,
    /// Handle special keys
    pub handle_special_keys: bool,
    /// Handle compose sequences
    pub handle_compose: bool,
    /// Handle dead keys
    pub handle_dead_keys: bool,
    /// Custom key mappings
    pub custom_mappings: HashMap<String, String>,
}

impl Default for KeyHandlerConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            handle_special_keys: true,
            handle_compose: true,
            handle_dead_keys: true,
            custom_mappings: HashMap::new(),
        }
    }
}

/// Squeekboard compatibility configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SqueekboardConfig {
    /// Enable Squeekboard compatibility
    pub enabled: bool,
    /// Squeekboard configuration directory
    pub config_dir: Option<String>,
    /// Use Squeekboard keybindings
    pub use_squeekboard_keybindings: bool,
    /// Migrate settings from Squeekboard
    pub migrate_settings: bool,
    /// Panel configuration
    pub panel: PanelConfig,
}

impl Default for SqueekboardConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            config_dir: None,
            use_squeekboard_keybindings: true,
            migrate_settings: true,
            panel: PanelConfig::default(),
        }
    }
}

/// Panel configuration (for Squeekboard)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PanelConfig {
    /// Panel position
    pub position: PanelPosition,
    /// Panel width (percentage)
    pub width_pct: u32,
    /// Panel height (percentage)
    pub height_pct: u32,
    /// Auto-hide panel
    pub auto_hide: bool,
    /// Hide delay (ms)
    pub hide_delay: u32,
}

impl Default for PanelConfig {
    fn default() -> Self {
        Self {
            position: PanelPosition::Bottom,
            width_pct: 100,
            height_pct: 30,
            auto_hide: true,
            hide_delay: 3000,
        }
    }
}

/// Panel position
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PanelPosition {
    Top,
    Bottom,
    Left,
    Right,
}

/// Maliit compatibility configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaliitConfig {
    /// Enable Maliit compatibility
    pub enabled: bool,
    /// Maliit configuration directory
    pub config_dir: Option<String>,
    /// Use Maliit plugins
    pub use_plugins: bool,
    /// Plugin directory
    pub plugin_dir: Option<String>,
}

impl Default for MaliitConfig {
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
    /// Enable on-screen keyboard on startup
    pub enabled: bool,
    /// Auto-show on text input focus
    pub auto_show: bool,
    /// Auto-hide on focus loss
    pub auto_hide: bool,
    /// Start minimized
    pub start_minimized: bool,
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
            auto_show: true,
            auto_hide: true,
            start_minimized: false,
            autostart: true,
            debug: false,
            config_path: None,
        }
    }
}

/// Visual settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VisualConfig {
    /// Theme
    pub theme: KeyboardTheme,
    /// Custom theme path
    pub custom_theme: Option<String>,
    /// Key size multiplier
    pub key_size: f32,
    /// Key spacing
    pub key_spacing: f32,
    /// Corner radius
    pub corner_radius: f32,
    /// Background opacity
    pub background_opacity: f32,
    /// Show key labels
    pub show_labels: bool,
    /// Show alternative keys on long press
    pub show_alternatives: bool,
    /// High contrast mode
    pub high_contrast: bool,
    /// Color scheme
    pub color_scheme: ColorScheme,
}

/// Keyboard theme
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum KeyboardTheme {
    Default,
    Dark,
    Light,
    HighContrast,
    Custom,
}

/// Color scheme
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ColorScheme {
    System,
    Light,
    Dark,
    HighContrast,
}

impl Default for VisualConfig {
    fn default() -> Self {
        Self {
            theme: KeyboardTheme::Default,
            custom_theme: None,
            key_size: 1.0,
            key_spacing: 4.0,
            corner_radius: 8.0,
            background_opacity: 0.95,
            show_labels: true,
            show_alternatives: true,
            high_contrast: false,
            color_scheme: ColorScheme::System,
        }
    }
}

/// Layout configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutConfig {
    /// Default layout
    pub default: String,
    /// Per-language layouts
    pub per_language: HashMap<String, String>,
    /// Auto-switch layout based on input language
    pub auto_switch: bool,
    /// Layout switch keybinding
    pub switch_keybinding: Option<String>,
    /// Custom layouts
    pub custom: HashMap<String, KeyLayout>,
}

/// Key layout definition
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyLayout {
    /// Layout name
    pub name: String,
    /// Layout variant
    pub variant: Option<String>,
    /// Rows of keys
    pub rows: Vec<KeyRow>,
    /// Metadata
    pub metadata: LayoutMetadata,
}

/// Key row
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyRow {
    /// Keys in this row
    pub keys: Vec<KeyDefinition>,
}

/// Key definition
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyDefinition {
    /// Key code
    pub code: String,
    /// Primary label
    pub label: String,
    /// Alternative labels (long press)
    pub alternatives: Vec<String>,
    /// Key width (relative)
    pub width: f32,
    /// Key height (relative)
    pub height: f32,
    /// Key type
    pub key_type: KeyType,
    /// Action
    pub action: KeyAction,
}

/// Key type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KeyType {
    /// Regular character key
    Character,
    /// Modifier key (shift, ctrl, etc.)
    Modifier,
    /// Special key (enter, backspace, etc.)
    Special,
    /// Function key
    Function,
    /// Navigation key
    Navigation,
    /// Symbol key
    Symbol,
    /// Numeric key
    Numeric,
    /// Space bar
    Space,
}

/// Key action
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum KeyAction {
    /// Insert character
    InsertChar(String),
    /// Insert string
    InsertString(String),
    /// Send key event
    SendKey { code: String, modifiers: Vec<String> },
    /// Set modifier state
    SetModifier { modifier: String, state: bool },
    /// Toggle modifier
    ToggleModifier(String),
    /// Switch layout
    SwitchLayout(String),
    /// Next layout
    NextLayout,
    /// Previous layout
    PreviousLayout,
    /// Show/hide keyboard
    ToggleKeyboard,
    /// Hide keyboard
    HideKeyboard,
    /// Custom action
    Custom(String),
}

/// Layout metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutMetadata {
    /// Language code
    pub language: String,
    /// Country code
    pub country: Option<String>,
    /// Layout variant
    pub variant: Option<String>,
    /// Author
    pub author: Option<String>,
    /// Version
    pub version: Option<String>,
}

impl Default for LayoutConfig {
    fn default() -> Self {
        let mut per_language = HashMap::new();
        per_language.insert("en".to_string(), "us".to_string());
        per_language.insert("de".to_string(), "de".to_string());
        per_language.insert("fr".to_string(), "fr".to_string());
        per_language.insert("es".to_string(), "es".to_string());
        per_language.insert("it".to_string(), "it".to_string());
        per_language.insert("pt".to_string(), "pt".to_string());
        per_language.insert("ru".to_string(), "ru".to_string());
        per_language.insert("ja".to_string(), "jp".to_string());
        per_language.insert("ko".to_string(), "kr".to_string());
        per_language.insert("zh".to_string(), "cn".to_string());

        Self {
            default: "us".to_string(),
            per_language,
            auto_switch: true,
            switch_keybinding: Some("Super+Space".to_string()),
            custom: HashMap::new(),
        }
    }
}

impl Default for OnScreenKeyboardConfig {
    fn default() -> Self {
        Self {
            virtual_keyboard: VirtualKeyboardConfig::default(),
            key_handler: KeyHandlerConfig::default(),
            wayland: WaylandConfig::default(),
            gtk: GtkConfig::default(),
            squeekboard: SqueekboardConfig::default(),
            maliit: MaliitConfig::default(),
            keybindings: KeybindingConfig::default(),
            general: GeneralConfig::default(),
            visual: VisualConfig::default(),
            layout: LayoutConfig::default(),
        }
    }
}