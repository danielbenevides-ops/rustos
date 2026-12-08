# API Reference

## Overview

This document provides API references for RUSTOS core libraries and internal interfaces, focusing on the XBPS library and reconstruction components.

---

## XBPS Library API (xbps-rs)

### Core Types

```rust
// xbps-rs/src/lib.rs

/// Main XBPS context handle
pub struct XbpsHandle {
    // Opaque handle to XBPS state
    inner: *mut xbps_handle,
}

/// Package database entry
#[derive(Debug, Clone)]
pub struct PkgDbEntry {
    pub pkgver: String,
    pub pkgname: String,
    pub version: String,
    pub revision: String,
    pub arch: String,
    pub maintainer: String,
    pub license: String,
    pub short_desc: String,
    pub long_desc: String,
    pub homepage: String,
    pub build_date: i64,
    pub size: u64,
    pub installed_size: u64,
    pub run_depends: Vec<String>,
    pub build_depends: Vec<String>,
    pub provides: Vec<String>,
    pub conflicts: Vec<String>,
    pub replaces: Vec<String>,
    pub preserves: Vec<String>,
    pub conf_files: Vec<String>,
}

/// Repository index entry
#[derive(Debug, Clone)]
pub struct RepoIndexEntry {
    pub pkgver: String,
    pub filename: String,
    pub size: u64,
    pub sha256: String,
    pub build_date: i64,
}

/// Transaction item
#[derive(Debug, Clone)]
pub struct TransItem {
    pub action: TransAction,
    pub pkgver: String,
    pub reason: TransReason,
}

/// Transaction action type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransAction {
    Install,
    Remove,
    Update,
    Configure,
    Reconfigure,
}

/// Transaction reason
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransReason {
    Explicit,
    Dependency,
    Obsolete,
    Upgrade,
}
```

### Handle Management

```rust
impl XbpsHandle {
    /// Create new XBPS handle
    pub fn new() -> Result<Self, XbpsError> {
        // Initialize with default rootdir ("/")
    }
    
    /// Create handle with custom root directory
    pub fn with_rootdir(rootdir: &Path) -> Result<Self, XbpsError> {
        // For testing: --rootdir analysis/fixture
    }
    
    /// Set root directory
    pub fn set_rootdir(&mut self, rootdir: &Path) -> Result<(), XbpsError>
    
    /// Get root directory
    pub fn rootdir(&self) -> &Path
    
    /// Initialize handle (load config, keys, etc.)
    pub fn init(&mut self) -> Result<(), XbpsError>
    
    /// Shutdown handle
    pub fn shutdown(&mut self) -> Result<(), XbpsError>
}
```

### Repository Operations

```rust
impl XbpsHandle {
    /// Add repository
    pub fn repo_add(&mut self, repo_url: &str, signed: bool) -> Result<(), XbpsError>
    
    /// Remove repository
    pub fn repo_remove(&mut self, repo_url: &str) -> Result<(), XbpsError>
    
    /// List configured repositories
    pub fn repo_list(&self) -> Result<Vec<RepoConfig>, XbpsError>
    
    /// Synchronize repository data
    pub fn repo_sync(&mut self, progress: Option<ProgressCallback>) -> Result<(), XbpsError>
    
    /// Get repository index
    pub fn repo_index(&self, repo_url: &str) -> Result<Vec<RepoIndexEntry>, XbpsError>
}
```

### Package Database Operations

```rust
impl XbpsHandle {
    /// Open package database
    pub fn pkgdb_open(&mut self, flags: PkgDbFlags) -> Result<(), XbpsError>
    
    /// Close package database
    pub fn pkgdb_close(&mut self) -> Result<(), XbpsError>
    
    /// Get installed package
    pub fn pkgdb_get_pkg(&self, pkgname: &str) -> Result<Option<PkgDbEntry>, XbpsError>
    
    /// Get all installed packages
    pub fn pkgdb_get_all(&self) -> Result<Vec<PkgDbEntry>, XbpsError>
    
    /// Check if package is installed
    pub fn pkgdb_is_installed(&self, pkgname: &str) -> Result<bool, XbpsError>
    
    /// Get package dependencies
    pub fn pkgdb_get_deps(&self, pkgname: &str) -> Result<Vec<String>, XbpsError>
    
    /// Get reverse dependencies
    pub fn pkgdb_get_revdeps(&self, pkgname: &str) -> Result<Vec<String>, XbpsError>
    
    /// Verify package integrity
    pub fn pkgdb_verify(&self, pkgname: &str, flags: VerifyFlags) -> Result<VerifyResult, XbpsError>
}
```

