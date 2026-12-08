//! Error types for RustOS PipeWire integration

use thiserror::Error;

#[derive(Error, Debug)]
pub enum Error {
    #[error("PipeWire error: {0}")]
    PipeWire(#[from] pipewire::Error),

    #[error("SPA error: {0}")]
    Spa(#[from] spa::Error),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Configuration error: {0}")]
    Config(#[from] config::ConfigError),

    #[error("Module load error: {0}")]
    ModuleLoad(String),

    #[error("Session manager error: {0}")]
    SessionManager(String),

    #[error("Stream error: {0}")]
    Stream(String),

    #[error("Registry error: {0}")]
    Registry(String),

    #[error("Invalid state: {0}")]
    InvalidState(String),

    #[error("Not found: {0}")]
    NotFound(String),
}

pub type Result<T> = std::result::Result<T, Error>;