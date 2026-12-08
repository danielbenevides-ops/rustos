//! Error types for RustOS ALSA integration

use thiserror::Error;

#[derive(Error, Debug)]
pub enum Error {
    #[error("ALSA error: {0}")]
    Alsa(#[from] alsa::Error),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Configuration error: {0}")]
    Config(#[from] config::ConfigError),

    #[error("Device not found: {0}")]
    DeviceNotFound(String),

    #[error("Invalid parameter: {0}")]
    InvalidParameter(String),

    #[error("PCM error: {0}")]
    Pcm(String),

    #[error("Mixer error: {0}")]
    Mixer(String),

    #[error("HDA error: {0}")]
    Hda(String),

    #[error("UCM error: {0}")]
    Ucm(String),

    #[error("Sequence error: {0}")]
    Seq(String),
}

pub type Result<T> = std::result::Result<T, Error>;