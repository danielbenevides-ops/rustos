//! Error types for nftables operations

use std::fmt;
use thiserror::Error;

/// Result type alias for nftables operations
pub type Result<T> = std::result::Result<T, Error>;

/// Errors that can occur during nftables operations
#[derive(Error, Debug)]
pub enum Error {
    /// Netlink communication error
    #[error("Netlink error: {0}")]
    Netlink(#[from] nix::Error),

    /// I/O error
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// Serialization/deserialization error
    #[error("Serialization error: {0}")]
    Serde(#[from] serde_json::Error),

    /// Invalid rule or configuration
    #[error("Invalid configuration: {0}")]
    InvalidConfig(String),

    /// Rule not found
    #[error("Rule not found: {0}")]
    NotFound(String),

    /// Permission denied (requires root/CAP_NET_ADMIN)
    #[error("Permission denied: requires root or CAP_NET_ADMIN")]
    PermissionDenied,

    /// nftables kernel module not loaded
    #[error("nftables kernel module not loaded")]
    ModuleNotLoaded,

    /// Table already exists
    #[error("Table already exists: {0}")]
    TableExists(String),

    /// Chain already exists
    #[error("Chain already exists: {0}")]
    ChainExists(String),

    /// Set already exists
    #[error("Set already exists: {0}")]
    SetExists(String),

    /// Invalid handle
    #[error("Invalid handle: {0}")]
    InvalidHandle(String),

    /// Operation not supported
    #[error("Operation not supported: {0}")]
    Unsupported(String),

    /// Timeout waiting for response
    #[error("Operation timed out")]
    Timeout,

    /// Hook execution error
    #[error("Hook error: {0}")]
    Hook(String),

    /// Service management error
    #[error("Service error: {0}")]
    Service(String),
}

impl Error {
    /// Check if this error is a permission error
    pub fn is_permission_denied(&self) -> bool {
        matches!(self, Error::PermissionDenied)
    }

    /// Check if this error indicates the nftables module is not loaded
    pub fn is_module_not_loaded(&self) -> bool {
        matches!(self, Error::ModuleNotLoaded)
    }
}