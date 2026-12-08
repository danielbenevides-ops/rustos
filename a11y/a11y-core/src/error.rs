//! Error types for accessibility subsystem

use thiserror::Error;

#[derive(Error, Debug)]
pub enum A11yError {
    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Initialization error: {0}")]
    Init(String),

    #[error("Service not found: {0}")]
    ServiceNotFound(String),

    #[error("Service already running: {0}")]
    AlreadyRunning(String),

    #[error("Already initialized: {0}")]
    AlreadyInitialized(String),

    #[error("Not initialized: {0}")]
    NotInitialized(String),

    #[error("AT-SPI error: {0}")]
    Atspi(#[from] atspi::Error),

    #[error("D-Bus error: {0}")]
    DBus(#[from] zbus::Error),

    #[error("Speech dispatcher error: {0}")]
    SpeechDispatcher(String),

    #[error("GTK error: {0}")]
    Gtk(String),

    #[error("Wayland error: {0}")]
    Wayland(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Serialization error: {0}")]
    Serde(#[from] serde_json::Error),

    #[error("TOML error: {0}")]
    Toml(#[from] toml::de::Error),

    #[error("Config error: {0}")]
    ConfigParse(#[from] config::ConfigError),

    #[error("Notify error: {0}")]
    Notify(#[from] notify::Error),

    #[error("Input error: {0}")]
    Input(String),

    #[error("Audio error: {0}")]
    Audio(String),

    #[error("Graphics error: {0}")]
    Graphics(String),

    #[error("XKB error: {0}")]
    Xkb(String),

    #[error("Braille error: {0}")]
    Braille(String),

    #[error("Voice control error: {0}")]
    VoiceControl(String),

    #[error("Sign language error: {0}")]
    SignLanguage(String),

    #[error("Testing error: {0}")]
    Testing(String),

    #[error("WCAG error: {0}")]
    Wcag(String),

    #[error("Niri integration error: {0}")]
    NiriIntegration(String),

    #[error("Internal error: {0}")]
    Internal(String),

    #[error("Timeout: {0}")]
    Timeout(String),

    #[error("Permission denied: {0}")]
    PermissionDenied(String),

    #[error("Unsupported operation: {0}")]
    Unsupported(String),
}

pub type Result<T> = std::result::Result<T, A11yError>;