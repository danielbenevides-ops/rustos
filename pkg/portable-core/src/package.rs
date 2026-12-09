//! Package types and metadata structures.

use std::collections::HashMap;
use std::path::PathBuf;
use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};
use uuid::Uuid;
use semver::Version;
use crate::{Error, Result, Hash, HashAlgorithm, CompressionAlgorithm, Signature};

/// Package format identifier
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PackageFormat {
    /// AppImage-like format (squashfs + desktop entry)
    AppImage,
    /// Flatpak-like runtime (OSTree + bubblewrap)
    Flatpak,
    /// Snap-like confinement (Landlock + seccomp)
    Snap,
    /// XBPS native format
    Xbps,
    /// Generic portable format (our unified format)
    Portable,
}

impl PackageFormat {
    /// Get the file extension for this format
    pub fn extension(&self) -> &'static str {
        match self {
            PackageFormat::AppImage => "appimage",
            PackageFormat::Flatpak => "flatpak",
            PackageFormat::Snap => "snap",
            PackageFormat::Xbps => "xbps",
            PackageFormat::Portable => "portable",
        }
    }

    /// Get the MIME type for this format
    pub fn mime_type(&self) -> &'static str {
        match self {
            PackageFormat::AppImage => "application/x-appimage",
            PackageFormat::Flatpak => "application/x-flatpak",
            PackageFormat::Snap => "application/x-snap",
            PackageFormat::Xbps => "application/x-xbps",
            PackageFormat::Portable => "application/x-portable-package",
        }
    }

    /// Check if this format requires root for installation
    pub fn requires_root(&self) -> bool {
        match self {
            PackageFormat::AppImage => false,
            PackageFormat::Flatpak => false,
            PackageFormat::Snap => false,
            PackageFormat::Xbps => true,
            PackageFormat::Portable => false,
        }
    }

    /// Check if this format supports sandboxing
    pub fn supports_sandbox(&self) -> bool {
        match self {
            PackageFormat::AppImage => false,
            PackageFormat::Flatpak => true,
            PackageFormat::Snap => true,
            PackageFormat::Xbps => false,
            PackageFormat::Portable => true,
        }
    }

    /// Check if this format supports delta updates
    pub fn supports_delta(&self) -> bool {
        match self {
            PackageFormat::AppImage => true,
            PackageFormat::Flatpak => true,
            PackageFormat::Snap => true,
            PackageFormat::Xbps => true,
            PackageFormat::Portable => true,
        }
    }

    /// Check if this format supports atomic updates
    pub fn supports_atomic(&self) -> bool {
        match self {
            PackageFormat::AppImage => false,
            PackageFormat::Flatpak => true,
            PackageFormat::Snap => true,
            PackageFormat::Xbps => false,
            PackageFormat::Portable => true,
        }
    }
}

impl fmt::Display for PackageFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.extension())
    }
}

impl std::str::FromStr for PackageFormat {
    type Err = Error;
    fn from_str(s: &str) -> Result<Self> {
        match s.to_lowercase().as_str() {
            "appimage" => Ok(PackageFormat::AppImage),
            "flatpak" => Ok(PackageFormat::Flatpak),
            "snap" => Ok(PackageFormat::Snap),
            "xbps" => Ok(PackageFormat::Xbps),
            "portable" => Ok(PackageFormat::Portable),
            _ => Err(Error::invalid_format(format!("Unknown package format: {}", s))),
        }
    }
}

/// Package kind/category
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PackageKind {
    /// Application package
    Application,
    /// Runtime/library package
    Runtime,
    /// Base system package
    Base,
    /// Development package (headers, static libs)
    Development,
    /// Documentation package
    Documentation,
    /// Locale/translation package
    Locale,
    /// Debug symbols package
    Debug,
    /// Source package
    Source,
    /// Meta package (depends on others)
    Meta,
    /// Firmware package
    Firmware,
}

