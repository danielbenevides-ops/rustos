//! Configuration types for the installer

use std::collections::HashMap;
use std::path::PathBuf;
use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};
use uuid::Uuid;

/// Complete installation configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallConfig {
    pub metadata: ConfigMetadata,
    pub keyboard: KeyboardConfig,
    pub network: NetworkConfig,
    pub disk: DiskConfig,
    pub filesystem: FilesystemConfig,
    pub encryption: Option<EncryptionConfig>,
    pub bootloader: BootloaderConfig,
    pub users: UsersConfig,
    pub system: SystemConfig,
    pub packages: PackageConfig,
    pub advanced: AdvancedConfig,
}

/// Metadata about the configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigMetadata {
    pub version: String,
    pub created: DateTime<Utc>,
    pub modified: DateTime<Utc>,
    pub id: Uuid,
    pub hostname: String,
    pub installer_version: String,
}

impl Default for ConfigMetadata {
    fn default() -> Self {
        Self {
            version: "1.0".to_string(),
            created: Utc::now(),
            modified: Utc::now(),
            id: Uuid::new_v4(),
            hostname: "voidlinux".to_string(),
            installer_version: env!("CARGO_PKG_VERSION").to_string(),
        }
    }
}

/// Keyboard configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyboardConfig {
    pub layout: String,
    pub variant: Option<String>,
    pub options: Option<String>,
    pub model: Option<String>,
}

impl Default for KeyboardConfig {
    fn default() -> Self {
        Self {
            layout: "us".to_string(),
            variant: None,
            options: None,
            model: None,
        }
    }
}

/// Network configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkConfig {
    pub method: NetworkMethod,
    pub interfaces: Vec<InterfaceConfig>,
    pub hostname: String,
    pub dns_servers: Vec<String>,
    pub dns_search: Vec<String>,
}

impl Default for NetworkConfig {
    fn default() -> Self {
        Self {
            method: NetworkMethod::Dhcp,
            interfaces: Vec::new(),
            hostname: "voidlinux".to_string(),
            dns_servers: vec!["1.1.1.1".to_string(), "8.8.8.8".to_string()],
            dns_search: Vec::new(),
        }
    }
}

/// Network configuration method
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NetworkMethod {
    Dhcp,
    Static,
    Wireless,
    None,
}

/// Network interface configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterfaceConfig {
    pub name: String,
    pub method: NetworkMethod,
    pub address: Option<String>,
    pub netmask: Option<String>,
    pub gateway: Option<String>,
    pub dns_servers: Vec<String>,
    pub wireless: Option<WirelessConfig>,
}

/// Wireless network configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WirelessConfig {
    pub ssid: String,
    pub security: WirelessSecurity,
    pub password: Option<String>, // Stored encrypted in practice
    pub hidden: bool,
}

/// Wireless security type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WirelessSecurity {
    None,
    Wep,
    Wpa,
    Wpa2,
    Wpa3,
}

/// Disk configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskConfig {
    pub device: String,
    pub partition_scheme: PartitionScheme,
    pub partitions: Vec<PartitionConfig>,
    pub wipe: bool,
    pub wipe_method: WipeMethod,
}

/// Partition scheme type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PartitionScheme {
    Gpt,
    Mbr,
    Auto,
}

/// Wipe method
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WipeMethod {
    Quick,
    Zero,
    Random,
    DoD,
    Gutmann,
}

/// Partition configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartitionConfig {
    pub name: String,
    pub role: PartitionRole,
    pub size: PartitionSize,
    pub filesystem: Option<String>,
    pub mountpoint: Option<String>,
    pub flags: Vec<PartitionFlag>,
    pub encryption: bool,
    pub lvm: bool,
    pub raid: Option<RaidConfig>,
}

/// Partition role
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PartitionRole {
    BiosBoot,
    EfiSystem,
    Root,
    Home,
    Var,
    VarLog,
    Swap,
    Boot,
    Data,
    Custom,
}

/// Partition size specification
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum PartitionSize {
    Fixed(u64),           // Size in bytes
    Percentage(f32),      // Percentage of free space
    Remaining,            // All remaining space
    MinMax { min: u64, max: u64 },
}

