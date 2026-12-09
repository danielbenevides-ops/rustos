//! Sign language types and data structures

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use a11y_core::types::{Point, Rectangle};

/// Sign
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sign {
    /// Sign ID
    pub id: String,
    /// Sign name/gloss
    pub gloss: String,
    /// Handshape
    pub handshape: Handshape,
    /// Location
    pub location: Location,
    /// Movement
    pub movement: Movement,
    /// Orientation
    pub orientation: Orientation,
    /// Non-manual markers
    pub non_manual: Vec<NonManualMarker>,
    /// Duration (ms)
    pub duration: u32,
    /// Transition to next sign
    pub transition: Option<Transition>,
}

/// Handshape
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Handshape {
    A, B, C, D, E, F, G, H, I, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y, Z,
    One, Two, Three, Four, Five,
    Flat, Curved, Claw, Fist, Point, Horns,
    Custom,
}

/// Location
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Location {
    NeutralSpace,
    Forehead,
    Temple,
    Eye,
    Nose,
    Mouth,
    Chin,
    Neck,
    Chest,
    Shoulder,
    Arm,
    Wrist,
    Palm,
    Finger,
    Custom,
}

/// Movement
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Movement {
    None,
    Up,
    Down,
    Left,
    Right,
    Forward,
    Backward,
    Circular,
    Arc,
    Wave,
    Tap,
    Brush,
    Rub,
    Custom,
}

/// Orientation
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Orientation {
    PalmUp,
    PalmDown,
    PalmLeft,
    PalmRight,
    PalmForward,
    PalmBackward,
    FingersUp,
    FingersDown,
    FingersForward,
    Custom,
}

/// Non-manual marker
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NonManualMarker {
    EyebrowsUp,
    EyebrowsDown,
    EyesWide,
    EyesNarrow,
    HeadTilt,
    HeadNod,
    HeadShake,
    MouthOpen,
    MouthClosed,
    CheekPuff,
    ShoulderRaise,
    BodyLean,
    Custom,
}

/// Transition between signs
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transition {
    /// Transition type
    pub transition_type: TransitionType,
    /// Duration (ms)
    pub duration: u32,
}

/// Transition type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TransitionType {
    Smooth,
    Hold,
    Snap,
    Blend,
}

/// Sign language status
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignLanguageStatus {
    /// Whether avatar is running
    pub running: bool,
    /// Current sign
    pub current_sign: Option<Sign>,
    /// Queue of signs
    pub sign_queue: Vec<Sign>,
    /// Avatar model
    pub model: String,
    /// Animation speed
    pub animation_speed: f32,
    /// Sign language
    pub sign_language: String,
}

/// Sign language event
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SignLanguageEvent {
    /// Sign started
    SignStarted { sign: Sign },
    /// Sign completed
    SignCompleted { sign: Sign },
    /// Translation completed
    TranslationCompleted { text: String, signs: Vec<Sign> },
    /// Queue updated
    QueueUpdated { queue: Vec<Sign> },
    /// Settings changed
    SettingsChanged,
    /// Error occurred
    Error(String),
}

/// Keybinding for sign language
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignLanguageKeybinding {
    /// Action ID
    pub id: String,
    /// Human-readable name
    pub name: String,
    /// Description
    pub description: String,
    /// Key combination
    pub keys: KeyCombination,
    /// Action handler
    pub handler: SignLanguageActionHandler,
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

/// Sign language action handler
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SignLanguageActionHandler {
    ToggleAvatar,
    ShowAvatar,
    HideAvatar,
    TranslateText(String),
    ClearQueue,
    PauseAnimation,
    ResumeAnimation,
    IncreaseSpeed,
    DecreaseSpeed,
    NextModel,
    PreviousModel,
    SetPosition(String),
    ToggleFace,
    ToggleHands,
    Custom(String),
}