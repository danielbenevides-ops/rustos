//! Screen reader configuration

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use a11y_core::config::{AtspiConfig, SpeechConfig, WaylandConfig, KeybindingConfig};

/// Screen reader configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScreenReaderConfig {
    /// AT-SPI configuration
    pub atspi: AtspiConfig,
    /// Speech configuration
    pub speech: SpeechConfig,
    /// Wayland configuration
    pub wayland: WaylandConfig,
    /// Keybinding configuration
    pub keybindings: KeybindingConfig,
    /// General settings
    pub general: GeneralConfig,
    /// Verbosity settings
    pub verbosity: VerbosityConfig,
    /// Punctuation settings
    pub punctuation: PunctuationConfig,
    /// Text processing settings
    pub text_processing: TextProcessingConfig,
    /// Braille settings (optional)
    #[cfg(feature = "braille")]
    pub braille: BrailleConfig,
}

/// General screen reader settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneralConfig {
    /// Enable screen reader on startup
    pub enabled: bool,
    /// Start minimized to tray
    pub start_minimized: bool,
    /// Auto-start with desktop session
    pub autostart: bool,
    /// Language code (ISO 639-1)
    pub language: String,
    /// Region code (ISO 3166-1)
    pub region: Option<String>,
    /// Enable debug logging
    pub debug: bool,
    /// Configuration file path
    pub config_path: Option<String>,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            start_minimized: false,
            autostart: true,
            language: "en".to_string(),
            region: Some("US".to_string()),
            debug: false,
            config_path: None,
        }
    }
}

/// Verbosity levels for speech output
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VerbosityLevel {
    /// Speak everything
    Verbose,
    /// Speak most things
    Normal,
    /// Speak only essential information
    Concise,
    /// Speak minimal information
    Minimal,
}

/// Verbosity configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerbosityConfig {
    /// Global verbosity level
    pub level: VerbosityLevel,
    /// Per-role verbosity overrides
    pub role_overrides: HashMap<String, VerbosityLevel>,
    /// Speak object descriptions
    pub speak_descriptions: bool,
    /// Speak object states
    pub speak_states: bool,
    /// Speak object relations
    pub speak_relations: bool,
    /// Speak keyboard echo
    pub keyboard_echo: KeyboardEchoMode,
    /// Speak typed characters
    pub echo_characters: bool,
    /// Speak typed words
    pub echo_words: bool,
}

/// Keyboard echo mode
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KeyboardEchoMode {
    /// No keyboard echo
    None,
    /// Echo characters only
    Characters,
    /// Echo words only
    Words,
    /// Echo both characters and words
    Both,
}

impl Default for VerbosityConfig {
    fn default() -> Self {
        let mut role_overrides = HashMap::new();
        role_overrides.insert("heading".to_string(), VerbosityLevel::Verbose);
        role_overrides.insert("link".to_string(), VerbosityLevel::Normal);
        role_overrides.insert("button".to_string(), VerbosityLevel::Normal);
        role_overrides.insert("text".to_string(), VerbosityLevel::Concise);

        Self {
            level: VerbosityLevel::Normal,
            role_overrides,
            speak_descriptions: true,
            speak_states: true,
            speak_relations: false,
            keyboard_echo: KeyboardEchoMode::Both,
            echo_characters: true,
            echo_words: true,
        }
    }
}

/// Punctuation speak level
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PunctuationLevel {
    /// Speak all punctuation
    All,
    /// Speak most punctuation
    Most,
    /// Speak some punctuation
    Some,
    /// Speak no punctuation
    None,
}

/// Punctuation configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PunctuationConfig {
    /// Punctuation speak level
    pub level: PunctuationLevel,
    /// Custom punctuation mappings
    pub custom_mappings: HashMap<String, String>,
    /// Speak repeated punctuation as "N times"
    pub repeat_count: bool,
    /// Maximum repeat count before saying "N times"
    pub max_repeat: u32,
}

impl Default for PunctuationConfig {
    fn default() -> Self {
        let mut custom_mappings = HashMap::new();
        custom_mappings.insert("*".to_string(), "star".to_string());
        custom_mappings.insert("#".to_string(), "hash".to_string());
        custom_mappings.insert("@".to_string(), "at".to_string());
        custom_mappings.insert("$".to_string(), "dollar".to_string());
        custom_mappings.insert("%".to_string(), "percent".to_string());
        custom_mappings.insert("&".to_string(), "ampersand".to_string());

        Self {
            level: PunctuationLevel::Most,
            custom_mappings,
            repeat_count: true,
            max_repeat: 3,
        }
    }
}

/// Text processing configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextProcessingConfig {
    /// Enable text normalization
    pub normalize: bool,
    /// Expand abbreviations
    pub expand_abbreviations: bool,
    /// Process numbers (speak as words)
    pub process_numbers: bool,
    /// Process dates
    pub process_dates: bool,
    /// Process times
    pub process_times: bool,
    /// Process currencies
    pub process_currencies: bool,
    /// Process units
    pub process_units: bool,
    /// Custom text replacements
    pub custom_replacements: HashMap<String, String>,
    /// Maximum text length to process
    pub max_length: usize,
}

impl Default for TextProcessingConfig {
    fn default() -> Self {
        Self {
            normalize: true,
            expand_abbreviations: true,
            process_numbers: true,
            process_dates: true,
            process_times: true,
            process_currencies: true,
            process_units: true,
            custom_replacements: HashMap::new(),
            max_length: 10000,
        }
    }
}

/// Braille display configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrailleConfig {
    /// Enable braille output
    pub enabled: bool,
    /// Braille device path
    pub device: Option<String>,
    /// Braille table (translation table)
    pub table: String,
    /// Number of cells
    pub cells: u32,
    /// Show cursor
    pub show_cursor: bool,
    /// Cursor blink rate (ms)
    pub cursor_blink_rate: u32,
    /// Wrap long lines
    pub wrap_lines: bool,
    /// Show attributes (bold, italic, etc.)
    pub show_attributes: bool,
    /// Attribute dots (dot 7, dot 8)
    pub attribute_dots: (bool, bool),
}

impl Default for BrailleConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            device: None,
            table: "en-us-g2.ctb".to_string(),
            cells: 40,
            show_cursor: true,
            cursor_blink_rate: 500,
            wrap_lines: true,
            show_attributes: true,
            attribute_dots: (true, true),
        }
    }
}

impl Default for ScreenReaderConfig {
    fn default() -> Self {
        Self {
            atspi: AtspiConfig::default(),
            speech: SpeechConfig::default(),
            wayland: WaylandConfig::default(),
            keybindings: KeybindingConfig::default(),
            general: GeneralConfig::default(),
            verbosity: VerbosityConfig::default(),
            punctuation: PunctuationConfig::default(),
            text_processing: TextProcessingConfig::default(),
            #[cfg(feature = "braille")]
            braille: BrailleConfig::default(),
        }
    }
}