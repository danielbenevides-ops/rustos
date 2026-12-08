//! Screen reader types and data structures

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use a11y_core::types::{AccessibleRole, AccessibleState, AccessibleRelation, Point, Rectangle};

/// Text attribute for speech output
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextAttribute {
    /// Bold text
    Bold,
    /// Italic text
    Italic,
    /// Underlined text
    Underline,
    /// Strikethrough text
    Strikethrough,
    /// Superscript
    Superscript,
    /// Subscript
    Subscript,
    /// Font family
    FontFamily(String),
    /// Font size in points
    FontSize(f32),
    /// Foreground color (RGB)
    ForegroundColor(u32),
    /// Background color (RGB)
    BackgroundColor(u32),
    /// Custom attribute
    Custom(String, String),
}

/// Text segment with attributes
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextSegment {
    /// Text content
    pub text: String,
    /// Text attributes
    pub attributes: Vec<TextAttribute>,
    /// Start offset in original text
    pub start_offset: usize,
    /// End offset in original text
    pub end_offset: usize,
}

/// Processed text ready for speech
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessedText {
    /// Original text
    pub original: String,
    /// Processed text segments
    pub segments: Vec<TextSegment>,
    /// Language of the text
    pub language: Option<String>,
    /// Reading direction
    pub direction: TextDirection,
}

/// Text reading direction
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextDirection {
    /// Left to right
    Ltr,
    /// Right to left
    Rtl,
    /// Top to bottom
    Ttb,
    /// Bottom to top
    Btt,
}

/// Speech priority
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SpeechPriority {
    /// Low priority (background)
    Low = 0,
    /// Normal priority
    Normal = 50,
    /// High priority (interrupts current)
    High = 100,
    /// Critical priority (system alerts)
    Critical = 200,
}

/// Speech utterance
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeechUtterance {
    /// Unique ID
    pub id: String,
    /// Text to speak
    pub text: String,
    /// Processed text (if available)
    pub processed: Option<ProcessedText>,
    /// Priority
    pub priority: SpeechPriority,
    /// Whether to interrupt current speech
    pub interrupt: bool,
    /// Voice name (optional)
    pub voice: Option<String>,
    /// Speech rate (0.5 - 2.0)
    pub rate: f32,
    /// Pitch (0.5 - 2.0)
    pub pitch: f32,
    /// Volume (0.0 - 1.0)
    pub volume: f32,
    /// Language code
    pub language: Option<String>,
    /// Callback when done
    #[serde(skip)]
    pub callback: Option<Box<dyn FnOnce(Result<()>) + Send + 'static>>,
}

impl SpeechUtterance {
    /// Create a new utterance
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            text: text.into(),
            processed: None,
            priority: SpeechPriority::Normal,
            interrupt: false,
            voice: None,
            rate: 1.0,
            pitch: 1.0,
            volume: 1.0,
            language: None,
            callback: None,
        }
    }

    /// Set priority
    pub fn with_priority(mut self, priority: SpeechPriority) -> Self {
        self.priority = priority;
        self
    }

    /// Set interrupt flag
    pub fn with_interrupt(mut self, interrupt: bool) -> Self {
        self.interrupt = interrupt;
        self
    }

    /// Set voice
    pub fn with_voice(mut self, voice: impl Into<String>) -> Self {
        self.voice = Some(voice.into());
        self
    }

    /// Set rate
    pub fn with_rate(mut self, rate: f32) -> Self {
        self.rate = rate.clamp(0.5, 2.0);
        self
    }

    /// Set pitch
    pub fn with_pitch(mut self, pitch: f32) -> Self {
        self.pitch = pitch.clamp(0.5, 2.0);
        self
    }

    /// Set volume
    pub fn with_volume(mut self, volume: f32) -> Self {
        self.volume = volume.clamp(0.0, 1.0);
        self
    }

    /// Set language
    pub fn with_language(mut self, language: impl Into<String>) -> Self {
        self.language = Some(language.into());
        self
    }
}

/// Focus event
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FocusEvent {
    /// Event timestamp
    pub timestamp: u64,
    /// Object path
    pub object_path: String,
    /// Object role
    pub role: AccessibleRole,
    /// Object name
    pub name: Option<String>,
    /// Object description
    pub description: Option<String>,
    /// Object states
    pub states: Vec<AccessibleState>,
    /// Object relations
    pub relations: Vec<AccessibleRelation>,
    /// Bounding rectangle
    pub bounds: Option<Rectangle>,
    /// Parent window title
    pub window_title: Option<String>,
    /// Application name
    pub application: Option<String>,
}

