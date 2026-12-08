//! Magnifier types and data structures

use serde::{Deserialize, Serialize};
use a11y_core::types::{Point, Rectangle};

/// Magnifier state
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MagnifierState {
    /// Magnifier is off
    Disabled,
    /// Magnifier is on
    Enabled,
    /// Magnifier is transitioning
    Transitioning,
}

/// Magnifier mode
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MagnifierMode {
    /// Full screen magnification
    Fullscreen,
    /// Lens magnification (follows cursor)
    Lens,
    /// Docked magnification (fixed area)
    Docked,
    /// Custom region
    Custom,
}

/// Magnifier status
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MagnifierStatus {
    /// Current state
    pub state: MagnifierState,
    /// Current mode
    pub mode: MagnifierMode,
    /// Current zoom level
    pub zoom: f32,
    /// Target zoom level (during animation)
    pub target_zoom: f32,
    /// Source region being magnified
    pub source_region: Rectangle,
    /// Destination region (magnifier window)
    pub dest_region: Rectangle,
    /// Current mode-specific settings
    pub mode_settings: ModeSettings,
    /// Visual settings
    pub visual: crate::config::VisualConfig,
}

/// Mode-specific settings
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "lowercase")]
pub enum ModeSettings {
    /// Fullscreen settings
    Fullscreen {
        /// Follow cursor
        follow_cursor: bool,
    },
    /// Lens settings
    Lens {
        /// Lens width
        width: u32,
        /// Lens height
        height: u32,
        /// Lens shape
        shape: LensShape,
    },
    /// Docked settings
    Docked {
        /// Dock position
        position: DockPosition,
        /// Dock width
        width: u32,
        /// Dock height
        height: u32,
    },
    /// Custom settings
    Custom {
        /// Source region
        source: Rectangle,
        /// Destination region
        dest: Rectangle,
    },
}

/// Lens shape
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LensShape {
    /// Rectangular
    Rectangle,
    /// Circular
    Circle,
    /// Rounded rectangle
    Rounded,
}

/// Dock position
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DockPosition {
    /// Top
    Top,
    /// Bottom
    Bottom,
    /// Left
    Left,
    /// Right
    Right,
    /// Top-left
    TopLeft,
    /// Top-right
    TopRight,
    /// Bottom-left
    BottomLeft,
    /// Bottom-right
    BottomRight,
}

/// Magnifier event
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MagnifierEvent {
    /// Zoom changed
    ZoomChanged { old: f32, new: f32 },
    /// Mode changed
    ModeChanged { old: MagnifierMode, new: MagnifierMode },
    /// State changed
    StateChanged { old: MagnifierState, new: MagnifierState },
    /// Source region changed
    RegionChanged { region: Rectangle },
    /// Settings changed
    SettingsChanged,
    /// Error occurred
    Error(String),
}

/// Keybinding action for magnifier
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MagnifierKeybinding {
    /// Action ID
    pub id: String,
    /// Human-readable name
    pub name: String,
    /// Description
    pub description: String,
    /// Key combination
    pub keys: KeyCombination,
    /// Action handler
    pub handler: MagnifierActionHandler,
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
    /// Control
    Ctrl,
    /// Shift
    Shift,
    /// Alt
    Alt,
    /// Super/Windows/Command
    Super,
    /// Hyper
    Hyper,
    /// Meta
    Meta,
}

/// Key
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Key {
    /// Character key
    Char(char),
    /// Function key
    F(u8),
    /// Special key
    Special(SpecialKey),
}

/// Special key
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SpecialKey {
    /// Enter
    Enter,
    /// Escape
    Escape,
    /// Tab
    Tab,
    /// Backspace
    Backspace,
    /// Delete
    Delete,
    /// Insert
    Insert,
    /// Home
    Home,
    /// End
    End,
    /// Page Up
    PageUp,
    /// Page Down
    PageDown,
    /// Arrow Up
    Up,
    /// Arrow Down
    Down,
    /// Arrow Left
    Left,
    /// Arrow Right
    Right,
    /// Space
    Space,
    /// Plus/Equals
    Plus,
    /// Minus
    Minus,
    /// Caps Lock
    CapsLock,
    /// Num Lock
    NumLock,
    /// Scroll Lock
    ScrollLock,
    /// Print Screen
    PrintScreen,
    /// Pause
    Pause,
    /// Menu
    Menu,
}

/// Magnifier action handler
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MagnifierActionHandler {
    /// Toggle magnifier
    Toggle,
    /// Zoom in
    ZoomIn,
    /// Zoom out
    ZoomOut,
    /// Reset zoom
    ResetZoom,
    /// Set zoom level
    SetZoom(f32),
    /// Toggle fullscreen mode
    ToggleFullscreen,
    /// Toggle lens mode
    ToggleLens,
    /// Toggle docked mode
    ToggleDocked,
    /// Cycle modes
    CycleMode,
    /// Toggle follow cursor
    ToggleFollowCursor,
    /// Toggle follow focus
    ToggleFollowFocus,
    /// Toggle crosshair
    ToggleCrosshair,
    /// Toggle color filter
    ToggleColorFilter,
    /// Cycle color filters
    CycleColorFilter,
    /// Increase contrast
    IncreaseContrast,
    /// Decrease contrast
    DecreaseContrast,
    /// Increase brightness
    IncreaseBrightness,
    /// Decrease brightness
    DecreaseBrightness,
    /// Show/hide magnifier window
    ToggleWindow,
    /// Move magnifier window
    MoveWindow { x: i32, y: i32 },
    /// Resize magnifier window
    ResizeWindow { width: u32, height: u32 },
    /// Reset to defaults
    Reset,
    /// Custom command
    Custom(String),
}

/// Shader uniform data
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct ShaderUniforms {
    /// Zoom factor
    pub zoom: f32,
    /// Source region (normalized)
    pub source_region: [f32; 4], // x, y, width, height
    /// Destination region (normalized)
    pub dest_region: [f32; 4],
    /// Color matrix (20 floats for 4x5 matrix)
    pub color_matrix: [f32; 20],
    /// Contrast
    pub contrast: f32,
    /// Brightness
    pub brightness: f32,
    /// Invert flag
    pub invert: u32,
    /// Crosshair position (normalized)
    pub crosshair_pos: [f32; 2],
    /// Crosshair size (normalized)
    pub crosshair_size: f32,
    /// Crosshair color
    pub crosshair_color: [f32; 4],
    /// Show crosshair flag
    pub show_crosshair: u32,
    /// Border width (normalized)
    pub border_width: f32,
    /// Border color
    pub border_color: [f32; 4],
    /// Show border flag
    pub show_border: u32,
}

impl Default for ShaderUniforms {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            source_region: [0.0, 0.0, 1.0, 1.0],
            dest_region: [0.0, 0.0, 1.0, 1.0],
            color_matrix: [
                1.0, 0.0, 0.0, 0.0, 0.0,
                0.0, 1.0, 0.0, 0.0, 0.0,
                0.0, 0.0, 1.0, 0.0, 0.0,
                0.0, 0.0, 0.0, 1.0, 0.0,
            ],
            contrast: 1.0,
            brightness: 1.0,
            invert: 0,
            crosshair_pos: [0.5, 0.5],
            crosshair_size: 0.05,
            crosshair_color: [1.0, 1.0, 1.0, 1.0],
            show_crosshair: 0,
            border_width: 0.01,
            border_color: [0.0, 0.5, 1.0, 1.0],
            show_border: 1,
        }
    }
}