//! Error types for the portable package format.

use std::fmt;
use std::io;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum Error {
    #[error("I/O error: {0}")]
    Io(#[from] io::Error),

    #[error("Walkdir error: {0}")]
    Walkdir(#[from] walkdir::Error),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("Bincode error: {0}")]
    Bincode(String),

    #[error("TOML parse error: {0}")]
    TomlParse(#[from] toml::de::Error),

    #[error("TOML serialize error: {0}")]
    TomlSerialize(#[from] toml::ser::Error),

    #[error("Invalid package format: {0}")]
    InvalidFormat(String),

    #[error("Package not found: {0}")]
    NotFound(String),

    #[error("Package already exists: {0}")]
    AlreadyExists(String),

    #[error("Checksum mismatch: expected {expected}, got {actual}")]
    ChecksumMismatch { expected: String, actual: String },

    #[error("Signature verification failed: {0}")]
    SignatureVerification(String),

    #[error("Invalid signature: {0}")]
    InvalidSignature(String),

    #[error("Key error: {0}")]
    KeyError(String),

    #[error("Compression error: {0}")]
    Compression(String),

    #[error("Decompression error: {0}")]
    Decompression(String),

    #[error("Delta error: {0}")]
    Delta(String),

    #[error("Patch application failed: {0}")]
    PatchFailed(String),

    #[error("Sandbox error: {0}")]
    Sandbox(String),

    #[error("Landlock error: {0}")]
    Landlock(String),

    #[error("Seccomp error: {0}")]
    Seccomp(String),

    #[error("Permission denied: {0}")]
    PermissionDenied(String),

    #[error("Atomic update error: {0}")]
    AtomicUpdate(String),

    #[error("Rollback error: {0}")]
    Rollback(String),

    #[error("Repository error: {0}")]
    Repository(String),

    #[error("Index error: {0}")]
    Index(String),

    #[error("Installation error: {0}")]
    Installation(String),

    #[error("Uninstallation error: {0}")]
    Uninstallation(String),

    #[error("Desktop integration error: {0}")]
    DesktopIntegration(String),

    #[error("Invalid manifest: {0}")]
    InvalidManifest(String),

    #[error("Dependency error: {0}")]
    Dependency(String),

    #[error("Version conflict: {0}")]
    VersionConflict(String),

    #[error("Unsupported operation: {0}")]
    Unsupported(String),

    #[error("Configuration error: {0}")]
    Configuration(String),

    #[error("Network error: {0}")]
    Network(String),

    #[error("Timeout: {0}")]
    Timeout(String),

    #[error("Cancelled")]
    Cancelled,

    #[error("Internal error: {0}")]
    Internal(String),

    #[error("UTF-8 error: {0}")]
    Utf8(#[from] std::string::FromUtf8Error),

    #[error("Path error: {0}")]
    Path(String),

    #[error("Lock error: {0}")]
    Lock(String),
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    /// Create an internal error
    pub fn internal(msg: impl Into<String>) -> Self {
        Self::Internal(msg.into())
    }

    /// Create an invalid format error
    pub fn invalid_format(msg: impl Into<String>) -> Self {
        Self::InvalidFormat(msg.into())
    }

    /// Create a not found error
    pub fn not_found(msg: impl Into<String>) -> Self {
        Self::NotFound(msg.into())
    }

    /// Create a checksum mismatch error
    pub fn checksum_mismatch(expected: impl Into<String>, actual: impl Into<String>) -> Self {
        Self::ChecksumMismatch {
            expected: expected.into(),
            actual: actual.into(),
        }
    }

    /// Create a signature verification error
    pub fn signature_verification(msg: impl Into<String>) -> Self {
        Self::SignatureVerification(msg.into())
    }

    /// Create a sandbox error
    pub fn sandbox(msg: impl Into<String>) -> Self {
        Self::Sandbox(msg.into())
    }

    /// Create an atomic update error
    pub fn atomic_update(msg: impl Into<String>) -> Self {
        Self::AtomicUpdate(msg.into())
    }

    /// Create a repository error
    pub fn repository(msg: impl Into<String>) -> Self {
        Self::Repository(msg.into())
    }

    /// Create an installation error
    pub fn installation(msg: impl Into<String>) -> Self {
        Self::Installation(msg.into())
    }
}

/// Extension trait for converting any error into our Error type
pub trait IntoPortableError<T> {
    fn into_portable(self, context: impl Into<String>) -> Result<T>;
}

impl<T, E: std::error::Error + Send + Sync + 'static> IntoPortableError<T> for std::result::Result<T, E> {
    fn into_portable(self, context: impl Into<String>) -> Result<T> {
        self.map_err(|e| Error::Internal(format!("{}: {}", context.into(), e)))
    }
}