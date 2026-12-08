//! Core types and traits for the portable package format.
//! Provides shared data structures, error types, and common utilities.

pub mod error;
pub mod package;
pub mod manifest;
pub mod signature;
pub mod hash;
pub mod compression;
pub mod sandbox;
pub mod desktop;
pub mod repository;
pub mod delta;
pub mod atomic;
pub mod installer;
pub mod util;

pub use error::{Error, Result};
pub use package::{Package, PackageFormat, PackageMetadata, PackageKind};
pub use manifest::{Manifest, ManifestEntry, FileEntry, DirectoryEntry, SymlinkEntry, DeviceEntry};
pub use signature::{Signature, SignatureAlgorithm, PublicKey, PrivateKey, KeyPair, SignedData, VerificationPolicy};
pub use hash::{Hash, HashAlgorithm, Hasher, HashVerify};
pub use compression::{Compression, CompressionAlgorithm, CompressionLevel};
pub use sandbox::{SandboxProfile, SandboxRule, SandboxAction, NetworkAccess, FilesystemAccess, IpcAccess};
pub use desktop::{DesktopEntry, MimeType, IconTheme, DesktopIntegration};
pub use repository::{Repository, RepositoryIndex, RepositoryMetadata, PackageRef, Channel};
pub use delta::{Delta, DeltaAlgorithm, DeltaMetadata, Patch, PatchFormat};
pub use atomic::{AtomicUpdate, Partition, PartitionLayout, Bootloader, RollbackManager};
pub use installer::{Installer, InstallConfig, InstallProgress, InstallHook, HookStage};
pub use util::{ByteSize, ProgressReporter, TempDir, AtomicWrite, FileLock};

/// Current version of the portable package format
pub const FORMAT_VERSION: &str = "1.0.0";

/// Magic bytes for portable package identification
pub const MAGIC_BYTES: &[u8] = b"PORTABLE\0";

/// Maximum package size (16 GiB)
pub const MAX_PACKAGE_SIZE: u64 = 16 * 1024 * 1024 * 1024;

/// Default compression algorithm
pub const DEFAULT_COMPRESSION: CompressionAlgorithm = CompressionAlgorithm::Zstd;

/// Default hash algorithm
pub const DEFAULT_HASH_ALGORITHM: HashAlgorithm = HashAlgorithm::Blake3;

/// Default signature algorithm
pub const DEFAULT_SIGNATURE_ALGORITHM: SignatureAlgorithm = SignatureAlgorithm::Ed25519;