impl fmt::Display for PackageKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PackageKind::Application => write!(f, "application"),
            PackageKind::Runtime => write!(f, "runtime"),
            PackageKind::Base => write!(f, "base"),
            PackageKind::Development => write!(f, "development"),
            PackageKind::Documentation => write!(f, "documentation"),
            PackageKind::Locale => write!(f, "locale"),
            PackageKind::Debug => write!(f, "debug"),
            PackageKind::Source => write!(f, "source"),
            PackageKind::Meta => write!(f, "meta"),
            PackageKind::Firmware => write!(f, "firmware"),
        }
    }
}

/// Package architecture
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Architecture {
    X86_64,
    Aarch64,
    Armv7,
    Riscv64,
    Ppc64le,
    S390x,
    Loongarch64,
    Wasm32,
    Wasm64,
    Any,
}

impl Architecture {
    /// Get the current host architecture
    pub fn host() -> Self {
        #[cfg(target_arch = "x86_64")]
        return Architecture::X86_64;
        #[cfg(target_arch = "aarch64")]
        return Architecture::Aarch64;
        #[cfg(target_arch = "arm")]
        return Architecture::Armv7;
        #[cfg(target_arch = "riscv64")]
        return Architecture::Riscv64;
        #[cfg(target_arch = "powerpc64")]
        return Architecture::Ppc64le;
        #[cfg(target_arch = "s390x")]
        return Architecture::S390x;
        #[cfg(target_arch = "loongarch64")]
        return Architecture::Loongarch64;
        #[cfg(target_arch = "wasm32")]
        return Architecture::Wasm32;
        #[cfg(target_arch = "wasm64")]
        return Architecture::Wasm64;
        #[cfg(not(any(
            target_arch = "x86_64",
            target_arch = "aarch64",
            target_arch = "arm",
            target_arch = "riscv64",
            target_arch = "powerpc64",
            target_arch = "s390x",
            target_arch = "loongarch64",
            target_arch = "wasm32",
            target_arch = "wasm64",
        )))]
        return Architecture::Any;
    }

    /// Check if this architecture is compatible with another
    pub fn compatible_with(&self, other: Architecture) -> bool {
        *self == other || *self == Architecture::Any || other == Architecture::Any
    }
}

impl fmt::Display for Architecture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Architecture::X86_64 => write!(f, "x86_64"),
            Architecture::Aarch64 => write!(f, "aarch64"),
            Architecture::Armv7 => write!(f, "armv7"),
            Architecture::Riscv64 => write!(f, "riscv64"),
            Architecture::Ppc64le => write!(f, "ppc64le"),
            Architecture::S390x => write!(f, "s390x"),
            Architecture::Loongarch64 => write!(f, "loongarch64"),
            Architecture::Wasm32 => write!(f, "wasm32"),
            Architecture::Wasm64 => write!(f, "wasm64"),
            Architecture::Any => write!(f, "any"),
        }
    }
}

/// Package metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageMetadata {
    /// Unique package identifier (UUID)
    pub id: Uuid,
    /// Package name
    pub name: String,
    /// Package version (stored as string for serialization)
    pub version: String,
    /// Package format
    pub format: PackageFormat,
    /// Package kind
    pub kind: PackageKind,
    /// Target architecture
    pub architecture: Architecture,
    /// Package description
    pub description: String,
    /// Package summary (short)
    pub summary: Option<String>,
    /// Package homepage
    pub homepage: Option<String>,
    /// Package license (SPDX)
    pub license: String,
    /// Package maintainer
    pub maintainer: Option<String>,
    /// Package vendor
    pub vendor: Option<String>,
    /// Build timestamp
    pub build_time: DateTime<Utc>,
    /// Package size in bytes (installed)
    pub installed_size: u64,
    /// Package size in bytes (download)
    pub download_size: u64,
    /// SHA256 hash of package contents
    pub hash: Hash,
    /// Compression algorithm used
    pub compression: CompressionAlgorithm,
    /// Compression level
    pub compression_level: u32,
    /// Dependencies (name -> version constraint)
    pub depends: HashMap<String, String>,
    /// Optional dependencies
    pub optdepends: HashMap<String, String>,
    /// Build dependencies
    pub makedepends: HashMap<String, String>,
    /// Check dependencies
    pub checkdepends: HashMap<String, String>,
    /// Provides (virtual packages)
    pub provides: Vec<String>,
    /// Conflicts with packages
    pub conflicts: Vec<String>,
    /// Replaces packages
    pub replaces: Vec<String>,
    /// Package groups
    pub groups: Vec<String>,
    /// Backup files (config files to preserve)
    pub backup: Vec<PathBuf>,
    /// Package changelog
    pub changelog: Option<String>,
    /// Package signatures
    pub signatures: Vec<Signature>,
    /// Custom metadata
    pub custom: HashMap<String, serde_json::Value>,
}

