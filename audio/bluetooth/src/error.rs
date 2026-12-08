//! Error types for RustOS Bluetooth audio

use thiserror::Error;

#[derive(Error, Debug)]
pub enum Error {
    #[error("BlueZ error: {0}")]
    BlueZ(#[from] zbus::Error),

    #[error("D-Bus error: {0}")]
    DBus(#[from] zbus::fdo::Error),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Configuration error: {0}")]
    Config(#[from] toml::de::Error),

    #[error("Device not found: {0}")]
    DeviceNotFound(String),

    #[error("Profile not connected: {0}")]
    ProfileNotConnected(String),

    #[error("Codec error: {0}")]
    Codec(String),

    #[error("Transport error: {0}")]
    Transport(String),

    #[error("Authentication failed: {0}")]
    AuthenticationFailed(String),

    #[error("Operation timed out: {0}")]
    Timeout(String),

    #[error("Invalid state: {0}")]
    InvalidState(String),
}

pub type Result<T> = std::result::Result<T, Error>;