//! Error types for runit-core

use std::fmt;
use thiserror::Error;

/// Result type alias for runit-core
pub type Result<T> = std::result::Result<T, Error>;

/// Core error types
#[derive(Error, Debug)]
pub enum Error {
    /// I/O error
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// Service not found
    #[error("Service not found: {0}")]
    ServiceNotFound(String),

    /// Service already exists
    #[error("Service already exists: {0}")]
    ServiceExists(String),

    /// Invalid service name
    #[error("Invalid service name: {0}")]
    InvalidServiceName(String),

    /// Service not running
    #[error("Service not running: {0}")]
    NotRunning(String),

    /// Service already running
    #[error("Service already running: {0}")]
    AlreadyRunning(String),

    /// Invalid service state for operation
    #[error("Invalid state for operation: {0} (current state: {1})")]
    InvalidState(String, String),

    /// Dependency error
    #[error("Dependency error: {0}")]
    Dependency(#[from] DependencyError),

    /// Configuration error
    #[error("Configuration error: {0}")]
    Config(#[from] ConfigError),

    /// Supervision error
    #[error("Supervision error: {0}")]
    Supervision(String),

    /// Process error
    #[error("Process error: {0}")]
    Process(#[from] ProcessError),

    /// Signal error
    #[error("Signal error: {0}")]
    Signal(#[from] SignalError),

    /// IPC error
    #[error("IPC error: {0}")]
    Ipc(#[from] IpcError),

    /// Cgroups error
    #[error("Cgroups error: {0}")]
    Cgroups(String),

    /// Permission denied
    #[error("Permission denied: {0}")]
    PermissionDenied(String),

    /// Timeout
    #[error("Operation timed out: {0}")]
    Timeout(String),

    /// Serialization error
    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    /// TOML parsing error
    #[error("TOML parsing error: {0}")]
    Toml(#[from] toml::de::Error),

    /// Glob pattern error
    #[error("Glob pattern error: {0}")]
    Glob(#[from] glob::PatternError),

    /// Walkdir error
    #[error("Directory walk error: {0}")]
    Walkdir(#[from] walkdir::Error),

    /// Notify error
    #[error("File watch error: {0}")]
    Notify(#[from] notify::Error),

    /// UUID error
    #[error("UUID error: {0}")]
    Uuid(#[from] uuid::Error),

    /// Nix error
    #[error("System call error: {0}")]
    Nix(#[from] nix::Error),

    /// Generic error
    #[error("{0}")]
    Other(String),
}

/// Dependency-related errors
#[derive(Error, Debug)]
pub enum DependencyError {
    #[error("Circular dependency detected: {0}")]
    Circular(String),

    #[error("Missing dependency: {0}")]
    Missing(String),

    #[error("Dependency not satisfied: {0}")]
    NotSatisfied(String),

    #[error("Dependency conflict: {0}")]
    Conflict(String),

    #[error("Invalid dependency specification: {0}")]
    InvalidSpec(String),
}

/// Configuration-related errors
#[derive(Error, Debug)]
pub enum ConfigError {
    #[error("Missing required field: {0}")]
    MissingField(String),

    #[error("Invalid value for {field}: {value}")]
    InvalidValue { field: String, value: String },

    #[error("Configuration file not found: {0}")]
    NotFound(String),

    #[error("Invalid configuration syntax: {0}")]
    InvalidSyntax(String),

    #[error("Configuration validation failed: {0}")]
    ValidationFailed(String),
}

/// Process-related errors
#[derive(Error, Debug)]
pub enum ProcessError {
    #[error("Failed to spawn process: {0}")]
    SpawnFailed(String),

    #[error("Process exited with code {code}: {msg}")]
    Exited { code: i32, msg: String },

    #[error("Process killed by signal {signal}: {msg}")]
    Signaled { signal: i32, msg: String },

    #[error("Process not found: {0}")]
    NotFound(String),

    #[error("Failed to wait for process: {0}")]
    WaitFailed(String),

    #[error("Process group error: {0}")]
    ProcessGroup(String),

    #[error("Resource limit error: {0}")]
    ResourceLimit(String),

    #[error("Failed to send signal: {0}")]
    SendFailed(String),
}

/// Signal-related errors
#[derive(Error, Debug)]
pub enum SignalError {
    #[error("Invalid signal: {0}")]
    InvalidSignal(String),

    #[error("Failed to send signal: {0}")]
    SendFailed(String),

    #[error("Signal handler error: {0}")]
    HandlerError(String),

    #[error("Signal mask error: {0}")]
    MaskError(String),
}

/// IPC-related errors
#[derive(Error, Debug)]
pub enum IpcError {
    #[error("Socket error: {0}")]
    Socket(String),

    #[error("Connection refused")]
    ConnectionRefused,

    #[error("Connection reset")]
    ConnectionReset,

    #[error("Protocol error: {0}")]
    Protocol(String),

    #[error("Message too large: {0} bytes")]
    MessageTooLarge(usize),

    #[error("Invalid message format: {0}")]
    InvalidFormat(String),

    #[error("Timeout waiting for response")]
    Timeout,
}

impl From<anyhow::Error> for Error {
    fn from(err: anyhow::Error) -> Self {
        Error::Other(err.to_string())
    }
}

impl From<Box<dyn std::error::Error + Send + Sync>> for Error {
    fn from(err: Box<dyn std::error::Error + Send + Sync>) -> Self {
        Error::Other(err.to_string())
    }
}