/// Partition flags
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PartitionFlag {
    Boot,
    Esp,
    Lvm,
    Raid,
    Swap,
    Hidden,
    RaidAuto,
    LegacyBios,
    Palo,
    Prep,
    MsftReserved,
    MsftBasicData,
    MsftLdm,
    MsftRecovery,
}

/// RAID configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RaidConfig {
    pub level: RaidLevel,
    pub devices: Vec<String>,
    pub chunk_size: Option<u32>,
    pub metadata_version: Option<String>,
}

/// RAID level
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RaidLevel {
    Linear,
    Raid0,
    Raid1,
    Raid4,
    Raid5,
    Raid6,
    Raid10,
}

/// Filesystem configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilesystemConfig {
    pub root_fs: FilesystemType,
    pub home_fs: Option<FilesystemType>,
    pub boot_fs: Option<FilesystemType>,
    pub var_log_fs: Option<FilesystemType>,
    pub options: HashMap<String, String>,
    pub btrfs_subvolumes: Option<BtrfsSubvolumeConfig>,
    pub zfs_config: Option<ZfsConfig>,
}

/// Filesystem type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FilesystemType {
    Ext4,
    Btrfs,
    Xfs,
    F2fs,
    Zfs,
    Fat32,
    Vfat,
    Swap,
}

/// Btrfs subvolume configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BtrfsSubvolumeConfig {
    pub create_default: bool,
    pub subvolumes: Vec<BtrfsSubvolume>,
    pub snapshot_config: Option<SnapshotConfig>,
}

/// Btrfs subvolume definition
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BtrfsSubvolume {
    pub name: String,
    pub path: String,
    pub mountpoint: Option<String>,
    pub options: Vec<String>,
}

/// Snapshot configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotConfig {
    pub enabled: bool,
    pub timeline: bool,
    pub hourly: u32,
    pub daily: u32,
    pub weekly: u32,
    pub monthly: u32,
}

/// ZFS configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ZfsConfig {
    pub pool_name: String,
    pub dataset_config: Vec<ZfsDataset>,
    pub compression: ZfsCompression,
    pub dedup: bool,
    pub atime: bool,
    pub recordsize: Option<u32>,
}

/// ZFS dataset configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ZfsDataset {
    pub name: String,
    pub mountpoint: Option<String>,
    pub options: HashMap<String, String>,
}

/// ZFS compression algorithm
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ZfsCompression {
    Off,
    Lz4,
    Zstd,
    Gzip,
    Zle,
    Lzjb,
}

/// Encryption configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncryptionConfig {
    pub type_: EncryptionType,
    pub algorithm: EncryptionAlgorithm,
    pub key_size: u32,
    pub hash: EncryptionHash,
    pub iterations: u32,
    pub key_file: Option<PathBuf>,
    pub passphrase: Option<String>, // Stored encrypted in practice
    pub luks2: bool,
    pub argon2: Argon2Config,
}

/// Encryption type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EncryptionType {
    Luks1,
    Luks2,
    Plain,
    Tcrypt,
    VeraCrypt,
}

/// Encryption algorithm
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EncryptionAlgorithm {
    Aes,
    Serpent,
    Twofish,
    Camellia,
    AesXts,
    SerpentXts,
    TwofishXts,
}

/// Encryption hash
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EncryptionHash {
    Sha256,
    Sha512,
    Whirlpool,
    Blake2b,
}

/// Argon2 configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Argon2Config {
    pub variant: Argon2Variant,
    pub memory_kib: u32,
    pub iterations: u32,
    pub parallelism: u32,
}

/// Argon2 variant
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Argon2Variant {
    Argon2d,
    Argon2i,
    Argon2id,
}

impl Default for Argon2Config {
    fn default() -> Self {
        Self {
            variant: Argon2Variant::Argon2id,
            memory_kib: 1048576, // 1 GiB
            iterations: 4,
            parallelism: 4,
        }
    }
}