### Transaction Operations

```rust
impl XbpsHandle {
    /// Create new transaction
    pub fn transaction_new(&mut self) -> Result<Transaction, XbpsError>
    
    /// Add package to transaction
    pub fn transaction_add_pkg(&mut self, trans: &mut Transaction, pkgver: &str) -> Result<(), XbpsError>
    
    /// Remove package from transaction
    pub fn transaction_remove_pkg(&mut self, trans: &mut Transaction, pkgver: &str) -> Result<(), XbpsError>
    
    /// Prepare transaction (resolve dependencies)
    pub fn transaction_prepare(&mut self, trans: &mut Transaction) -> Result<(), XbpsError>
    
    /// Commit transaction
    pub fn transaction_commit(&mut self, trans: &mut Transaction, flags: TransFlags) -> Result<(), XbpsError>
    
    /// Get transaction items
    pub fn transaction_items(&self, trans: &Transaction) -> Result<Vec<TransItem>, XbpsError>
}
```

### Package Installation

```rust
impl XbpsHandle {
    /// Install package from repository
    pub fn install(&mut self, pkgname: &str, flags: InstallFlags) -> Result<(), XbpsError>
    
    /// Install local package file
    pub fn install_file(&mut self, path: &Path, flags: InstallFlags) -> Result<(), XbpsError>
    
    /// Update all packages
    pub fn update(&mut self, flags: UpdateFlags) -> Result<(), XbpsError>
    
    /// Dry run (simulate)
    pub fn dry_run(&mut self, pkgname: &str) -> Result<Vec<TransItem>, XbpsError>
}
```

### Package Removal

```rust
impl XbpsHandle {
    /// Remove package
    pub fn remove(&mut self, pkgname: &str, flags: RemoveFlags) -> Result<(), XbpsError>
    
    /// Remove orphans
    pub fn remove_orphans(&mut self, flags: RemoveFlags) -> Result<(), XbpsError>
}
```

### Query Operations

```rust
impl XbpsHandle {
    /// Search packages by pattern
    pub fn search(&self, pattern: &str, flags: SearchFlags) -> Result<Vec<PkgDbEntry>, XbpsError>
    
    /// Get package info (remote)
    pub fn pkg_info_remote(&self, pkgver: &str) -> Result<PkgDbEntry, XbpsError>
    
    /// Get package info (installed)
    pub fn pkg_info_installed(&self, pkgver: &str) -> Result<PkgDbEntry, XbpsError>
    
    /// List files in package
    pub fn pkg_files(&self, pkgver: &str) -> Result<Vec<String>, XbpsError>
    
    /// Find package owning file
    pub fn pkg_owning_file(&self, path: &Path) -> Result<Option<String>, XbpsError>
}
```

### Error Types

```rust
#[derive(Debug, thiserror::Error)]
pub enum XbpsError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    
    #[error("Invalid argument: {0}")]
    InvalidArg(String),
    
    #[error("Package not found: {0}")]
    NotFound(String),
    
    #[error("Package already exists: {0}")]
    AlreadyExists(String),
    
    #[error("Dependency resolution failed: {0}")]
    DepResolution(String),
    
    #[error("Transaction failed: {0}")]
    Transaction(String),
    
    #[error("Signature verification failed: {0}")]
    Signature(String),
    
    #[error("Checksum mismatch: {0}")]
    Checksum(String),
    
    #[error("Lock failed: {0}")]
    Lock(String),
    
    #[error("Configuration error: {0}")]
    Config(String),
    
    #[error("Internal error: {0}")]
    Internal(String),
}

pub type Result<T> = std::result::Result<T, XbpsError>;
```

---

## Internal Interfaces

