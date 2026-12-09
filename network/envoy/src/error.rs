//! Error types for Envoy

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

    #[error("Invalid listener: {0}")]
    InvalidListener(String),

    #[error("Listener not found: {0}")]
    ListenerNotFound(String),

    #[error("Invalid cluster: {0}")]
    InvalidCluster(String),

    #[error("Cluster not found: {0}")]
    ClusterNotFound(String),

    #[error("Invalid route: {0}")]
    InvalidRoute(String),

    #[error("Route not found: {0}")]
    RouteNotFound(String),

    #[error("Invalid filter: {0}")]
    InvalidFilter(String),

    #[error("Filter not found: {0}")]
    FilterNotFound(String),

    #[error("xDS error: {0}")]
    Xds(String),

    #[error("TLS error: {0}")]
    Tls(String),

    #[error("Certificate error: {0}")]
    Certificate(String),

    #[error("Health check error: {0}")]
    HealthCheck(String),

    #[error("Circuit breaker error: {0}")]
    CircuitBreaker(String),

    #[error("Rate limit error: {0}")]
    RateLimit(String),

    #[error("Serialization error: {0}")]
    Serde(#[from] serde_json::Error),

    #[error("TOML error: {0}")]
    Toml(#[from] toml::de::Error),

    #[error("Protobuf error: {0}")]
    Protobuf(String),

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