impl PackageMetadata {
    /// Create a new package metadata with defaults
    pub fn new(name: String, version: String, format: PackageFormat) -> Self {
        Self {
            id: Uuid::new_v4(),
            name,
            version,
            format,
            kind: PackageKind::Application,
            architecture: Architecture::host(),
            description: String::new(),
            summary: None,
            homepage: None,
            license: "MIT".to_string(),
            maintainer: None,
            vendor: None,
            build_time: Utc::now(),
            installed_size: 0,
            download_size: 0,
            hash: Hash::empty(),
            compression: CompressionAlgorithm::Zstd,
            compression_level: 3,
            depends: HashMap::new(),
            optdepends: HashMap::new(),
            makedepends: HashMap::new(),
            checkdepends: HashMap::new(),
            provides: Vec::new(),
            conflicts: Vec::new(),
            replaces: Vec::new(),
            groups: Vec::new(),
            backup: Vec::new(),
            changelog: None,
            signatures: Vec::new(),
            custom: HashMap::new(),
        }
    }

    /// Get the full package identifier (name-version-arch)
    pub fn full_name(&self) -> String {
        format!("{}-{}-{}", self.name, self.version, self.architecture)
    }

    /// Get the package filename
    pub fn filename(&self) -> String {
        format!("{}.{}", self.full_name(), self.format.extension())
    }

    /// Verify all signatures (placeholder - requires package data)
    pub fn verify_signatures(&self, _policy: &crate::VerificationPolicy) -> Result<()> {
        // Signature verification requires package data - implement when needed
        Ok(())
    }

    /// Add a signature
    pub fn add_signature(&mut self, signature: Signature) {
        self.signatures.push(signature);
    }
}

/// Main package structure
#[derive(Debug, Clone)]
pub struct Package {
    /// Package metadata
    pub metadata: PackageMetadata,
    /// Package manifest
    pub manifest: crate::Manifest,
    /// Package data (compressed payload)
    pub data: Vec<u8>,
    /// Package file path (if loaded from disk)
    pub path: Option<PathBuf>,
}

impl Package {
    /// Create a new package
    pub fn new(metadata: PackageMetadata, manifest: crate::Manifest, data: Vec<u8>) -> Self {
        Self {
            metadata,
            manifest,
            data,
            path: None,
        }
    }

    /// Load a package from file
    pub async fn load(path: &PathBuf) -> Result<Self> {
        // Implementation depends on format - delegated to format-specific crates
        Err(Error::Unsupported("Package loading is format-specific".into()))
    }

    /// Save package to file
    pub async fn save(&self, path: &PathBuf) -> Result<()> {
        // Implementation depends on format - delegated to format-specific crates
        Err(Error::Unsupported("Package saving is format-specific".into()))
    }

    /// Verify package integrity
    pub fn verify(&self) -> Result<()> {
        // Verify hash
        let computed = crate::Hash::compute(&self.data, self.metadata.hash.algorithm);
        if computed != self.metadata.hash {
            return Err(Error::checksum_mismatch(
                self.metadata.hash.to_hex(),
                computed.to_hex(),
            ));
        }
        Ok(())
    }

    /// Get package size
    pub fn size(&self) -> u64 {
        self.data.len() as u64
    }
}

use std::fmt;