### xbps_impl Module (Rust Reimplementation)

```rust
// xbps-rs/src/xbps_impl.rs

/// Property list (plist) parsing and serialization
pub mod plist {
    use serde::{Deserialize, Serialize};
    
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    pub enum PlistValue {
        String(String),
        Integer(i64),
        Real(f64),
        Boolean(bool),
        Data(Vec<u8>),
        Array(Vec<PlistValue>),
        Dictionary(HashMap<String, PlistValue>),
        Date(DateTime<Utc>),
    }
    
    pub fn parse_plist(data: &[u8]) -> Result<PlistValue, PlistError>
    pub fn write_plist(value: &PlistValue) -> Result<Vec<u8>, PlistError>
    pub fn parse_plist_file(path: &Path) -> Result<PlistValue, PlistError>
    pub fn write_plist_file(path: &Path, value: &PlistValue) -> Result<(), PlistError>
}

/// Package archive handling (.xbps files)
pub mod archive {
    use std::path::Path;
    
    pub struct XbpsArchive {
        // Internal state
    }
    
    impl XbpsArchive {
        pub fn open(path: &Path) -> Result<Self, ArchiveError>
        pub fn entries(&self) -> Vec<ArchiveEntry>
        pub fn extract(&self, dest: &Path, entry: &ArchiveEntry) -> Result<(), ArchiveError>
        pub fn extract_all(&self, dest: &Path) -> Result<(), ArchiveError>
        pub fn read_meta(&self) -> Result<PlistValue, ArchiveError>
        pub fn verify_signature(&self, pubkey: &[u8]) -> Result<bool, ArchiveError>
    }
    
    #[derive(Debug)]
    pub struct ArchiveEntry {
        pub path: String,
        pub size: u64,
        pub mode: u32,
        pub uid: u32,
        pub gid: u32,
        pub mtime: i64,
        pub file_type: FileType,
        pub sha256: String,
    }
    
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum FileType {
        Regular,
        Directory,
        Symlink,
        Block,
        Char,
        Fifo,
        Socket,
    }
}

/// Compression utilities
pub mod compression {
    pub fn compress_zstd(data: &[u8], level: i32) -> Result<Vec<u8>, CompressionError>
    pub fn decompress_zstd(data: &[u8]) -> Result<Vec<u8>, CompressionError>
    pub fn compress_gzip(data: &[u8], level: u32) -> Result<Vec<u8>, CompressionError>
    pub fn decompress_gzip(data: &[u8]) -> Result<Vec<u8>, CompressionError>
    pub fn compress_xz(data: &[u8], level: u32) -> Result<Vec<u8>, CompressionError>
    pub fn decompress_xz(data: &[u8]) -> Result<Vec<u8>, CompressionError>
    pub fn compress_bzip2(data: &[u8], level: u32) -> Result<Vec<u8>, CompressionError>
    pub fn decompress_bzip2(data: &[u8]) -> Result<Vec<u8>, CompressionError>
}

/// Cryptographic operations
pub mod crypto {
    use std::path::Path;
    
    pub fn sha256(data: &[u8]) -> [u8; 32]
    pub fn sha256_file(path: &Path) -> Result<[u8; 32], CryptoError>
    pub fn sha512(data: &[u8]) -> [u8; 64]
    
    pub fn verify_rsa_sha256(data: &[u8], signature: &[u8], pubkey: &[u8]) -> Result<bool, CryptoError>
    pub fn verify_ecdsa_sha256(data: &[u8], signature: &[u8], pubkey: &[u8]) -> Result<bool, CryptoError>
    
    pub fn sign_rsa_sha256(data: &[u8], privkey: &[u8]) -> Result<Vec<u8>, CryptoError>
    pub fn sign_ecdsa_sha256(data: &[u8], privkey: &[u8]) -> Result<Vec<u8>, CryptoError>
    
    pub fn load_pubkey_pem(path: &Path) -> Result<Vec<u8>, CryptoError>
    pub fn load_privkey_pem(path: &Path) -> Result<Vec<u8>, CryptoError>
}

/// Repository index management
pub mod repo {
    use std::path::Path;
    
    pub struct RepoIndex {
        // Internal
    }
    
    impl RepoIndex {
        pub fn new(path: &Path) -> Result<Self, RepoError>
        pub fn add_package(&mut self, pkg_path: &Path) -> Result<(), RepoError>
        pub fn remove_package(&mut self, pkgver: &str) -> Result<(), RepoError>
        pub fn remove_obsolete(&mut self, keep: usize) -> Result<Vec<String>, RepoError>
        pub fn sign(&mut self, privkey: &[u8]) -> Result<(), RepoError>
        pub fn write(&self) -> Result<(), RepoError>
        pub fn entries(&self) -> Vec<RepoEntry>
    }
    
    #[derive(Debug, Clone)]
    pub struct RepoEntry {
        pub pkgver: String,
        pub filename: String,
        pub size: u64,
        pub sha256: String,
        pub build_date: i64,
        pub architecture: String,
    }
}

/// Package database (SQLite)
pub mod pkgdb {
    use std::path::Path;
    
    pub struct PkgDb {
        // SQLite connection
    }
    
    impl PkgDb {
        pub fn open(path: &Path) -> Result<Self, PkgDbError>
        pub fn create(path: &Path) -> Result<Self, PkgDbError>
        
        pub fn insert_package(&mut self, pkg: &PkgDbEntry) -> Result<(), PkgDbError>
        pub fn remove_package(&mut self, pkgname: &str) -> Result<(), PkgDbError>
        pub fn get_package(&self, pkgname: &str) -> Result<Option<PkgDbEntry>, PkgDbError>
        pub fn get_all_packages(&self) -> Result<Vec<PkgDbEntry>, PkgDbError>
        pub fn update_package(&mut self, pkg: &PkgDbEntry) -> Result<(), PkgDbError>
        
        pub fn check_integrity(&self, flags: CheckFlags) -> Result<CheckResult, PkgDbError>
        pub fn repair(&mut self, flags: RepairFlags) -> Result<(), PkgDbError>
    }
}
```

