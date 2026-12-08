//! Error types for network manager

use std::fmt;
use thiserror::Error;

/// Result type alias for network manager operations
pub type Result<T> = std::result::Result<T, Error>;

/// Errors that can occur during network manager operations
#[derive(Error, Debug)]
pub enum Error {
    /// I/O error
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// Serialization/deserialization error
    #[error("Serialization error: {0}")]
    Serde(#[from] serde_json::Error),

    /// TOML parsing error
    #[error("TOML error: {0}")]
    Toml(#[from] toml::de::Error),

    /// Configuration error
    #[error("Configuration error: {0}")]
    Config(String),

    /// Device not found
    #[error("Device not found: {0}")]
    DeviceNotFound(String),

    /// Connection not found
    #[error("Connection not found: {0}")]
    ConnectionNotFound(String),

    /// Invalid device state
    #[error("Invalid device state: {0}")]
    InvalidState(String),

    /// Permission denied
    #[error("Permission denied: requires root or CAP_NET_ADMIN")]
    PermissionDenied,

    /// D-Bus error
    #[error("D-Bus error: {0}")]
    DBus(#[from] zbus::Error),

    /// D-Bus fdo error
    #[error("D-Bus fdo error: {0}")]
    DBusFdo(#[from] zbus::fdo::Error),

    /// DHCP error
    #[error("DHCP error: {0}")]
    Dhcp(String),

    /// WiFi error
    #[error("WiFi error: {0}")]
    Wifi(String),

    /// VPN error
    #[error("VPN error: {0}")]
    Vpn(String),

    /// IP address error
    #[error("IP address error: {0}")]
    Ip(String),

    /// Netlink error
    #[error("Netlink error: {0}")]
    Netlink(#[from] nix::Error),

    /// wpa_supplicant error
    #[error("wpa_supplicant error: {0}")]
    WpaSupplicant(String),

    /// Service error
    #[error("Service error: {0}")]
    Service(String),

    /// Timeout
    #[error("Operation timed out")]
    Timeout,

    /// Not supported
    #[error("Operation not supported: {0}")]
    Unsupported(String),
}

impl Error {
    /// Check if this error is a permission error
    pub fn is_permission_denied(&self) -> bool {
        matches!(self, Error::PermissionDenied)
    }

    /// Check if this error indicates a device was not found
    pub fn is_device_not_found(&self) -> bool {
        matches!(self, Error::DeviceNotFound(_))
    }

    /// Check if this error indicates a connection was not found
    pub fn is_connection_not_found(&self) -> bool {
        matches!(self, Error::ConnectionNotFound(_))
    }
}