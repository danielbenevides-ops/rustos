//! Error types for DNS resolver

use std::fmt;
use thiserror::Error;

/// Result type alias
pub type Result<T> = std::result::Result<T, Error>;

/// Errors
#[derive(Error, Debug)]
pub enum Error {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("DNS protocol error: {0}")]
    Protocol(String),

    #[error("Resolution failed: {0}")]
    ResolutionFailed(String),

    #[error("Server failed: {0}")]
    ServerFailed(String),

    #[error("Timeout: {0}")]
    Timeout(String),

    #[error("No servers configured")]
    NoServers,

    #[error("Cache error: {0}")]
    Cache(String),

    #[error("DoH error: {0}")]
    DoH(String),

    #[error("DoT error: {0}")]
    DoT(String),

    #[error("mDNS error: {0}")]
    Mdns(String),

    #[error("LLMNR error: {0}")]
    Llmnr(String),

    #[error("DNSSEC validation failed: {0}")]
    DnssecFailed(String),

    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Serialization error: {0}")]
    Serde(#[from] serde_json::Error),

    #[error("TOML error: {0}")]
    Toml(#[from] toml::de::Error),

    #[error("TLS error: {0}")]
    Tls(String),

    #[error("D-Bus error: {0}")]
    DBus(#[from] zbus::Error),

    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Permission denied")]
    PermissionDenied,
}