---

## runit-rs API

### Service Supervision

```rust
// runit-rs/src/lib.rs

/// Service supervisor (runsv equivalent)
pub struct ServiceSupervisor {
    service_dir: PathBuf,
    control_socket: PathBuf,
}

impl ServiceSupervisor {
    pub fn new(service_dir: &Path) -> Result<Self, RunitError>
    
    /// Start service (run in foreground)
    pub fn start(&mut self) -> Result<(), RunitError>
    
    /// Stop service (send TERM, then KILL)
    pub fn stop(&mut self, timeout: Duration) -> Result<(), RunitError>
    
    /// Restart service
    pub fn restart(&mut self) -> Result<(), RunitError>
    
    /// Send signal
    pub fn signal(&mut self, signal: Signal) -> Result<(), RunitError>
    
    /// Get service status
    pub fn status(&self) -> Result<ServiceStatus, RunitError>
    
    /// Wait for service to reach state
    pub fn wait_for(&mut self, state: ServiceState, timeout: Duration) -> Result<(), RunitError>
}

/// Service directory supervisor (runsvdir equivalent)
pub struct ServiceDirSupervisor {
    scan_dir: PathBuf,
    services: HashMap<String, ServiceSupervisor>,
}

impl ServiceDirSupervisor {
    pub fn new(scan_dir: &Path) -> Result<Self, RunitError>
    
    /// Start all services in directory
    pub fn start_all(&mut self) -> Result<(), RunitError>
    
    /// Stop all services
    pub fn stop_all(&mut self) -> Result<(), RunitError>
    
    /// Rescan directory for new/removed services
    pub fn rescan(&mut self) -> Result<(), RunitError>
    
    /// Get status of all services
    pub fn status_all(&self) -> Vec<(String, ServiceStatus)>
}
```

### Control Interface (sv equivalent)

