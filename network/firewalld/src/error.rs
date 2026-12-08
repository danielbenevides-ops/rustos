//! Error types for firewalld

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

    #[error("Invalid zone: {0}")]
    InvalidZone(String),

    #[error("Zone not found: {0}")]
    ZoneNotFound(String),

    #[error("Zone already exists: {0}")]
    ZoneAlreadyExists(String),

    #[error("Invalid service: {0}")]
    InvalidService(String),

    #[error("Service not found: {0}")]
    ServiceNotFound(String),

    #[error("Invalid rule: {0}")]
    InvalidRule(String),

    #[error("Rule not found: {0}")]
    RuleNotFound(String),

    #[error("Netlink error: {0}")]
    Netlink(#[from] nix::Error),

    #[error("Nftables error: {0}")]
    Nftables(String),

    #[error("D-Bus error: {0}")]
    DBus(String),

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

    #[error("Lock failed: {0}")]
    LockFailed(String),

    #[error("Timeout: {0}")]
    Timeout(String),
}