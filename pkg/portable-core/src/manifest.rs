//! Package manifest - describes package contents and file metadata.

use std::collections::HashMap;
use std::path::PathBuf;
use serde::{Deserialize, Serialize};
use crate::{Hash, HashAlgorithm, FileMode, FileType};

/// Package manifest containing all file entries
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    /// Manifest version
    pub version: u32,
    /// Files in the package
    pub files: Vec<FileEntry>,
    /// Directories in the package
    pub directories: Vec<DirectoryEntry>,
    /// Symlinks in the package
    pub symlinks: Vec<SymlinkEntry>,
    /// Device nodes in the package
    pub devices: Vec<DeviceEntry>,
    /// File hashes (path -> hash)
    #[serde(default)]
    pub hashes: HashMap<PathBuf, Hash>,
    /// Extended attributes
    #[serde(default)]
    pub xattrs: HashMap<PathBuf, HashMap<String, Vec<u8>>>,
    /// File capabilities
    #[serde(default)]
    pub capabilities: HashMap<PathBuf, Vec<String>>,
    /// SELinux contexts
    #[serde(default)]
    pub selinux: HashMap<PathBuf, String>,
}

impl Manifest {
    /// Create a new empty manifest
    pub fn new() -> Self {
        Self {
            version: 1,
            files: Vec::new(),
            directories: Vec::new(),
            symlinks: Vec::new(),
            devices: Vec::new(),
            hashes: HashMap::new(),
            xattrs: HashMap::new(),
            capabilities: HashMap::new(),
            selinux: HashMap::new(),
        }
    }

    /// Add a file entry
    pub fn add_file(&mut self, entry: FileEntry) {
        let path = entry.path.clone();
        if let Some(hash) = &entry.hash {
            self.hashes.insert(path.clone(), hash.clone());
        }
        self.files.push(entry);
    }

    /// Add a directory entry
    pub fn add_directory(&mut self, entry: DirectoryEntry) {
        self.directories.push(entry);
    }

    /// Add a symlink entry
    pub fn add_symlink(&mut self, entry: SymlinkEntry) {
        self.symlinks.push(entry);
    }

    /// Add a device entry
    pub fn add_device(&mut self, entry: DeviceEntry) {
        self.devices.push(entry);
    }

    /// Get all entries sorted by path
    pub fn all_entries(&self) -> Vec<ManifestEntry> {
        let mut entries: Vec<ManifestEntry> = Vec::new();
        for f in &self.files {
            entries.push(ManifestEntry::File(f.clone()));
        }
        for d in &self.directories {
            entries.push(ManifestEntry::Directory(d.clone()));
        }
        for s in &self.symlinks {
            entries.push(ManifestEntry::Symlink(s.clone()));
        }
        for d in &self.devices {
            entries.push(ManifestEntry::Device(d.clone()));
        }
        entries.sort_by(|a, b| a.path().cmp(b.path()));
        entries
    }

    /// Find entry by path
    pub fn find(&self, path: &PathBuf) -> Option<ManifestEntry> {
        self.files.iter().find(|f| &f.path == path).map(|f| ManifestEntry::File(f.clone()))
            .or_else(|| self.directories.iter().find(|d| &d.path == path).map(|d| ManifestEntry::Directory(d.clone())))
            .or_else(|| self.symlinks.iter().find(|s| &s.path == path).map(|s| ManifestEntry::Symlink(s.clone())))
            .or_else(|| self.devices.iter().find(|d| &d.path == path).map(|d| ManifestEntry::Device(d.clone())))
    }

    /// Total number of entries
    pub fn len(&self) -> usize {
        self.files.len() + self.directories.len() + self.symlinks.len() + self.devices.len()
    }

    /// Check if manifest is empty
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Calculate total size of all files
    pub fn total_size(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }
}

impl Default for Manifest {
    fn default() -> Self {
        Self::new()
    }
}

/// Manifest entry type
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ManifestEntry {
    File(FileEntry),
    Directory(DirectoryEntry),
    Symlink(SymlinkEntry),
    Device(DeviceEntry),
}

