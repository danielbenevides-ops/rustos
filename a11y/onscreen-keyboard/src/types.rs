//! On-screen keyboard types and data structures

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use a11y_core::types::{Point, Rectangle};

/// Keyboard state
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KeyboardState {
    /// Keyboard is hidden
    Hidden,
    /// Keyboard is showing
    Showing,
    /// Keyboard is visible
    Visible,
    /// Keyboard is hiding
    Hiding,
}

/// Keyboard status
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyboardStatus {
    /// Current state
    pub state: KeyboardState,
    /// Current layout
    pub layout: String,
    /// Available layouts
    pub available_layouts: Vec<String>,
    /// Active modifiers
    pub modifiers: Vec<String>,
    /// Keyboard bounds
    pub bounds: Option<Rectangle>,
    /// Input rectangle (area to avoid)
    pub input_rectangle: Option<Rectangle>,
    /// Panel position
    pub panel_position: PanelPosition,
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

/// Keyboard event
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum KeyboardEvent {
    /// Key pressed
    KeyPressed { key: KeyEvent },
    /// Key released
    KeyReleased { key: KeyEvent },
    /// Key repeat
    KeyRepeat { key: KeyEvent },
    /// Modifier changed
    ModifierChanged { modifier: String, active: bool },
    /// Layout changed
    LayoutChanged { old: String, new: String },
    /// State changed
    StateChanged { old: KeyboardState, new: KeyboardState },
    /// Bounds changed
    BoundsChanged { bounds: Rectangle },
    /// Input rectangle changed
    InputRectangleChanged { rect: Rectangle },
    /// Panel position changed
    PanelPositionChanged { position: PanelPosition },
    /// Error occurred
    Error(String),
}

/// Key event
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyEvent {
    /// Key code
    pub code: String,
    /// Key label
    pub label: String,
    /// Modifiers active
    pub modifiers: Vec<String>,
    /// Key type
    pub key_type: KeyType,
    /// Is repeat
    pub is_repeat: bool,
    /// Timestamp
    pub timestamp: u64,
}

/// Key type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KeyType {
    Character,
    Modifier,
    Special,
    Function,
    Navigation,
    Symbol,
    Numeric,
    Space,
}

/// Virtual keyboard protocol message
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum VirtualKeyboardMessage {
    /// Show keyboard
    Show { layout: Option<String> },
    /// Hide keyboard
    Hide,
    /// Set layout
    SetLayout { layout: String },
    /// Set input rectangle
    SetInputRectangle { rectangle: Rectangle },
    /// Set panel position
    SetPanelPosition { position: PanelPosition },
    /// Key event from compositor
    KeyEvent { event: KeyEvent },
    /// Modifiers changed
    ModifiersChanged { modifiers: Vec<String>, layout: String },
    /// Get status
    GetStatus,
    /// Status response
    Status(KeyboardStatus),
}

/// Key layout (runtime)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeKeyLayout {
    /// Layout name
    pub name: String,
    /// Layout variant
    pub variant: Option<String>,
    /// Rows
    pub rows: Vec<RuntimeKeyRow>,
    /// Key map (code -> definition)
    pub key_map: HashMap<String, RuntimeKeyDefinition>,
}

/// Key row (runtime)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeKeyRow {
    /// Keys in this row
    pub keys: Vec<RuntimeKeyDefinition>,
}

/// Key definition (runtime)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeKeyDefinition {
    /// Key code
    pub code: String,
    /// Primary label
    pub label: String,
    /// Alternative labels
    pub alternatives: Vec<String>,
    /// Key position and size
    pub bounds: Rectangle,
    /// Key type
    pub key_type: KeyType,
    /// Action
    pub action: KeyAction,
}

/// Key action
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum KeyAction {
    InsertChar(String),
    InsertString(String),
    SendKey { code: String, modifiers: Vec<String> },
    SetModifier { modifier: String, state: bool },
    ToggleModifier(String),
    SwitchLayout(String),
    NextLayout,
    PreviousLayout,
    ToggleKeyboard,
    HideKeyboard,
    Custom(String),
}

