//! Voice control configuration

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use a11y_core::config::{WaylandConfig, KeybindingConfig};

/// Voice control configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceControlConfig {
    /// Audio configuration
    pub audio: AudioConfig,
    /// Recognition configuration
    pub recognition: RecognitionConfig,
    /// Commands configuration
    pub commands: CommandsConfig,
    /// Wayland configuration
    pub wayland: WaylandConfig,
    /// Talon compatibility
    pub talon: TalonConfig,
    /// Simon compatibility
    pub simon: SimonConfig,
    /// Keybinding configuration
    pub keybindings: KeybindingConfig,
    /// General settings
    pub general: GeneralConfig,
}

/// Audio configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioConfig {
    /// Enable audio capture
    pub enabled: bool,
    /// Input device
    pub device: Option<String>,
    /// Sample rate
    pub sample_rate: u32,
    /// Channels
    pub channels: u16,
    /// Buffer size
    pub buffer_size: u32,
    /// Voice activation threshold
    pub vad_threshold: f32,
    /// Silence timeout (ms)
    pub silence_timeout: u32,
    /// Max recording duration (ms)
    pub max_duration: u32,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            device: None,
            sample_rate: 16000,
            channels: 1,
            buffer_size: 1024,
            vad_threshold: 0.01,
            silence_timeout: 1000,
            max_duration: 30000,
        }
    }
}

/// Recognition configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecognitionConfig {
    /// Enable speech recognition
    pub enabled: bool,
    /// Engine to use
    pub engine: RecognitionEngine,
    /// Model path
    pub model_path: Option<String>,
    /// Language
    pub language: String,
    /// Confidence threshold
    pub confidence_threshold: f32,
    /// Enable partial results
    pub partial_results: bool,
    /// Enable profanity filter
    pub profanity_filter: bool,
    /// Custom vocabulary
    pub vocabulary: Vec<String>,
}

impl Default for RecognitionConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            engine: RecognitionEngine::Whisper,
            model_path: None,
            language: "en".to_string(),
            confidence_threshold: 0.7,
            partial_results: true,
            profanity_filter: true,
            vocabulary: vec![],
        }
    }
}

/// Recognition engine
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RecognitionEngine {
    /// Whisper (local)
    Whisper,
    /// Vosk (local)
    Vosk,
    /// Cloud (Google, Azure, etc.)
    Cloud,
    /// Custom
    Custom,
}

/// Commands configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandsConfig {
    /// Enable command processing
    pub enabled: bool,
    /// Command prefix
    pub prefix: Option<String>,
    /// Commands
    pub commands: HashMap<String, Command>,
    /// Custom scripts directory
    pub scripts_dir: Option<String>,
}

