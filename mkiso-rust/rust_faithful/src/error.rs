//! Error types for rustos-mkiso

use std::fmt;
use thiserror::Error;

/// Result type alias for rustos-mkiso operations
pub type Result<T> = std::result::Result<T, MkisoError>;

/// Main error type for rustos-mkiso
#[derive(Error, Debug)]
pub enum MkisoError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    
    #[error("Configuration error: {0}")]
    Config(String),
    
    #[error("Invalid profile: {0}")]
    InvalidProfile(String),
    
    #[error("Required tool not found: {0}")]
    MissingTool(String),
    
    #[error("Package resolution failed: {0}")]
    PackageResolution(String),
    
    #[error("Package installation failed: {0}")]
    PackageInstallation(String),
    
    #[error("Rootfs creation failed: {0}")]
    RootfsCreation(String),
    
    #[error("Initramfs generation failed: {0}")]
    InitramfsGeneration(String),
    
    #[error("Bootloader configuration failed: {0}")]
    BootloaderConfig(String),
    
    #[error("SquashFS creation failed: {0}")]
    SquashfsCreation(String),
    
    #[error("ISO creation failed: {0}")]
    IsoCreation(String),
    
    #[error("Compression failed: {0}")]
    Compression(String),
    
    #[error("GPG signing failed: {0}")]
    GpgSigning(String),
    
    #[error("Checksum generation failed: {0}")]
    ChecksumGeneration(String),
    
    #[error("Verification failed: {0}")]
    Verification(String),
    
    #[error("Other error: {0}")]
    Other(String),
    
    #[error("TOML parsing error: {0}")]
    Toml(#[from] toml::de::Error),
    
    #[error("TOML serialization error: {0}")]
    TomlSer(#[from] toml::ser::Error),
    
    #[error("WalkDir error: {0}")]
    WalkDir(#[from] walkdir::Error),
}

impl From<anyhow::Error> for MkisoError {
    fn from(err: anyhow::Error) -> Self {
        MkisoError::Other(err.to_string())
    }
}