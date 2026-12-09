//! Error types for nginx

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

    #[error("Invalid server: {0}")]
    InvalidServer(String),

    #[error("Server not found: {0}")]
    ServerNotFound(String),

    #[error("Invalid location: {0}")]
    InvalidLocation(String),

    #[error("Invalid upstream: {0}")]
    InvalidUpstream(String),

    #[error("Upstream not found: {0}")]
    UpstreamNotFound(String),

    #[error("Invalid proxy config: {0}")]
    InvalidProxy(String),

    #[error("SSL error: {0}")]
    Ssl(String),

    #[error("Certificate error: {0}")]
    Certificate(String),

    #[error("Rewrite error: {0}")]
    Rewrite(String),

    #[error("Cache error: {0}")]
    Cache(String),

    #[error("Rate limit error: {0}")]
    RateLimit(String),

    #[error("Auth error: {0}")]
    Auth(String),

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