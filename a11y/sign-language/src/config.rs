//! Sign language configuration

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use a11y_core::config::{GtkConfig, WaylandConfig, KeybindingConfig};

/// Sign language configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignLanguageConfig {
    /// Avatar configuration
    pub avatar: AvatarConfig,
    /// Dictionary configuration
    pub dictionary: DictionaryConfig,
    /// Text-to-sign configuration
    pub text_to_sign: TextToSignConfig,
    /// Wayland configuration
    pub wayland: WaylandConfig,
    /// GTK configuration
    pub gtk: GtkConfig,
    /// Jester compatibility
    pub jester: JesterConfig,
    /// Keybinding configuration
    pub keybindings: KeybindingConfig,
    /// General settings
    pub general: GeneralConfig,
}

/// Avatar configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AvatarConfig {
    /// Enable avatar
    pub enabled: bool,
    /// Avatar model
    pub model: AvatarModel,
    /// Avatar scale
    pub scale: f32,
    /// Avatar position
    pub position: AvatarPosition,
    /// Show face
    pub show_face: bool,
    /// Show hands
    pub show_hands: bool,
    /// Animation speed
    pub animation_speed: f32,
    /// Skin tone
    pub skin_tone: SkinTone,
}

impl Default for AvatarConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            model: AvatarModel::Default,
            scale: 1.0,
            position: AvatarPosition::BottomRight,
            show_face: true,
            show_hands: true,
            animation_speed: 1.0,
            skin_tone: SkinTone::Medium,
        }
    }
}

/// Avatar model
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AvatarModel {
    Default,
    Minimal,
    Detailed,
    Custom,
}

/// Avatar position
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AvatarPosition {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Center,
    Custom,
}

/// Skin tone
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SkinTone {
    Light,
    MediumLight,
    Medium,
    MediumDark,
    Dark,
    Custom,
}

/// Dictionary configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DictionaryConfig {
    /// Enable dictionary
    pub enabled: bool,
    /// Dictionary path
    pub path: Option<String>,
    /// Language
    pub language: String,
    /// Auto-load
    pub auto_load: bool,
    /// Custom signs
    pub custom_signs: HashMap<String, SignDefinition>,
}

impl Default for DictionaryConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            path: None,
            language: "en".to_string(),
            auto_load: true,
            custom_signs: HashMap::new(),
        }
    }
}

/// Sign definition
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignDefinition {
    /// Sign name
    pub name: String,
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

/// Text-to-sign configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextToSignConfig {
    /// Enable text-to-sign
    pub enabled: bool,
    /// Sign language
    pub sign_language: SignLanguage,
    /// Fingerspelling for unknown words
    pub fingerspell_unknown: bool,
    /// Show grammar markers
    pub show_grammar: bool,
    /// Speed (words per minute)
    pub speed: u32,
}

impl Default for TextToSignConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            sign_language: SignLanguage::ASL,
            fingerspell_unknown: true,
            show_grammar: true,
            speed: 120,
        }
    }
}

/// Sign language
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SignLanguage {
    ASL,
    BSL,
    LSF,
    DGS,
    LIS,
    JSL,
    KSL,
    CSL,
    Custom,
}

/// Jester compatibility configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JesterConfig {
    /// Enable Jester compatibility
    pub enabled: bool,
    /// Jester configuration directory
    pub config_dir: Option<String>,
    /// Use Jester signs
    pub use_jester_signs: bool,
    /// Migrate settings
    pub migrate_settings: bool,
}

impl Default for JesterConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            config_dir: None,
            use_jester_signs: true,
            migrate_settings: true,
        }
    }
}

/// General settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneralConfig {
    /// Enable sign language on startup
    pub enabled: bool,
    /// Auto-start with desktop session
    pub autostart: bool,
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
            debug: false,
            config_path: None,
        }
    }
}

impl Default for SignLanguageConfig {
    fn default() -> Self {
        Self {
            avatar: AvatarConfig::default(),
            dictionary: DictionaryConfig::default(),
            text_to_sign: TextToSignConfig::default(),
            wayland: WaylandConfig::default(),
            gtk: GtkConfig::default(),
            jester: JesterConfig::default(),
            keybindings: KeybindingConfig::default(),
            general: GeneralConfig::default(),
        }
    }
}