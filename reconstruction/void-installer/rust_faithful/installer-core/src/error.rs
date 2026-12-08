//! Error types for the installer

use std::path::PathBuf;
use thiserror::Error;

/// Main error type for the installer
#[derive(Error, Debug)]
pub enum InstallError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Configuration error: {0}")]
    Config(#[from] config::ConfigError),

    #[error("Serialization error: {0}")]
    Serde(#[from] serde_json::Error),

    #[error("Toml error: {0}")]
    Toml(#[from] toml::ser::Error),

    #[error("Toml deserialize error: {0}")]
    TomlDe(#[from] toml::de::Error),

    #[error("Nix error: {0}")]
    Nix(#[from] nix::Error),

    #[error("Execution error: {0}")]
    Exec(#[from] ExecError),

    #[error("Disk error: {0}")]
    Disk(#[from] DiskError),

    #[error("Filesystem error: {0}")]
    Filesystem(#[from] FilesystemError),

    #[error("Network error: {0}")]
    Network(#[from] NetworkError),

    #[error("Package error: {0}")]
    Package(#[from] PackageError),

    #[error("User error: {0}")]
    User(#[from] UserError),

    #[error("System error: {0}")]
    System(#[from] SystemError),

    #[error("Rollback error: {0}")]
    Rollback(#[from] RollbackError),

    #[error("Step error: {0}")]
    Step(#[from] StepError),

    #[error("Validation error: {message}")]
    Validation { message: String },

    #[error("Unsupported feature: {feature}")]
    Unsupported { feature: String },

    #[error("Cancelled by user")]
    Cancelled,

    #[error("Dry run - would execute: {command}")]
    DryRun { command: String },

    #[error("Path not found: {path:?}")]
    PathNotFound { path: PathBuf },

    #[error("Insufficient space: need {need} bytes, have {have} bytes")]
    InsufficientSpace { need: u64, have: u64 },

    #[error("Invalid input: {field} - {reason}")]
    InvalidInput { field: String, reason: String },

    #[error("Bootloader error: {0}")]
    Bootloader(String),

    #[error("Encryption error: {0}")]
    Encryption(String),

    #[error("Localization error: {0}")]
    Localization(String),
}

/// Result type for installer operations
pub type Result<T> = std::result::Result<T, InstallError>;

/// Execution errors
#[derive(Error, Debug)]
pub enum ExecError {
    #[error("Command not found: {command}")]
    NotFound { command: String },

    #[error("Command failed: {command} (exit code: {code})")]
    Failed { command: String, code: i32 },

    #[error("Command timed out: {command} after {seconds}s")]
    Timeout { command: String, seconds: u64 },

    #[error("Command output error: {0}")]
    Output(std::io::Error),

    #[error("Invalid argument: {arg}")]
    InvalidArg { arg: String },
}

/// Disk-related errors
#[derive(Error, Debug)]
pub enum DiskError {
    #[error("Device not found: {device}")]
    DeviceNotFound { device: String },

    #[error("Device busy: {device}")]
    DeviceBusy { device: String },

    #[error("Invalid partition table: {device}")]
    InvalidPartitionTable { device: String },

    #[error("Partition not found: {partition}")]
    PartitionNotFound { partition: String },

    #[error("Partition too small: {partition} (need {need} bytes, have {have} bytes)")]
    PartitionTooSmall { partition: String, need: u64, have: u64 },

    #[error("Geometry error: {message}")]
    Geometry { message: String },

    #[error("Wipe error: {device} - {reason}")]
    Wipe { device: String, reason: String },

    #[error("Alignment error: {message}")]
    Alignment { message: String },
}

/// Filesystem errors
#[derive(Error, Debug)]
pub enum FilesystemError {
    #[error("Unsupported filesystem: {fs}")]
    Unsupported { fs: String },

    #[error("Creation failed: {fs} on {device} - {reason}")]
    CreationFailed { fs: String, device: String, reason: String },

    #[error("Mount failed: {device} at {mountpoint} - {reason}")]
    MountFailed { device: String, mountpoint: String, reason: String },

    #[error("Unmount failed: {mountpoint} - {reason}")]
    UnmountFailed { mountpoint: String, reason: String },

    #[error("Label error: {message}")]
    Label { message: String },

    #[error("UUID error: {message}")]
    Uuid { message: String },

    #[error("Check failed: {device} - {reason}")]
    CheckFailed { device: String, reason: String },

    #[error("Resize failed: {device} - {reason}")]
    ResizeFailed { device: String, reason: String },

    #[error("Subvolume error: {message}")]
    Subvolume { message: String },

    #[error("Snapshot error: {message}")]
    Snapshot { message: String },
}

/// Network errors
#[derive(Error, Debug)]
pub enum NetworkError {
    #[error("Interface not found: {interface}")]
    InterfaceNotFound { interface: String },

    #[error("DHCP failed: {interface} - {reason}")]
    DhcpFailed { interface: String, reason: String },

    #[error("Static config failed: {interface} - {reason}")]
    StaticConfigFailed { interface: String, reason: String },

    #[error("Wireless error: {interface} - {reason}")]
    Wireless { interface: String, reason: String },

    #[error("DNS error: {reason}")]
    Dns { reason: String },

    #[error("Connection test failed: {reason}")]
    ConnectionTest { reason: String },

    #[error("NetworkManager not available")]
    NetworkManagerUnavailable,

    #[error("Systemd-networkd not available")]
    SystemdNetworkdUnavailable,
}

/// Package management errors
#[derive(Error, Debug)]
pub enum PackageError {
    #[error("Repository not found: {repo}")]
    RepoNotFound { repo: String },

    #[error("Package not found: {package}")]
    PackageNotFound { package: String },

    #[error("Dependency resolution failed: {message}")]
    DependencyResolution { message: String },

    #[error("Installation failed: {package} - {reason}")]
    InstallationFailed { package: String, reason: String },

    #[error("Removal failed: {package} - {reason}")]
    RemovalFailed { package: String, reason: String },

    #[error("Update failed: {reason}")]
    UpdateFailed { reason: String },

    #[error("Verification failed: {package} - {reason}")]
    VerificationFailed { package: String, reason: String },

    #[error("Database locked: {path}")]
    DatabaseLocked { path: String },

    #[error("Checksum mismatch: {package}")]
    ChecksumMismatch { package: String },

    #[error("Signature verification failed: {package}")]
    SignatureFailed { package: String },
}

/// User management errors
#[derive(Error, Debug)]
pub enum UserError {
    #[error("User already exists: {user}")]
    UserExists { user: String },

    #[error("User not found: {user}")]
    UserNotFound { user: String },

    #[error("Group already exists: {group}")]
    GroupExists { group: String },

    #[error("Group not found: {group}")]
    GroupNotFound { group: String },

    #[error("Invalid username: {user} - {reason}")]
    InvalidUsername { user: String, reason: String },

    #[error("Invalid password: {reason}")]
    InvalidPassword { reason: String },

    #[error("Home directory creation failed: {user} - {reason}")]
    HomeDirFailed { user: String, reason: String },

    #[error("Shell not found: {shell}")]
    ShellNotFound { shell: String },

    #[error("Sudo configuration failed: {reason}")]
    SudoConfig { reason: String },
}

/// System configuration errors
#[derive(Error, Debug)]
pub enum SystemError {
    #[error("Hostname invalid: {hostname} - {reason}")]
    Hostname { hostname: String, reason: String },

    #[error("Timezone not found: {timezone}")]
    TimezoneNotFound { timezone: String },

    #[error("Locale not found: {locale}")]
    LocaleNotFound { locale: String },

    #[error("Keymap not found: {keymap}")]
    KeymapNotFound { keymap: String },

    #[error("Hardware clock error: {message}")]
    HardwareClock { message: String },

    #[error("Service management error: {service} - {message}")]
    Service { service: String, message: String },

    #[error("Kernel parameter error: {message}")]
    KernelParam { message: String },

    #[error("Initramfs generation failed: {reason}")]
    Initramfs { reason: String },
}

/// Rollback errors
#[derive(Error, Debug)]
pub enum RollbackError {
    #[error("No checkpoint to rollback to")]
    NoCheckpoint,

    #[error("Rollback failed at step {step}: {reason}")]
    Failed { step: String, reason: String },

    #[error("Partial rollback - system may be inconsistent")]
    Partial,

    #[error("Checkpoint corrupted: {path}")]
    Corrupted { path: String },
}

/// Step execution errors
#[derive(Error, Debug)]
pub enum StepError {
    #[error("Step not found: {step}")]
    NotFound { step: String },

    #[error("Step dependency not met: {step} requires {dependency}")]
    Dependency { step: String, dependency: String },

    #[error("Step already completed: {step}")]
    AlreadyCompleted { step: String },

    #[error("Step failed: {step} - {reason}")]
    Failed { step: String, reason: String },

    #[error("Step skipped: {step} - {reason}")]
    Skipped { step: String, reason: String },

    #[error("Invalid step order: {message}")]
    InvalidOrder { message: String },
}