```rust
// runit-rs/src/sv.rs

/// Control client for runsv
pub struct SvClient {
    service_dir: PathBuf,
}

impl SvClient {
    pub fn new(service_dir: &Path) -> Self
    
    pub fn up(&self) -> Result<(), RunitError>
    pub fn down(&self) -> Result<(), RunitError>
    pub fn once(&self) -> Result<(), RunitError>
    pub fn pause(&self) -> Result<(), RunitError>
    pub fn cont(&self) -> Result<(), RunitError>
    pub fn term(&self) -> Result<(), RunitError>
    pub fn kill(&self) -> Result<(), RunitError>
    pub fn hup(&self) -> Result<(), RunitError>
    pub fn usr1(&self) -> Result<(), RunitError>
    pub fn usr2(&self) -> Result<(), RunitError>
    pub fn status(&self) -> Result<ServiceStatus, RunitError>
    pub fn check(&self) -> Result<(), RunitError>
}
```

---

## udev-rs API

### Device Management

```rust
// udev-rs/src/lib.rs

/// Udev context
pub struct UdevContext {
    // libudev context
}

impl UdevContext {
    pub fn new() -> Result<Self, UdevError>
    
    /// Create device from sysfs path
    pub fn device_from_syspath(&self, syspath: &Path) -> Result<Device, UdevError>
    
    /// Create device from device node
    pub fn device_from_devnum(&self, devnum: u64) -> Result<Device, UdevError>
    
    /// Enumerate devices
    pub fn enumerate(&self) -> DeviceEnumerator
    
    /// Monitor events
    pub fn monitor(&self) -> Result<Monitor, UdevError>
}

/// Device representation
pub struct Device {
    // udev_device pointer
}

impl Device {
    pub fn syspath(&self) -> &Path
    pub fn devpath(&self) -> &Path
    pub fn devnode(&self) -> Option<&Path>
    pub fn devnum(&self) -> u64
    pub fn driver(&self) -> Option<String>
    pub fn subsystem(&self) -> String
    pub fn devtype(&self) -> Option<String>
    pub fn sysattr(&self, name: &str) -> Option<String>
    pub fn sysattr_value(&self, name: &str) -> Option<Vec<u8>>
    pub fn property(&self, name: &str) -> Option<String>
    pub fn properties(&self) -> HashMap<String, String>
    pub fn action(&self) -> String
    pub fn seqnum(&self) -> u64
    pub fn is_initialized(&self) -> bool
}

/// Device enumerator with filters
pub struct DeviceEnumerator {
    // udev_enumerate pointer
}

impl DeviceEnumerator {
    pub fn add_match_subsystem(&mut self, subsystem: &str) -> Result<(), UdevError>
    pub fn add_match_sysattr(&mut self, attr: &str, value: &str) -> Result<(), UdevError>
    pub fn add_match_property(&mut self, prop: &str, value: &str) -> Result<(), UdevError>
    pub fn add_nomatch_subsystem(&mut self, subsystem: &str) -> Result<(), UdevError>
    pub fn scan_devices(&mut self) -> Result<(), UdevError>
    pub fn scan_subsystems(&mut self) -> Result<(), UdevError>
    pub fn devices(&self) -> Vec<Device>
}

/// Event monitor
pub struct Monitor {
    // udev_monitor pointer
}

impl Monitor {
    pub fn filter_add_match_subsystem_devtype(&mut self, subsystem: &str, devtype: &str) -> Result<(), UdevError>
    pub fn filter_add_match_tag(&mut self, tag: &str) -> Result<(), UdevError>
    pub fn enable_receiving(&mut self) -> Result<(), UdevError>
    pub fn receive_device(&mut self) -> Result<Device, UdevError>
    pub fn fd(&self) -> RawFd
}
```

---

## niri IPC Protocol

### Message Types

