//! Error types for RustOS PulseAudio integration

use thiserror::Error;

#[derive(Error, Debug)]
pub enum Error {
    #[error("PulseAudio error: {0}")]
    PulseAudio(#[from] libpulse_binding::error::PAErr),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Configuration error: {0}")]
    Config(#[from] config::ConfigError),

    #[error("Context error: {0}")]
    Context(String),

    #[error("Stream error: {0}")]
    Stream(String),

    #[error("Device not found: {0}")]
    DeviceNotFound(String),

    #[error("Operation failed: {0}")]
    OperationFailed(String),

    #[error("Invalid state: {0}")]
    InvalidState(String),
}

pub type Result<T> = std::result::Result<T, Error>;