//! High contrast types and data structures

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// High contrast theme
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HighContrastTheme {
    /// Theme name
    pub name: String,
    /// Theme variant
    pub variant: ThemeVariant,
    /// Color palette
    pub palette: ColorPalette,
    /// CSS variables
    pub css_variables: HashMap<String, String>,
    /// GTK-specific settings
    pub gtk: Option<GtkThemeSettings>,
    /// Qt-specific settings
    pub qt: Option<QtThemeSettings>,
    /// Wayland-specific settings
    pub wayland: Option<WaylandThemeSettings>,
}

/// Theme variant
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeVariant {
    Standard,
    Inverse,
    LargePrint,
    Custom,
}

/// Color palette
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColorPalette {
    /// Background color
    pub background: Color,
    /// Foreground (text) color
    pub foreground: Color,
    /// Primary accent color
    pub primary: Color,
    /// Secondary accent color
    pub secondary: Color,
    /// Success color
    pub success: Color,
    /// Warning color
    pub warning: Color,
    /// Error color
    pub error: Color,
    /// Border color
    pub border: Color,
    /// Focus color
    pub focus: Color,
    /// Selection color
    pub selection: Color,
    /// Disabled color
    pub disabled: Color,
    /// Link color
    pub link: Color,
    /// Visited link color
    pub visited_link: Color,
}

/// Color representation
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Color {
    Hex(String),
    Rgb { r: u8, g: u8, b: u8 },
    Rgba { r: u8, g: u8, b: u8, a: f32 },
    Hsl { h: u16, s: u8, l: u8 },
    Hsla { h: u16, s: u8, l: u8, a: f32 },
    Named(String),
}

impl Color {
    /// Convert to hex string
    pub fn to_hex(&self) -> String {
        match self {
            Color::Hex(s) => s.clone(),
            Color::Rgb { r, g, b } => format!("#{:02x}{:02x}{:02x}", r, g, b),
            Color::Rgba { r, g, b, a } => format!("#{:02x}{:02x}{:02x}{:02x}", r, g, b, (a * 255.0) as u8),
            Color::Hsl { h, s, l } => hsl_to_hex(*h, *s, *l),
            Color::Hsla { h, s, l, a } => format!("{}#{:02x}", hsl_to_hex(*h, *s, *l), (a * 255.0) as u8),
            Color::Named(name) => named_color_to_hex(name),
        }
    }

    /// Convert to RGB tuple
    pub fn to_rgb(&self) -> (u8, u8, u8) {
        match self {
            Color::Hex(s) => hex_to_rgb(s),
            Color::Rgb { r, g, b } => (*r, *g, *b),
            Color::Rgba { r, g, b, .. } => (*r, *g, *b),
            Color::Hsl { h, s, l } => hsl_to_rgb(*h, *s, *l),
            Color::Hsla { h, s, l, .. } => hsl_to_rgb(*h, *s, *l),
            Color::Named(name) => named_color_to_rgb(name),
        }
    }
}

fn hex_to_rgb(hex: &str) -> (u8, u8, u8) {
    let hex = hex.trim_start_matches('#');
    if hex.len() == 6 {
        let r = u8::from_str_radix(&hex[0..2], 16).unwrap_or(0);
        let g = u8::from_str_radix(&hex[2..4], 16).unwrap_or(0);
        let b = u8::from_str_radix(&hex[4..6], 16).unwrap_or(0);
        (r, g, b)
    } else if hex.len() == 3 {
        let r = u8::from_str_radix(&hex[0..1], 16).unwrap_or(0) * 17;
        let g = u8::from_str_radix(&hex[1..2], 16).unwrap_or(0) * 17;
        let b = u8::from_str_radix(&hex[2..3], 16).unwrap_or(0) * 17;
        (r, g, b)
    } else {
        (0, 0, 0)
    }
}

fn hsl_to_rgb(h: u16, s: u8, l: u8) -> (u8, u8, u8) {
    let h = h as f32 / 360.0;
    let s = s as f32 / 100.0;
    let l = l as f32 / 100.0;
    
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h * 6.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    
    let (r, g, b) = if h < 1.0/6.0 {
        (c, x, 0.0)
    } else if h < 2.0/6.0 {
        (x, c, 0.0)
    } else if h < 3.0/6.0 {
        (0.0, c, x)
    } else if h < 4.0/6.0 {
        (0.0, x, c)
    } else if h < 5.0/6.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    
    (
        ((r + m) * 255.0).round() as u8,
        ((g + m) * 255.0).round() as u8,
        ((b + m) * 255.0).round() as u8,
    )
}

fn hsl_to_hex(h: u16, s: u8, l: u8) -> String {
    let (r, g, b) = hsl_to_rgb(h, s, l);
    format!("#{:02x}{:02x}{:02x}", r, g, b)
}

