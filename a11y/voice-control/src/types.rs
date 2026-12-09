//! Voice control types and data structures

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use a11y_core::types::{Point, Rectangle};

/// Voice control status
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceControlStatus {
    /// Whether voice control is running
    pub running: bool,
    /// Whether listening for commands
    pub listening: bool,
    /// Current engine
    pub engine: String,
    /// Available engines
    pub available_engines: Vec<String>,
    /// Current language
    pub language: String,
    /// Confidence threshold
    pub confidence_threshold: f32,
    /// Audio level (0.0 - 1.0)
    pub audio_level: f32,
    /// Last recognized text
    pub last_text: Option<String>,
    /// Last command executed
    pub last_command: Option<String>,
}

/// Voice control event
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum VoiceControlEvent {
    /// Listening started
    ListeningStarted,
    /// Listening stopped
    ListeningStopped,
    /// Speech recognized
    SpeechRecognized { text: String, confidence: f32, partial: bool },
    /// Command recognized
    CommandRecognized { command: String, args: HashMap<String, String> },
    /// Command executed
    CommandExecuted { command: String, success: bool },
    /// Wake word detected
    WakeWordDetected { word: String },
    /// Error occurred
    Error(String),
    /// Audio level changed
    AudioLevelChanged { level: f32 },
    /// Engine changed
    EngineChanged { old: String, new: String },
}

/// Recognition result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecognitionResult {
    /// Recognized text
    pub text: String,
    /// Confidence score (0.0 - 1.0)
    pub confidence: f32,
    /// Is partial result
    pub partial: bool,
    /// Language detected
    pub language: Option<String>,
    /// Alternatives
    pub alternatives: Vec<RecognitionAlternative>,
    /// Timestamp
    pub timestamp: u64,
}

/// Recognition alternative
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecognitionAlternative {
    /// Text
    pub text: String,
    /// Confidence
    pub confidence: f32,
}

/// Audio frame
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioFrame {
    /// Sample data
    pub samples: Vec<f32>,
    /// Sample rate
    pub sample_rate: u32,
    /// Channels
    pub channels: u16,
    /// Timestamp
    pub timestamp: u64,
}

/// Voice command
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceCommand {
    /// Command ID
    pub id: String,
    /// Command name
    pub name: String,
    /// Description
    pub description: String,
    /// Phrases that trigger this command
    pub phrases: Vec<String>,
    /// Action
    pub action: CommandAction,
    /// Whether command is enabled
    pub enabled: bool,
    /// Context (window, app, etc.)
    pub context: Option<String>,
}

/// Command action
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CommandAction {
    Click { button: String },
    DoubleClick,
    Scroll { direction: String, amount: i32 },
    PressKey { key: String, modifiers: Vec<String> },
    TypeText { text: String },
    SwitchWindow { direction: String },
    MinimizeWindow,
    MaximizeWindow,
    CloseWindow,
    RunScript { script: String },
    Custom { action: String, params: HashMap<String, String> },
}

/// Keybinding for voice control
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceControlKeybinding {
    /// Action ID
    pub id: String,
    /// Human-readable name
    pub name: String,
    /// Description
    pub description: String,
    /// Key combination
    pub keys: KeyCombination,
    /// Action handler
    pub handler: VoiceControlActionHandler,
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

/// Voice control action handler
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum VoiceControlActionHandler {
    ToggleListening,
    StartListening,
    StopListening,
    ToggleVoiceControl,
    EnableVoiceControl,
    DisableVoiceControl,
    NextEngine,
    PreviousEngine,
    SetEngine(String),
    IncreaseConfidence,
    DecreaseConfidence,
    ReloadCommands,
    Custom(String),
}