/// Modifier state
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModifierState {
    /// Shift
    pub shift: bool,
    /// Caps lock
    pub caps_lock: bool,
    /// Control
    pub ctrl: bool,
    /// Alt
    pub alt: bool,
    /// Super/Windows/Command
    pub super_key: bool,
    /// AltGr
    pub alt_gr: bool,
    /// Custom modifiers
    pub custom: HashMap<String, bool>,
}

impl ModifierState {
    /// Check if any modifier is active
    pub fn any(&self) -> bool {
        self.shift || self.caps_lock || self.ctrl || self.alt || self.super_key || self.alt_gr || !self.custom.is_empty()
    }

    /// Get active modifiers as list
    pub fn active(&self) -> Vec<String> {
        let mut mods = Vec::new();
        if self.shift { mods.push("Shift".to_string()); }
        if self.caps_lock { mods.push("CapsLock".to_string()); }
        if self.ctrl { mods.push("Ctrl".to_string()); }
        if self.alt { mods.push("Alt".to_string()); }
        if self.super_key { mods.push("Super".to_string()); }
        if self.alt_gr { mods.push("AltGr".to_string()); }
        for (k, v) in &self.custom {
            if *v { mods.push(k.clone()); }
        }
        mods
    }
}

/// Text input protocol state
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextInputState {
    /// Current text
    pub text: String,
    /// Cursor position
    pub cursor: usize,
    /// Selection anchor
    pub anchor: Option<usize>,
    /// Input purpose
    pub purpose: InputPurpose,
    /// Input hints
    pub hints: InputHints,
    /// Preedit text (composition)
    pub preedit: Option<PreeditText>,
    /// Surrounding text
    pub surrounding: Option<SurroundingText>,
}

/// Input purpose
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum InputPurpose {
    Normal,
    Alpha,
    Digits,
    Number,
    Phone,
    Url,
    Email,
    Name,
    Password,
    Pin,
    Terminal,
}

/// Input hints
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InputHints {
    /// No hints
    pub none: bool,
    /// Completion
    pub completion: bool,
    /// Spell check
    pub spell_check: bool,
    /// No capitalization
    pub no_capitalization: bool,
    /// Lowercase
    pub lowercase: bool,
    /// Uppercase
    pub uppercase: bool,
    /// Title case
    pub title_case: bool,
    /// Hidden text
    pub hidden_text: bool,
    /// Sensitive data
    pub sensitive_data: bool,
    /// Latin script
    pub latin: bool,
    /// Multiline
    pub multiline: bool,
}

/// Preedit text (composition)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreeditText {
    /// Text
    pub text: String,
    /// Cursor position within preedit
    pub cursor: usize,
    /// Commit text on focus out
    pub commit_on_focus_out: bool,
}

/// Surrounding text
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SurroundingText {
    /// Text before cursor
    pub before: String,
    /// Text after cursor
    pub after: String,
}

/// Keyboard keybinding
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyboardKeybinding {
    /// Action ID
    pub id: String,
    /// Human-readable name
    pub name: String,
    /// Description
    pub description: String,
    /// Key combination
    pub keys: KeyCombination,
    /// Action handler
    pub handler: KeyboardActionHandler,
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

/// Keyboard action handler
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum KeyboardActionHandler {
    ToggleKeyboard,
    ShowKeyboard,
    HideKeyboard,
    NextLayout,
    PreviousLayout,
    SwitchLayout(String),
    TogglePanelPosition,
    SetPanelPosition(PanelPosition),
    ToggleTheme,
    CycleTheme,
    IncreaseKeySize,
    DecreaseKeySize,
    ResetKeySize,
    ToggleHighContrast,
    ToggleSoundFeedback,
    ToggleHapticFeedback,
    Custom(String),
}