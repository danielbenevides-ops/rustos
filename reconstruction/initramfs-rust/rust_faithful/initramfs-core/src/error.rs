//! Error types for initramfs generation

use std::{fmt, io};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum Error {
    #[error("I/O error: {0}")]
    Io(#[from] io::Error),

    #[error("CPIO error: {0}")]
    Cpio(String),

    #[error("Compression error: {0}")]
    Compression(String),

    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Kernel module error: {0}")]
    Module(String),

    #[error("Kernel version detection error: {0}")]
    KernelVersion(String),

    #[error("Installation error: {0}")]
    Install(String),

    #[error("Dependency resolution error: {0}")]
    Dependency(String),

    #[error("File not found: {0}")]
    NotFound(String),

    #[error("Invalid argument: {0}")]
    InvalidArgument(String),

    #[error("Parse error: {0}")]
    Parse(String),

    #[error("Walkdir error: {0}")]
    Walkdir(#[from] walkdir::Error),

    #[error("Glob error: {0}")]
    Glob(#[from] glob::PatternError),

    #[error("Regex error: {0}")]
    Regex(#[from] regex::Error),

    #[error("Toml error: {0}")]
    Toml(#[from] toml::de::Error),

    #[error("Serialize error: {0}")]
    Serialize(#[from] toml::ser::Error),

    #[error("Goblin error: {0}")]
    Goblin(String),

    #[error("Object error: {0}")]
    Object(#[from] object::Error),

    #[error("Nix error: {0}")]
    Nix(String),

    #[error("UTF-8 error: {0}")]
    Utf8(#[from] std::str::Utf8Error),

    #[error("String conversion error: {0}")]
    StringConversion(#[from] std::string::FromUtf8Error),

    #[error("Lock error: {0}")]
    Lock(String),

    #[error("Timeout error")]
    Timeout,
}

pub type Result<T> = std::result::Result<T, Error>;