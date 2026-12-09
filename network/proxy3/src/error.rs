//! Error types for 3proxy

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

    #[error("Invalid service: {0}")]
    InvalidService(String),

    #[error("Service not found: {0}")]
    ServiceNotFound(String),

    #[error("Proxy error: {0}")]
    Proxy(String),

    #[error("SOCKS error: {0}")]
    Socks(String),

    #[error("FTP error: {0}")]
    Ftp(String),

    #[error("POP3 error: {0}")]
    Pop3(String),

    #[error("SMTP error: {0}")]
    Smtp(String),

    #[error("Tunnel error: {0}")]
    Tunnel(String),

    #[error("Auth error: {0}")]
    Auth(String),

    #[error("Bandwidth limit error: {0}")]
    Bandwidth(String),

    #[error("Logging error: {0}")]
    Logging(String),

    #[error("Netlink error: {0}")]
    Netlink(#[from] nix::Error),

    #[error("Nftables error: {0}")]
    Nftables(String),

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