impl ManifestEntry {
    /// Get the path of this entry
    pub fn path(&self) -> &PathBuf {
        match self {
            ManifestEntry::File(f) => &f.path,
            ManifestEntry::Directory(d) => &d.path,
            ManifestEntry::Symlink(s) => &s.path,
            ManifestEntry::Device(d) => &d.path,
        }
    }

    /// Get the file type
    pub fn file_type(&self) -> FileType {
        match self {
            ManifestEntry::File(_) => FileType::File,
            ManifestEntry::Directory(_) => FileType::Directory,
            ManifestEntry::Symlink(_) => FileType::Symlink,
            ManifestEntry::Device(d) => d.device_type,
        }
    }

    /// Get the file mode
    pub fn mode(&self) -> FileMode {
        match self {
            ManifestEntry::File(f) => f.mode,
            ManifestEntry::Directory(d) => d.mode,
            ManifestEntry::Symlink(s) => s.mode,
            ManifestEntry::Device(d) => d.mode,
        }
    }

    /// Get owner UID
    pub fn uid(&self) -> u32 {
        match self {
            ManifestEntry::File(f) => f.uid,
            ManifestEntry::Directory(d) => d.uid,
            ManifestEntry::Symlink(s) => s.uid,
            ManifestEntry::Device(d) => d.uid,
        }
    }

    /// Get owner GID
    pub fn gid(&self) -> u32 {
        match self {
            ManifestEntry::File(f) => f.gid,
            ManifestEntry::Directory(d) => d.gid,
            ManifestEntry::Symlink(s) => s.gid,
            ManifestEntry::Device(d) => d.gid,
        }
    }
}

/// File entry in manifest
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileEntry {
    /// File path relative to package root
    pub path: PathBuf,
    /// File size in bytes
    pub size: u64,
    /// File mode (permissions)
    pub mode: FileMode,
    /// Owner UID
    pub uid: u32,
    /// Owner GID
    pub gid: u32,
    /// Modification time
    pub mtime: i64,
    /// File hash for integrity verification
    pub hash: Option<Hash>,
    /// Compression algorithm (if compressed individually)
    pub compression: Option<crate::CompressionAlgorithm>,
    /// Whether this file is executable
    pub executable: bool,
    /// Whether this file is a configuration file
    pub config: bool,
    /// Whether this file should be backed up on upgrade
    pub backup: bool,
    /// Hard link target (if any)
    pub hardlink: Option<PathBuf>,
}

impl FileEntry {
    /// Create a new file entry
    pub fn new(path: PathBuf, size: u64, mode: FileMode) -> Self {
        Self {
            path,
            size,
            mode,
            uid: 0,
            gid: 0,
            mtime: 0,
            hash: None,
            compression: None,
            executable: mode.is_executable(),
            config: false,
            backup: false,
            hardlink: None,
        }
    }

    /// Set hash
    pub fn with_hash(mut self, hash: Hash) -> Self {
        self.hash = Some(hash);
        self
    }
}

/// Directory entry in manifest
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DirectoryEntry {
    /// Directory path relative to package root
    pub path: PathBuf,
    /// Directory mode (permissions)
    pub mode: FileMode,
    /// Owner UID
    pub uid: u32,
    /// Owner GID
    pub gid: u32,
    /// Modification time
    pub mtime: i64,
}

impl DirectoryEntry {
    /// Create a new directory entry
    pub fn new(path: PathBuf, mode: FileMode) -> Self {
        Self {
            path,
            mode,
            uid: 0,
            gid: 0,
            mtime: 0,
        }
    }
}

/// Symlink entry in manifest
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymlinkEntry {
    /// Symlink path relative to package root
    pub path: PathBuf,
    /// Target path
    pub target: PathBuf,
    /// Symlink mode (permissions)
    pub mode: FileMode,
    /// Owner UID
    pub uid: u32,
    /// Owner GID
    pub gid: u32,
}