```rust
// niri-ipc/src/lib.rs

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum NiriMessage {
    // Queries
    Workspaces,
    Windows,
    Outputs,
    FocusedOutput,
    KeyboardLayouts,
    
    // Actions
    #[serde(rename = "Action")]
    Action(Action),
    
    // Replies
    #[serde(rename = "Reply")]
    Reply(Reply),
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Action {
    FocusWindow { id: WindowId },
    CloseWindow { id: WindowId },
    MoveWindow { id: WindowId, direction: Direction },
    ResizeWindow { id: WindowId, direction: Direction, amount: u32 },
    ToggleFullscreen { id: WindowId },
    ToggleFloating { id: WindowId },
    MoveToWorkspace { id: WindowId, workspace: WorkspaceId },
    Workspace { idx: WorkspaceId },
    WorkspaceNext,
    WorkspacePrev,
    ReloadConfig,
    Quit,
    Screenshot,
    // ... more actions
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Reply {
    Workspaces(Vec<WorkspaceInfo>),
    Windows(Vec<WindowInfo>),
    Outputs(Vec<OutputInfo>),
    FocusedOutput(OutputInfo),
    KeyboardLayouts(Vec<KeyboardLayout>),
    Ok,
    Err(String),
}

#[derive(Debug, Serialize, Deserialize)]
pub struct WorkspaceInfo {
    pub id: WorkspaceId,
    pub name: String,
    pub active_window: Option<WindowId>,
    pub focused: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct WindowInfo {
    pub id: WindowId,
    pub title: String,
    pub app_id: String,
    pub workspace_id: WorkspaceId,
    pub is_focused: bool,
    pub is_floating: bool,
    pub is_fullscreen: bool,
}
```

### Client Usage

```rust
use niri_ipc::{NiriClient, Action, Reply};

let mut client = NiriClient::connect()?;

// Query workspaces
let workspaces: Vec<WorkspaceInfo> = client.send(Action::Workspaces)?;

// Focus window
client.send(Action::FocusWindow { id: 123 })?;

// Reload config
client.send(Action::ReloadConfig)?;
```

---

## waybar Module Protocol

### Module Interface

```json
// waybar module IPC (stdin/stdout JSON)

{
  "version": 1,
  "modules": {
    "custom/script": {
      "format": "{output}",
      "exec": "~/.config/waybar/scripts/my-script.sh",
      "interval": 10,
      "signal": 10,
      "on-click": "notify-send 'Clicked'",
      "return-type": "json"
    }
  }
}
```

### Script Output Format

```bash
#!/bin/bash
# ~/.config/waybar/scripts/my-script.sh

# Output JSON for waybar
cat << 'EOF'
{
  "text": "Hello",
  "tooltip": "Detailed info",
  "class": "custom-class",
  "percentage": 50
}
EOF
```

---

## yamiwall IPC

### Socket Commands

```bash
# Connect to yamiwall socket
socat - UNIX-CONNECT:/run/user/1000/yamiwall.sock

# Commands (newline-terminated JSON)
{"command": "next"}
{"command": "prev"}
{"command": "random"}
{"command": "set", "path": "/path/to/wallpaper.jpg"}
{"command": "pause"}
{"command": "resume"}
{"command": "get"}
{"command": "list"}

# Responses
{"status": "ok", "current": "/path/to/current.jpg"}
{"status": "ok", "wallpapers": ["/path/1.jpg", "/path/2.jpg"]}
{"status": "error", "message": "Not found"}
```

---

## Version Compatibility

| Component | API Version | Rust Version | Notes |
|-----------|-------------|--------------|-------|
| xbps-rs | 0.60.5 | 1.80+ | Matches XBPS 0.60.5 |
| runit-rs | 2.1.2 | 1.80+ | Matches runit 2.1.2 |
| udev-rs | 3.2.14 | 1.80+ | Matches eudev 3.2.14 |
| niri-ipc | 0.1 | 1.80+ | Unstable, tracks niri |
| kernel (Rust) | 6.12 | nightly | Requires rustc nightly |

---

## Error Handling Patterns

```rust
// Standard error handling in RUSTOS libraries

use thiserror::Error;

#[derive(Error, Debug)]
pub enum MyError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    
    #[error("Parse error: {0}")]
    Parse(String),
    
    #[error("Not found: {0}")]
    NotFound(String),
    
    #[error("Permission denied: {0}")]
    Permission(String),
    
    #[error("Internal error: {0}")]
    Internal(String),
}

// Result type alias
pub type Result<T> = std::result::Result<T, MyError>;

// Usage
fn my_function() -> Result<String> {
    let data = std::fs::read_to_string("file.txt")?; // Auto-converts to MyError::Io
    Ok(data)
}
```

---

*Last Updated: 2026-12-07*
*Version: 1.0 (Draft)*