//! Error types for NTP

use std::fmt;
use thiserror::Error;

/// Result type alias
pub type Result<T> = std::result::Result<T, Error>;

/// Errors
#[derive(Error, Debug)]
pub enum Error {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Parse error: {0}")]
    Parse(String),

    #[error("Invalid configuration: {0}")]
    InvalidConfig(String),

    #[error("Invalid address: {0}")]
    InvalidAddress(String),

    #[error("Protocol error: {0}")]
    Protocol(String),

    #[error("Packet error: {0}")]
    Packet(String),

    #[error("Crypto error: {0}")]
    Crypto(String),

    #[error("Source unreachable: {0}")]
    SourceUnreachable(String),

    #[error("No sources available")]
    NoSources,

    #[error("Not synchronized")]
    NotSynchronized,

    #[error("Kiss-of-death received: {0}")]
    KissOfDeath(String),

    #[error("Rate limited: {0}")]
    RateLimited(String),

    #[error("Netlink error: {0}")]
    Netlink(#[from] nix::Error),

    #[error("Serialization error: {0}")]
    Serde(#[from] serde_json::Error),

    #[error("TOML error: {0}")]
    Toml(#[from] toml::de::Error),

    #[error("Interface not found: {0}")]
    InterfaceNotFound(String),

    #[error("Permission denied")]
    PermissionDenied,

    #[error("Not running: {0}")]
    NotRunning(String),

    #[error("Already running")]
    AlreadyRunning,

    #[error("Timeout: {0}")]
    Timeout(String),
}