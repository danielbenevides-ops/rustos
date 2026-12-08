//! Error types for DHCP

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

    #[error("Lease not found: {0}")]
    LeaseNotFound(String),

    #[error("Lease expired: {0}")]
    LeaseExpired(String),

    #[error("Lease conflict: {0}")]
    LeaseConflict(String),

    #[error("Pool exhausted: {0}")]
    PoolExhausted(String),

    #[error("Database error: {0}")]
    Database(String),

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

    #[error("Invalid option: {0}")]
    InvalidOption(String),

    #[error("Timeout: {0}")]
    Timeout(String),
}