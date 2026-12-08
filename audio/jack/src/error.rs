//! Error types for RustOS JACK integration

use thiserror::Error;

#[derive(Error, Debug)]
pub enum Error {
    #[error("JACK error: {0}")]
    Jack(#[from] jack::Error),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Configuration error: {0}")]
    Config(#[from] config::ConfigError),

    #[error("Client error: {0}")]
    Client(String),

    #[error("Port error: {0}")]
    Port(String),

    #[error("Process error: {0}")]
    Process(String),

    #[error("Ringbuffer error: {0}")]
    Ringbuffer(String),

    #[error("Session error: {0}")]
    Session(String),

    #[error("Invalid state: {0}")]
    InvalidState(String),
}

pub type Result<T> = std::result::Result<T, Error>;