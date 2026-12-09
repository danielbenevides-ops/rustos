//! Error types for Netdata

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

    #[error("Collector error: {0}")]
    Collector(String),

    #[error("Collector not found: {0}")]
    CollectorNotFound(String),

    #[error("Chart error: {0}")]
    Chart(String),

    #[error("Alarm error: {0}")]
    Alarm(String),

    #[error("Stream error: {0}")]
    Stream(String),

    #[error("Web server error: {0}")]
    WebServer(String),

    #[error("Database error: {0}")]
    Database(String),

    #[error("Plugin error: {0}")]
    Plugin(String),

    #[error("Plugin not found: {0}")]
    PluginNotFound(String),

    #[error("Serialization error: {0}")]
    Serde(#[from] serde_json::Error),

    #[error("TOML error: {0}")]
    Toml(#[from] toml::de::Error),

    #[error("Netlink error: {0}")]
    Netlink(#[from] nix::Error),

    #[error("Nftables error: {0}")]
    Nftables(String),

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