impl Default for CommandsConfig {
    fn default() -> Self {
        let mut commands = HashMap::new();
        commands.insert("click".to_string(), Command {
            name: "Click".to_string(),
            description: "Click at current mouse position".to_string(),
            action: CommandAction::Click { button: "left".to_string() },
            phrases: vec!["click".to_string(), "left click".to_string()],
        });
        commands.insert("right_click".to_string(), Command {
            name: "Right Click".to_string(),
            description: "Right click at current mouse position".to_string(),
            action: CommandAction::Click { button: "right".to_string() },
            phrases: vec!["right click".to_string()],
        });
        commands.insert("double_click".to_string(), Command {
            name: "Double Click".to_string(),
            description: "Double click at current mouse position".to_string(),
            action: CommandAction::DoubleClick,
            phrases: vec!["double click".to_string()],
        });
        commands.insert("scroll_up".to_string(), Command {
            name: "Scroll Up".to_string(),
            description: "Scroll up".to_string(),
            action: CommandAction::Scroll { direction: "up".to_string(), amount: 3 },
            phrases: vec!["scroll up".to_string(), "scroll up".to_string()],
        });
        commands.insert("scroll_down".to_string(), Command {
            name: "Scroll Down".to_string(),
            description: "Scroll down".to_string(),
            action: CommandAction::Scroll { direction: "down".to_string(), amount: 3 },
            phrases: vec!["scroll down".to_string()],
        });
        commands.insert("press_key".to_string(), Command {
            name: "Press Key".to_string(),
            description: "Press a key".to_string(),
            action: CommandAction::PressKey { key: "".to_string(), modifiers: vec![] },
            phrases: vec!["press".to_string(), "type".to_string()],
        });
        commands.insert("switch_window".to_string(), Command {
            name: "Switch Window".to_string(),
            description: "Switch to next window".to_string(),
            action: CommandAction::SwitchWindow { direction: "next".to_string() },
            phrases: vec!["next window".to_string(), "switch window".to_string()],
        });
        commands.insert("minimize".to_string(), Command {
            name: "Minimize Window".to_string(),
            description: "Minimize current window".to_string(),
            action: CommandAction::MinimizeWindow,
            phrases: vec!["minimize".to_string(), "minimize window".to_string()],
        });
        commands.insert("maximize".to_string(), Command {
            name: "Maximize Window".to_string(),
            description: "Maximize current window".to_string(),
            action: CommandAction::MaximizeWindow,
            phrases: vec!["maximize".to_string(), "maximize window".to_string()],
        });
        commands.insert("close_window".to_string(), Command {
            name: "Close Window".to_string(),
            description: "Close current window".to_string(),
            action: CommandAction::CloseWindow,
            phrases: vec!["close window".to_string(), "close".to_string()],
        });

        Self {
            enabled: true,
            prefix: Some("computer".to_string()),
            commands,
            scripts_dir: None,
        }
    }
}

/// Command definition
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Command {
    /// Command name
    pub name: String,
    /// Description
    pub description: String,
    /// Action to perform
    pub action: CommandAction,
    /// Voice phrases that trigger this command
    pub phrases: Vec<String>,
}

/// Command action
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CommandAction {
    /// Click mouse
    Click { button: String },
    /// Double click
    DoubleClick,
    /// Scroll
    Scroll { direction: String, amount: i32 },
    /// Press key
    PressKey { key: String, modifiers: Vec<String> },
    /// Type text
    TypeText { text: String },
    /// Switch window
    SwitchWindow { direction: String },
    /// Minimize window
    MinimizeWindow,
    /// Maximize window
    MaximizeWindow,
    /// Close window
    CloseWindow,
    /// Run script
    RunScript { script: String },
    /// Custom action
    Custom { action: String, params: HashMap<String, String> },
}

/// Talon compatibility configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TalonConfig {
    /// Enable Talon compatibility
    pub enabled: bool,
    /// Talon configuration directory
    pub config_dir: Option<String>,
    /// Use Talon commands
    pub use_talon_commands: bool,
    /// Migrate settings
    pub migrate_settings: bool,
}

impl Default for TalonConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            config_dir: None,
            use_talon_commands: true,
            migrate_settings: true,
        }
    }
}

/// Simon compatibility configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimonConfig {
    /// Enable Simon compatibility
    pub enabled: bool,
    /// Simon configuration directory
    pub config_dir: Option<String>,
    /// Use Simon commands
    pub use_simon_commands: bool,
    /// Migrate settings
    pub migrate_settings: bool,
}

impl Default for SimonConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            config_dir: None,
            use_simon_commands: true,
            migrate_settings: true,
        }
    }
}

/// General settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneralConfig {
    /// Enable voice control on startup
    pub enabled: bool,
    /// Auto-start with desktop session
    pub autostart: bool,
    /// Wake word
    pub wake_word: Option<String>,
    /// Enable debug logging
    pub debug: bool,
    /// Configuration file path
    pub config_path: Option<String>,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            autostart: true,
            wake_word: Some("computer".to_string()),
            debug: false,
            config_path: None,
        }
    }
}

impl Default for VoiceControlConfig {
    fn default() -> Self {
        Self {
            audio: AudioConfig::default(),
            recognition: RecognitionConfig::default(),
            commands: CommandsConfig::default(),
            wayland: WaylandConfig::default(),
            talon: TalonConfig::default(),
            simon: SimonConfig::default(),
            keybindings: KeybindingConfig::default(),
            general: GeneralConfig::default(),
        }
    }
}