impl SymlinkEntry {
    /// Create a new symlink entry
    pub fn new(path: PathBuf, target: PathBuf, mode: FileMode) -> Self {
        Self {
            path,
            target,
            mode,
            uid: 0,
            gid: 0,
        }
    }
}

/// Device entry in manifest
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceEntry {
    /// Device path relative to package root
    pub path: PathBuf,
    /// Device type
    pub device_type: FileType,
    /// Major number
    pub major: u32,
    /// Minor number
    pub minor: u32,
    /// Device mode (permissions)
    pub mode: FileMode,
    /// Owner UID
    pub uid: u32,
    /// Owner GID
    pub gid: u32,
}

impl DeviceEntry {
    /// Create a new device entry
    pub fn new(path: PathBuf, device_type: FileType, major: u32, minor: u32, mode: FileMode) -> Self {
        Self {
            path,
            device_type,
            major,
            minor,
            mode,
            uid: 0,
            gid: 0,
        }
    }
}

/// File mode (permissions)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileMode(pub u32);

impl FileMode {
    /// Create from raw mode bits
    pub fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    /// Get raw mode bits
    pub fn bits(&self) -> u32 {
        self.0
    }

    /// Check if executable
    pub fn is_executable(&self) -> bool {
        self.0 & 0o111 != 0
    }

    /// Check if readable
    pub fn is_readable(&self) -> bool {
        self.0 & 0o444 != 0
    }

    /// Check if writable
    pub fn is_writable(&self) -> bool {
        self.0 & 0o222 != 0
    }

    /// Get file type from mode
    pub fn file_type(&self) -> FileType {
        match self.0 & 0o170000 {
            0o100000 => FileType::File,
            0o040000 => FileType::Directory,
            0o120000 => FileType::Symlink,
            0o060000 => FileType::BlockDevice,
            0o020000 => FileType::CharDevice,
            0o010000 => FileType::Fifo,
            0o140000 => FileType::Socket,
            _ => FileType::Unknown,
        }
    }

    /// Create directory mode
    pub fn directory() -> Self {
        Self(0o040755)
    }

    /// Create file mode
    pub fn file() -> Self {
        Self(0o100644)
    }

    /// Create executable file mode
    pub fn executable() -> Self {
        Self(0o100755)
    }

    /// Create symlink mode
    pub fn symlink() -> Self {
        Self(0o120777)
    }
}

impl Default for FileMode {
    fn default() -> Self {
        Self::file()
    }
}

impl fmt::Display for FileMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:o}", self.0 & 0o7777)
    }
}

impl std::str::FromStr for FileMode {
    type Err = crate::Error;
    fn from_str(s: &str) -> Result<Self> {
        let bits = u32::from_str_radix(s, 8)
            .map_err(|_| crate::Error::invalid_format(format!("Invalid file mode: {}", s)))?;
        Ok(Self::from_bits(bits))
    }
}

/// File type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileType {
    File,
    Directory,
    Symlink,
    BlockDevice,
    CharDevice,
    Fifo,
    Socket,
    Unknown,
}

impl FileType {
    /// Check if this is a regular file
    pub fn is_file(&self) -> bool {
        matches!(self, FileType::File)
    }

    /// Check if this is a directory
    pub fn is_directory(&self) -> bool {
        matches!(self, FileType::Directory)
    }

    /// Check if this is a symlink
    pub fn is_symlink(&self) -> bool {
        matches!(self, FileType::Symlink)
    }

    /// Check if this is a device
    pub fn is_device(&self) -> bool {
        matches!(self, FileType::BlockDevice | FileType::CharDevice)
    }
}

impl fmt::Display for FileType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FileType::File => write!(f, "file"),
            FileType::Directory => write!(f, "directory"),
            FileType::Symlink => write!(f, "symlink"),
            FileType::BlockDevice => write!(f, "block_device"),
            FileType::CharDevice => write!(f, "char_device"),
            FileType::Fifo => write!(f, "fifo"),
            FileType::Socket => write!(f, "socket"),
            FileType::Unknown => write!(f, "unknown"),
        }
    }
}

use std::fmt;
use crate::{Error, Result};