/// Bootloader configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootloaderConfig {
    pub type_: BootloaderType,
    pub target: BootloaderTarget,
    pub device: String,
    pub efi_directory: Option<String>,
    pub boot_directory: Option<String>,
    pub kernel_params: Vec<String>,
    pub timeout: u32,
    pub default_entry: Option<String>,
    pub theme: Option<String>,
    pub resolution: Option<String>,
}

/// Bootloader type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BootloaderType {
    Grub2,
    SystemdBoot,
    RefInd,
    Limine,
}

/// Bootloader target
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BootloaderTarget {
    Bios,
    Uefi,
    Auto,
}

/// User configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsersConfig {
    pub root: RootUserConfig,
    pub users: Vec<UserConfig>,
    pub groups: Vec<GroupConfig>,
}

/// Root user configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RootUserConfig {
    pub password: Option<String>, // Stored encrypted
    pub lock: bool,
    pub ssh_keys: Vec<String>,
}

/// Regular user configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserConfig {
    pub name: String,
    pub full_name: Option<String>,
    pub password: Option<String>, // Stored encrypted
    pub shell: String,
    pub groups: Vec<String>,
    pub sudo: bool,
    pub ssh_keys: Vec<String>,
    pub home_dir: Option<PathBuf>,
    pub create_home: bool,
    pub uid: Option<u32>,
    pub gid: Option<u32>,
}

/// Group configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroupConfig {
    pub name: String,
    pub gid: Option<u32>,
    pub members: Vec<String>,
    pub system: bool,
}

/// System configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemConfig {
    pub hostname: String,
    pub timezone: String,
    pub locale: String,
    pub keymap: String,
    pub hardware_clock: HardwareClock,
    pub ntp: bool,
    pub ntp_servers: Vec<String>,
    pub services: Vec<ServiceConfig>,
    pub kernel_params: Vec<String>,
    pub modules: Vec<String>,
    pub initramfs_modules: Vec<String>,
}

/// Hardware clock setting
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HardwareClock {
    Utc,
    Local,
}

/// Service configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceConfig {
    pub name: String,
    pub enabled: bool,
    pub start: bool,
}

/// Package configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageConfig {
    pub profile: PackageProfile,
    pub packages: Vec<String>,
    pub exclude: Vec<String>,
    pub repositories: Vec<RepositoryConfig>,
    pub xbps_options: Vec<String>,
}

/// Package profile
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PackageProfile {
    Minimal,
    Base,
    Desktop,
    Server,
    Development,
    Custom,
}

/// Repository configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepositoryConfig {
    pub name: String,
    pub url: String,
    pub enabled: bool,
    pub signed: bool,
    pub priority: i32,
}

/// Advanced configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdvancedConfig {
    pub dry_run: bool,
    pub verbose: bool,
    pub log_file: Option<PathBuf>,
    pub syslog: bool,
    pub rollback_on_failure: bool,
    pub checkpoint_interval: u32,
    pub parallel_downloads: u32,
    pub compression: CompressionType,
    pub verify_signatures: bool,
    pub custom_scripts: Vec<CustomScript>,
}

/// Compression type for package downloads
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CompressionType {
    None,
    Gzip,
    Xz,
    Zstd,
}

/// Custom script configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomScript {
    pub name: String,
    pub stage: ScriptStage,
    pub path: PathBuf,
    pub args: Vec<String>,
    pub run_in_chroot: bool,
}

/// Script execution stage
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScriptStage {
    PreInstall,
    PostPartition,
    PostFilesystem,
    PostPackage,
    PostUser,
    PostBootloader,
    PostInstall,
}

/// Installation progress information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProgressInfo {
    pub current_step: String,
    pub step_number: usize,
    pub total_steps: usize,
    pub step_progress: f32,
    pub overall_progress: f32,
    pub message: String,
    pub details: Option<String>,
    pub eta_seconds: Option<u64>,
}

/// Installation result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallResult {
    pub success: bool,
    pub config: InstallConfig,
    pub duration_seconds: u64,
    pub packages_installed: u32,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub log_path: Option<PathBuf>,
}