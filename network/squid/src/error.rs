//! Error types for Squid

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

    #[error("Cache error: {0}")]
    Cache(String),

    #[error("Cache directory error: {0}")]
    CacheDir(String),

    #[error("Access control error: {0}")]
    AccessControl(String),

    #[error("Invalid ACL: {0}")]
    InvalidAcl(String),

    #[error("ACL not found: {0}")]
    AclNotFound(String),

    #[error("Proxy error: {0}")]
    Proxy(String),

    #[error("FTP error: {0}")]
    Ftp(String),

    #[error("ICP error: {0}")]
    Icp(String),

    #[error("HTCP error: {0}")]
    Htcp(String),

    #[error("Auth error: {0}")]
    Auth(String),

    #[error("SSL error: {0}")]
    Ssl(String),

    #[error("Certificate error: {0}")]
    Certificate(String),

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