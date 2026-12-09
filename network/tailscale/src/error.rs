//! Error types for Tailscale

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

    #[error("Crypto error: {0}")]
    Crypto(String),

    #[error("Control plane error: {0}")]
    ControlPlane(String),

    #[error("DERP error: {0}")]
    Derp(String),

    #[error("DNS error: {0}")]
    Dns(String),

    #[error("Policy error: {0}")]
    Policy(String),

    #[error("Key error: {0}")]
    Key(String),

    #[error("Node not found: {0}")]
    NodeNotFound(String),

    #[error("Node already exists: {0}")]
    NodeAlreadyExists(String),

    #[error("Peer not found: {0}")]
    PeerNotFound(String),

    #[error("Authentication failed: {0}")]
    AuthenticationFailed(String),

    #[error("Registration failed: {0}")]
    RegistrationFailed(String),

    #[error("Netlink error: {0}")]
    Netlink(#[from] nix::Error),

    #[error("Serialization error: {0}")]
    Serde(#[from] serde_json::Error),

    #[error("TOML error: {0}")]
    Toml(#[from] toml::de::Error),

    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),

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