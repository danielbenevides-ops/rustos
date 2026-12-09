//! Error types for HAProxy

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

    #[error("Invalid frontend: {0}")]
    InvalidFrontend(String),

    #[error("Frontend not found: {0}")]
    FrontendNotFound(String),

    #[error("Invalid backend: {0}")]
    InvalidBackend(String),

    #[error("Backend not found: {0}")]
    BackendNotFound(String),

    #[error("Invalid server: {0}")]
    InvalidServer(String),

    #[error("Server not found: {0}")]
    ServerNotFound(String),

    #[error("Invalid ACL: {0}")]
    InvalidAcl(String),

    #[error("SSL error: {0}")]
    Ssl(String),

    #[error("Certificate error: {0}")]
    Certificate(String),

    #[error("Health check error: {0}")]
    HealthCheck(String),

    #[error("Stick table error: {0}")]
    StickTable(String),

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