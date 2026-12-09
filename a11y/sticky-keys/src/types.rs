//! Sticky keys types and data structures

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use a11y_core::types::{Point, Rectangle};

/// Key event
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyEvent {
    /// Key code
    pub code: String,
    /// Key name
    pub name: String,
    /// Whether key is pressed
    pub pressed: bool,
    /// Timestamp
    pub timestamp: u64,
    /// Modifiers active
    pub modifiers: Vec<String>,
    /// Is repeat
    pub is_repeat: bool,
}

/// Modifier state
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModifierState {
    /// Shift
    pub shift: ModifierStatus,
    /// Control
    pub ctrl: ModifierStatus,
    /// Alt
    pub alt: ModifierStatus,
    /// Super/Windows/Command
    pub super_key: ModifierStatus,
    /// Caps Lock
    pub caps_lock: ModifierStatus,
    /// Num Lock
    pub num_lock: ModifierStatus,
    /// Custom modifiers
    pub custom: HashMap<String, ModifierStatus>,
}

/// Modifier status
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModifierStatus {
    /// Modifier is inactive
    Inactive,
    /// Modifier is pressed (sticky)
    Pressed,
    /// Modifier is locked
    Locked,
}

/// Sticky keys status
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StickyKeysStatus {
    /// Whether sticky keys is enabled
    pub enabled: bool,
    /// Current modifier states
    pub modifiers: ModifierState,
    /// Locked modifiers
    pub locked_modifiers: Vec<String>,
    /// Pressed modifiers
    pub pressed_modifiers: Vec<String>,
}

/// Slow keys status
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlowKeysStatus {
    /// Whether slow keys is enabled
    pub enabled: bool,
    /// Current delay
    pub delay: u32,
    /// Pending key
    pub pending_key: Option<KeyEvent>,
    /// Time until acceptance
    pub time_remaining: u32,
}

/// Bounce keys status
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BounceKeysStatus {
    /// Whether bounce keys is enabled
    pub enabled: bool,
    /// Current delay
    pub delay: u32,
    /// Last key pressed
    pub last_key: Option<KeyEvent>,
    /// Last press time
    pub last_press_time: u64,
}

/// Combined status
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StickyKeysServiceStatus {
    /// Sticky keys status
    pub sticky_keys: StickyKeysStatus,
    /// Slow keys status
    pub slow_keys: SlowKeysStatus,
    /// Bounce keys status
    pub bounce_keys: BounceKeysStatus,
}

/// Sticky keys event
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum StickyKeysEvent {
    /// Modifier pressed
    ModifierPressed { modifier: String, locked: bool },
    /// Modifier released
    ModifierReleased { modifier: String },
    /// Modifier locked
    ModifierLocked { modifier: String },
    /// Modifier unlocked
    ModifierUnlocked { modifier: String },
    /// Key accepted (slow keys)
    KeyAccepted { key: KeyEvent },
    /// Key rejected (slow keys)
    KeyRejected { key: KeyEvent },
    /// Bounce detected
    BounceDetected { key: KeyEvent },
    /// Settings changed
    SettingsChanged,
    /// Error occurred
    Error(String),
}

/// Keybinding for sticky keys
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StickyKeysKeybinding {
    /// Action ID
    pub id: String,
    /// Human-readable name
    pub name: String,
    /// Description
    pub description: String,
    /// Key combination
    pub keys: KeyCombination,
    /// Action handler
    pub handler: StickyKeysActionHandler,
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

/// Sticky keys action handler
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StickyKeysActionHandler {
    ToggleStickyKeys,
    EnableStickyKeys,
    DisableStickyKeys,
    ToggleSlowKeys,
    EnableSlowKeys,
    DisableSlowKeys,
    ToggleBounceKeys,
    EnableBounceKeys,
    DisableBounceKeys,
    LockModifier(String),
    UnlockModifier(String),
    UnlockAllModifiers,
    IncreaseSlowKeysDelay,
    DecreaseSlowKeysDelay,
    IncreaseBounceKeysDelay,
    DecreaseBounceKeysDelay,
    ResetAll,
    Custom(String),
}