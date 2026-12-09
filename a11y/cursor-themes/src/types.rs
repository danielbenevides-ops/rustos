//! Cursor theme types and data structures

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use a11y_core::types::{Point, Rectangle};

/// Cursor theme
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CursorTheme {
    /// Theme name
    pub name: String,
    /// Theme comment/description
    pub comment: Option<String>,
    /// Inherits from another theme
    pub inherits: Option<String>,
    /// Cursors in this theme
    pub cursors: HashMap<String, CursorInfo>,
    /// Default cursor size
    pub default_size: u32,
    /// Available sizes
    pub sizes: Vec<u32>,
}

/// Cursor info
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CursorInfo {
    /// Cursor name
    pub name: String,
    /// Cursor size
    pub size: u32,
    /// Hotspot X
    pub hotspot_x: u32,
    /// Hotspot Y
    pub hotspot_y: u32,
    /// Frame delay (for animated cursors)
    pub delay: u32,
    /// Image data (PNG)
    pub image_data: Option<Vec<u8>>,
    /// Image width
    pub width: u32,
    /// Image height
    pub height: u32,
}

/// Cursor shape
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CursorShape {
    /// Default arrow
    Default,
    /// Context menu
    ContextMenu,
    /// Help
    Help,
    /// Pointer (hand)
    Pointer,
    /// Progress
    Progress,
    /// Wait
    Wait,
    /// Cell
    Cell,
    /// Crosshair
    Crosshair,
    /// Text (I-beam)
    Text,
    /// Vertical text
    VerticalText,
    /// Alias
    Alias,
    /// Copy
    Copy,
    /// Move
    Move,
    /// No drop
    NoDrop,
    /// Not allowed
    NotAllowed,
    /// Grab
    Grab,
    /// Grabbing
    Grabbing,
    /// All scroll
    AllScroll,
    /// Column resize
    ColResize,
    /// Row resize
    RowResize,
    /// North resize
    NResize,
    /// East resize
    EResize,
    /// South resize
    SResize,
    /// West resize
    WResize,
    /// Northeast resize
    NeResize,
    /// Northwest resize
    NwResize,
    /// Southeast resize
    SeResize,
    /// Southwest resize
    SwResize,
    /// North-South resize
    NsResize,
    /// East-West resize
    EwResize,
    /// Northeast-Southwest resize
    NeswResize,
    /// Northwest-Southeast resize
    NwseResize,
    /// Zoom in
    ZoomIn,
    /// Zoom out
    ZoomOut,
    /// Custom
    Custom(String),
}

/// Standard cursor names (X11/Wayland standard)
pub mod standard_cursors {
    pub const DEFAULT: &str = "default";
    pub const CONTEXT_MENU: &str = "context-menu";
    pub const HELP: &str = "help";
    pub const POINTER: &str = "pointer";
    pub const PROGRESS: &str = "progress";
    pub const WAIT: &str = "wait";
    pub const CELL: &str = "cell";
    pub const CROSSHAIR: &str = "crosshair";
    pub const TEXT: &str = "text";
    pub const VERTICAL_TEXT: &str = "vertical-text";
    pub const ALIAS: &str = "alias";
    pub const COPY: &str = "copy";
    pub const MOVE: &str = "move";
    pub const NO_DROP: &str = "no-drop";
    pub const NOT_ALLOWED: &str = "not-allowed";
    pub const GRAB: &str = "grab";
    pub const GRABBING: &str = "grabbing";
    pub const ALL_SCROLL: &str = "all-scroll";
    pub const COL_RESIZE: &str = "col-resize";
    pub const ROW_RESIZE: &str = "row-resize";
    pub const N_RESIZE: &str = "n-resize";
    pub const E_RESIZE: &str = "e-resize";
    pub const S_RESIZE: &str = "s-resize";
    pub const W_RESIZE: &str = "w-resize";
    pub const NE_RESIZE: &str = "ne-resize";
    pub const NW_RESIZE: &str = "nw-resize";
    pub const SE_RESIZE: &str = "se-resize";
    pub const SW_RESIZE: &str = "sw-resize";
    pub const NS_RESIZE: &str = "ns-resize";
    pub const EW_RESIZE: &str = "ew-resize";
    pub const NESW_RESIZE: &str = "nesw-resize";
    pub const NWSE_RESIZE: &str = "nwse-resize";
    pub const ZOOM_IN: &str = "zoom-in";
    pub const ZOOM_OUT: &str = "zoom-out";
}

/// Cursor theme status
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CursorThemeStatus {
    /// Current theme name
    pub theme: String,
    /// Current cursor size
    pub size: u32,
    /// Available themes
    pub available_themes: Vec<String>,
    /// Available sizes
    pub available_sizes: Vec<u32>,
    /// GTK applied
    pub gtk_applied: bool,
    /// Wayland applied
    pub wayland_applied: bool,
}

/// Cursor theme event
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CursorThemeEvent {
    /// Theme changed
    ThemeChanged { old: String, new: String },
    /// Size changed
    SizeChanged { old: u32, new: u32 },
    /// Theme loaded
    ThemeLoaded { name: String },
    /// Theme error
    ThemeError { name: String, error: String },
    /// Settings changed
    SettingsChanged,
}

/// Keybinding for cursor themes
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CursorThemeKeybinding {
    /// Action ID
    pub id: String,
    /// Human-readable name
    pub name: String,
    /// Description
    pub description: String,
    /// Key combination
    pub keys: KeyCombination,
    /// Action handler
    pub handler: CursorThemeActionHandler,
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

/// Cursor theme action handler
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CursorThemeActionHandler {
    NextTheme,
    PreviousTheme,
    SetTheme(String),
    IncreaseSize,
    DecreaseSize,
    SetSize(u32),
    ResetSize,
    ResetTheme,
    ToggleLargeCursor,
    Custom(String),
}