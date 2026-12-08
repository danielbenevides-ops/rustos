//! Error types for systemd-networkd

use std::fmt;
use thiserror::Error;

/// Result type alias
pub type Result<T> = std::result::Result<T, Error>;

/// Errors
#[derive(Error, Debug)]
pub enum Error {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("TOML parse error: {0}")]
    Toml(#[from] toml::de::Error),

    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Interface not found: {0}")]
    InterfaceNotFound(String),

    #[error("Netlink error: {0}")]
    Netlink(#[from] nix::Error),

    #[error("Permission denied")]
    PermissionDenied,

    #[error("Invalid MAC address: {0}")]
    InvalidMac(String),

    #[error("Invalid IP address: {0}")]
    InvalidIp(String),

    #[error("Service error: {0}")]
    Service(String),

    #[error("Parser error: {0}")]
    Parser(String),
}