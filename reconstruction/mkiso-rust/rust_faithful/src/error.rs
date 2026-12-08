//! Error types for mkiso

use std::fmt;
use std::io;
use thiserror::Error;

/// Result type alias for mkiso operations
pub type Result<T> = std::result::Result<T, MkisoError>;

/// Main error type for mkiso
#[derive(Debug, Error)]
pub enum MkisoError {
    #[error("I/O error: {0}")]
    Io(#[from] io::Error),

    #[error("XBPS error: {0}")]
    Xbps(String),

    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Package not found: {0}")]
    PackageNotFound(String),

    #[error("Dependency resolution failed: {0}")]
    DependencyResolution(String),

    #[error("Rootfs creation failed: {0}")]
    RootfsCreation(String),

    #[error("Bootloader configuration failed: {0}")]
    BootloaderConfig(String),

    #[error("Initramfs generation failed: {0}")]
    InitramfsGeneration(String),

    #[error("ISO creation failed: {0}")]
    IsoCreation(String),

    #[error("GPG signing failed: {0}")]
    GpgSigning(String),

    #[error("Checksum generation failed: {0}")]
    ChecksumGeneration(String),

    #[error("Invalid architecture: {0}")]
    InvalidArchitecture(String),

    #[error("Invalid profile: {0}")]
    InvalidProfile(String),

    #[error("Missing required tool: {0}")]
    MissingTool(String),

    #[error("Permission denied: {0}")]
    PermissionDenied(String),

    #[error("Not enough disk space: {0}")]
    NotEnoughSpace(String),

    #[error("Invalid kernel parameters: {0}")]
    InvalidKernelParams(String),

    #[error("Overlay error: {0}")]
    Overlay(String),

    #[error("Parse error: {0}")]
    Parse(#[from] toml::de::Error),

    #[error("Serialization error: {0}")]
    Serialization(#[from] toml::ser::Error),

    #[error("Walkdir error: {0}")]
    Walkdir(#[from] walkdir::Error),

    #[error("Tar error: {0}")]
    Tar(#[from] tar::Error),

    #[error("Compression error: {0}")]
    Compression(String),

    #[error("ISO9660 error: {0}")]
    Iso9660(String),

    #[error("CPIO error: {0}")]
    Cpio(String),

    #[error("GPG error: {0}")]
    Gpg(#[from] sequoia_openpgp::Error),

    #[error("UUID error: {0}")]
    Uuid(#[from] uuid::Error),

    #[error("Other error: {0}")]
    Other(String),
}

impl From<anyhow::Error> for MkisoError {
    fn from(err: anyhow::Error) -> Self {
        MkisoError::Other(err.to_string())
    }
}