fn named_color_to_hex(name: &str) -> String {
    match name.to_lowercase().as_str() {
        "black" => "#000000".to_string(),
        "white" => "#ffffff".to_string(),
        "red" => "#ff0000".to_string(),
        "green" => "#00ff00".to_string(),
        "blue" => "#0000ff".to_string(),
        "yellow" => "#ffff00".to_string(),
        "cyan" => "#00ffff".to_string(),
        "magenta" => "#ff00ff".to_string(),
        "gray" | "grey" => "#808080".to_string(),
        "silver" => "#c0c0c0".to_string(),
        "maroon" => "#800000".to_string(),
        "olive" => "#808000".to_string(),
        "lime" => "#00ff00".to_string(),
        "teal" => "#008080".to_string(),
        "navy" => "#000080".to_string(),
        "purple" => "#800080".to_string(),
        "orange" => "#ffa500".to_string(),
        "transparent" => "#00000000".to_string(),
        _ => "#000000".to_string(),
    }
}

fn named_color_to_rgb(name: &str) -> (u8, u8, u8) {
    hex_to_rgb(&named_color_to_hex(name))
}

/// GTK theme settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GtkThemeSettings {
    /// Theme name
    pub theme_name: String,
    /// Icon theme
    pub icon_theme: Option<String>,
    /// Cursor theme
    pub cursor_theme: Option<String>,
    /// Font name
    pub font_name: Option<String>,
    /// Font size
    pub font_size: Option<i32>,
    /// Custom CSS
    pub custom_css: Option<String>,
}

/// Qt theme settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QtThemeSettings {
    /// Style name
    pub style: String,
    /// Palette
    pub palette: Option<QtPalette>,
    /// Font
    pub font: Option<String>,
    /// Custom stylesheet
    pub stylesheet: Option<String>,
}

/// Qt palette
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QtPalette {
    pub window: Color,
    pub window_text: Color,
    pub base: Color,
    pub alternate_base: Color,
    pub tool_tip_base: Color,
    pub tool_tip_text: Color,
    pub text: Color,
    pub button: Color,
    pub button_text: Color,
    pub bright_text: Color,
    pub light: Color,
    pub midlight: Color,
    pub dark: Color,
    pub mid: Color,
    pub shadow: Color,
    pub highlight: Color,
    pub highlighted_text: Color,
    pub link: Color,
    pub link_visited: Color,
}

/// Wayland theme settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaylandThemeSettings {
    /// Compositor theme
    pub compositor_theme: Option<String>,
    /// Decoration theme
    pub decoration_theme: Option<String>,
    /// Layer shell theme
    pub layer_shell_theme: Option<String>,
    /// Custom CSS
    pub custom_css: Option<String>,
}

/// High contrast status
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HighContrastStatus {
    /// Whether high contrast is enabled
    pub enabled: bool,
    /// Current theme
    pub current_theme: String,
    /// Available themes
    pub available_themes: Vec<String>,
    /// GTK status
    pub gtk_enabled: bool,
    /// Qt status
    pub qt_enabled: bool,
    /// Wayland status
    pub wayland_enabled: bool,
}

/// High contrast event
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum HighContrastEvent {
    /// Theme changed
    ThemeChanged { old: String, new: String },
    /// Enabled/disabled
    Toggled { enabled: bool },
    /// Theme added
    ThemeAdded { name: String },
    /// Theme removed
    ThemeRemoved { name: String },
    /// Settings changed
    SettingsChanged,
    /// Error occurred
    Error(String),
}

/// Keybinding for high contrast
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HighContrastKeybinding {
    /// Action ID
    pub id: String,
    /// Human-readable name
    pub name: String,
    /// Description
    pub description: String,
    /// Key combination
    pub keys: KeyCombination,
    /// Action handler
    pub handler: HighContrastActionHandler,
    /// Whether action is enabled
    pub enabled: bool,
}

/// Key combination
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct KeyCombination {
    /// Modifiers
    pub modifiers: Vec<ModifierKey>,
    /// Main key
    pub key: Key,
}

/// Modifier key
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModifierKey {
    Ctrl,
    Shift,
    Alt,
    Super,
    Hyper,
    Meta,
}

/// Key
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Key {
    Char(char),
    F(u8),
    Special(SpecialKey),
}

/// Special key
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SpecialKey {
    Enter,
    Escape,
    Tab,
    Backspace,
    Delete,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
    Up,
    Down,
    Left,
    Right,
    Space,
    CapsLock,
    NumLock,
    ScrollLock,
    PrintScreen,
    Pause,
    Menu,
}

/// High contrast action handler
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HighContrastActionHandler {
    Toggle,
    Enable,
    Disable,
    NextTheme,
    PreviousTheme,
    SetTheme(String),
    CycleVariant,
    SetVariant(ThemeVariant),
    IncreaseContrast,
    DecreaseContrast,
    Reset,
    Custom(String),
}