/// Cursor event
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CursorEvent {
    /// Event timestamp
    pub timestamp: u64,
    /// Cursor position
    pub position: Point,
    /// Cursor shape/type
    pub cursor_type: CursorType,
    /// Whether cursor is visible
    pub visible: bool,
    /// Object under cursor (if any)
    pub object_path: Option<String>,
}

/// Cursor type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CursorType {
    /// Default arrow
    Default,
    /// Text insertion (I-beam)
    Text,
    /// Resize horizontal
    ResizeHorizontal,
    /// Resize vertical
    ResizeVertical,
    /// Resize diagonal (top-left to bottom-right)
    ResizeDiagonal1,
    /// Resize diagonal (top-right to bottom-left)
    ResizeDiagonal2,
    /// Move
    Move,
    /// Pointer (hand)
    Pointer,
    /// Wait/busy
    Wait,
    /// Not allowed
    NotAllowed,
    /// Crosshair
    Crosshair,
    /// Custom
    Custom,
}

/// Keybinding action
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeybindingAction {
    /// Action ID
    pub id: String,
    /// Human-readable name
    pub name: String,
    /// Description
    pub description: String,
    /// Key combination
    pub keys: KeyCombination,
    /// Action handler type
    pub handler: ActionHandler,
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

/// Action handler type
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ActionHandler {
    /// Speak current object
    SpeakCurrent,
    /// Speak window title
    SpeakWindowTitle,
    /// Speak date/time
    SpeakDateTime,
    /// Speak battery status
    SpeakBattery,
    /// Speak network status
    SpeakNetwork,
    /// Toggle screen reader
    ToggleScreenReader,
    /// Toggle speech
    ToggleSpeech,
    /// Increase speech rate
    IncreaseRate,
    /// Decrease speech rate
    DecreaseRate,
    /// Increase volume
    IncreaseVolume,
    /// Decrease volume
    DecreaseVolume,
    /// Next voice
    NextVoice,
    /// Previous voice
    PreviousVoice,
    /// Read all from current position
    ReadAll,
    /// Read current line
    ReadLine,
    /// Read current word
    ReadWord,
    /// Read current character
    ReadCharacter,
    /// Move to next object
    NextObject,
    /// Move to previous object
    PreviousObject,
    /// Move to next heading
    NextHeading,
    /// Move to previous heading
    PreviousHeading,
    /// Move to next link
    NextLink,
    /// Move to previous link
    PreviousLink,
    /// Activate current object
    Activate,
    /// Show context menu
    ContextMenu,
    /// Show help
    ShowHelp,
    /// Custom command
    Custom(String),
}

/// Screen reader status
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScreenReaderStatus {
    /// Whether screen reader is running
    pub running: bool,
    /// Whether speech is enabled
    pub speech_enabled: bool,
    /// Current speech rate
    pub speech_rate: f32,
    /// Current speech volume
    pub speech_volume: f32,
    /// Current voice
    pub current_voice: Option<String>,
    /// Available voices
    pub available_voices: Vec<String>,
    /// Current language
    pub language: String,
    /// Verbosity level
    pub verbosity: String,
    /// Focused object info
    pub focused_object: Option<FocusEvent>,
    /// Cursor position
    pub cursor_position: Option<Point>,
    /// Braille connected (if enabled)
    #[cfg(feature = "braille")]
    pub braille_connected: bool,
}

/// Orca compatibility settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrcaCompatConfig {
    /// Enable Orca compatibility mode
    pub enabled: bool,
    /// Orca configuration directory
    pub config_dir: Option<String>,
    /// Use Orca keybindings
    pub use_orca_keybindings: bool,
    /// Use Orca speech settings
    pub use_orca_speech: bool,
    /// Use Orca braille settings
    #[cfg(feature = "braille")]
    pub use_orca_braille: bool,
    /// Migration settings
    pub migrate_settings: bool,
}

impl Default for OrcaCompatConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            config_dir: None,
            use_orca_keybindings: true,
            use_orca_speech: true,
            #[cfg(feature = "braille")]
            use_orca_braille: true,
            migrate_settings: true,
        }
    }
}