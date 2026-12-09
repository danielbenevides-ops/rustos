//! Braille types and data structures

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Braille cell
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrailleCell {
    /// Dot pattern (8 dots)
    pub dots: u8,
}

impl BrailleCell {
    /// Create empty cell
    pub fn empty() -> Self {
        Self { dots: 0 }
    }

    /// Create cell from dots
    pub fn from_dots(dots: u8) -> Self {
        Self { dots }
    }

    /// Check if dot is raised
    pub fn dot(&self, index: u8) -> bool {
        (self.dots & (1 << index)) != 0
    }

    /// Set dot
    pub fn set_dot(&mut self, index: u8, raised: bool) {
        if raised {
            self.dots |= 1 << index;
        } else {
            self.dots &= !(1 << index);
        }
    }
}

/// Braille display status
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrailleDisplayStatus {
    /// Whether display is connected
    pub connected: bool,
    /// Device name
    pub device: Option<String>,
    /// Number of cells
    pub cells: u32,
    /// Current content
    pub content: Vec<BrailleCell>,
    /// Cursor position
    pub cursor_position: Option<u32>,
    /// Cursor visible
    pub cursor_visible: bool,
    /// Translation table
    pub table: String,
    /// Contracted braille
    pub contracted: bool,
}

/// Braille event
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BrailleEvent {
    /// Display connected
    Connected { device: String, cells: u32 },
    /// Display disconnected
    Disconnected,
    /// Content updated
    ContentUpdated { content: Vec<BrailleCell> },
    /// Cursor moved
    CursorMoved { position: u32 },
    /// Cursor routing key pressed
    CursorRoutingPressed { cell: u32 },
    /// Key pressed
    KeyPressed { key: BrailleKey },
    /// Settings changed
    SettingsChanged,
    /// Error occurred
    Error(String),
}

/// Braille key
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BrailleKey {
    /// Dot 1
    Dot1,
    /// Dot 2
    Dot2,
    /// Dot 3
    Dot3,
    /// Dot 4
    Dot4,
    /// Dot 5
    Dot5,
    /// Dot 6
    Dot6,
    /// Dot 7
    Dot7,
    /// Dot 8
    Dot8,
    /// Space
    Space,
    /// Left scroll
    LeftScroll,
    /// Right scroll
    RightScroll,
    /// Up scroll
    UpScroll,
    /// Down scroll
    DownScroll,
    /// Cursor routing
    CursorRouting(u32),
    /// Function key
    Function(u8),
    /// Custom
    Custom(u8),
}

/// Braille translation table
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrailleTable {
    /// Table name
    pub name: String,
    /// Language
    pub language: String,
    /// Character to dots mapping
    pub char_map: HashMap<char, u8>,
    /// Contraction rules
    pub contractions: HashMap<String, Vec<u8>>,
    /// Is contracted
    pub contracted: bool,
}

/// Keybinding for braille
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrailleKeybinding {
    /// Action ID
    pub id: String,
    /// Human-readable name
    pub name: String,
    /// Description
    pub description: String,
    /// Key combination
    pub keys: KeyCombination,
    /// Action handler
    pub handler: BrailleActionHandler,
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

/// Braille action handler
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BrailleActionHandler {
    ToggleBraille,
    EnableBraille,
    DisableBraille,
    NextTable,
    PreviousTable,
    SetTable(String),
    ToggleContracted,
    ToggleCursor,
    IncreaseCursorBlink,
    DecreaseCursorBlink,
    ScrollLeft,
    ScrollRight,
    ScrollUp,
    ScrollDown,
    RouteCursor(u32),
    Custom(String),
}