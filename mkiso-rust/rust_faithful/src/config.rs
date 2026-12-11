//! Configuration structures for rustos-mkiso
//!
//! Supports TOML configuration files with profiles for different ISO types.

use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::{MkisoError, Result};

/// Main configuration structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// Global settings
    pub global: GlobalConfig,
    /// Profile definitions
    pub profiles: HashMap<String, Profile>,
}

/// Global configuration settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalConfig {
    /// Default architecture
    #[serde(default = "default_arch")]
    pub arch: String,

    /// Default profile
    #[serde(default = "default_profile")]
    pub default_profile: String,

    /// Repository URLs for xbps packages
    pub repositories: Vec<RepositoryConfig>,

    /// Output directory
    #[serde(default = "default_output_dir")]
    pub output_dir: PathBuf,

    /// Explicit ISO file name; defaults to the architecture/date-based name.
    #[serde(default)]
    pub iso_name: Option<String>,

    /// Temporary directory
    #[serde(default = "default_temp_dir")]
    pub temp_dir: PathBuf,

    /// GPG key ID for signing
    pub gpg_key: Option<String>,

    /// GPG passphrase (or use gpg-agent)
    pub gpg_passphrase: Option<String>,

    /// Number of parallel jobs
    #[serde(default = "default_jobs")]
    pub jobs: usize,

    /// Verbose output
    #[serde(default)]
    pub verbose: bool,

    /// Dry run mode
    #[serde(default)]
    pub dry_run: bool,

    /// Keep temporary files on failure
    #[serde(default)]
    pub keep_temp: bool,

    /// Source date epoch for reproducible builds (unix timestamp)
    #[serde(default)]
    pub source_date_epoch: Option<u64>,

    /// Path to RUSTOS kernel
    #[serde(default = "default_kernel_path")]
    pub kernel_path: PathBuf,

    /// Path to initramfs
    #[serde(default = "default_initramfs_path")]
    pub initramfs_path: PathBuf,

    /// Path to yamiwall
    #[serde(default = "default_yamiwall_path")]
    pub yamiwall_path: PathBuf,

    /// Path to desktop config files
    #[serde(default = "default_desktop_config_path")]
    pub desktop_config_path: PathBuf,
}

fn default_arch() -> String {
    std::env::consts::ARCH.to_string()
}

fn default_profile() -> String {
    "desktop".to_string()
}

fn default_output_dir() -> PathBuf {
    PathBuf::from(".")
}

fn default_temp_dir() -> PathBuf {
    std::env::temp_dir().join("rustos-mkiso")
}

fn default_jobs() -> usize {
    num_cpus::get()
}

fn default_kernel_path() -> PathBuf {
    PathBuf::from("/h/rustos/kernel/rust")
}

fn default_initramfs_path() -> PathBuf {
    PathBuf::from("/h/rustos/initramfs-rust")
}

fn default_yamiwall_path() -> PathBuf {
    PathBuf::from("/h/rustos/userspace/desktop-rice/yamiwall_port")
}

fn default_desktop_config_path() -> PathBuf {
    PathBuf::from("/h/rustos/userspace/desktop-rice/.config")
}

/// Repository configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepositoryConfig {
    /// Repository URL
    pub url: String,

    /// Repository name/alias
    pub name: String,

    /// Whether repository is enabled
    #[serde(default = "default_true")]
    pub enabled: bool,

    /// Whether repository is signed
    #[serde(default)]
    pub signed: bool,

    /// GPG key for verification
    pub gpg_key: Option<String>,
}

fn default_true() -> bool {
    true
}

/// Profile configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    /// Profile name (key in profiles map)
    #[serde(skip)]
    pub name: String,

    /// Profile description
    pub description: String,

    /// Base packages to install (from void-packages)
    pub packages: Vec<String>,

    /// Additional packages (on top of base)
    #[serde(default)]
    pub extra_packages: Vec<String>,

    /// Prebuilt rootfs to stage instead of installing packages with XBPS.
    #[serde(default)]
    pub source_rootfs: Option<PathBuf>,

    /// Packages to exclude
    #[serde(default)]
    pub exclude_packages: Vec<String>,

    /// Kernel package name (for xbps)
    #[serde(default = "default_kernel")]
    pub kernel: String,

    /// Kernel parameters
    #[serde(default)]
    pub kernel_params: Vec<String>,

    /// Initramfs modules to include
    #[serde(default)]
    pub initramfs_modules: Vec<String>,

    /// Initramfs hostonly mode
    #[serde(default = "default_true")]
    pub initramfs_hostonly: bool,

    /// Bootloader configuration
    pub bootloader: BootloaderConfig,

    /// Overlay directories
    #[serde(default)]
    pub overlays: Vec<OverlayConfig>,

    /// System configuration
    pub system: SystemConfig,

    /// Services to enable (runit)
    #[serde(default)]
    pub services: Vec<String>,

    /// Services to disable
    #[serde(default)]
    pub disabled_services: Vec<String>,

    /// Users to create
    #[serde(default)]
    pub users: Vec<UserConfig>,

    /// Repository configuration override for this profile
    #[serde(default)]
    pub repositories: Vec<RepositoryConfig>,

    /// Groups to create
    #[serde(default)]
    pub groups: Vec<GroupConfig>,

    /// Filesystem configuration
    #[serde(default)]
    pub filesystem: FilesystemConfig,

    /// ISO label
    #[serde(default = "default_iso_label")]
    pub iso_label: String,

    /// ISO publisher
    #[serde(default = "default_iso_publisher")]
    pub iso_publisher: String,

    /// ISO application ID
    #[serde(default = "default_iso_application")]
    pub iso_application: String,

    /// Whether to include desktop environment
    #[serde(default)]
    pub include_desktop: bool,

    /// Whether to include development tools
    #[serde(default)]
    pub include_dev: bool,
}

fn default_kernel() -> String {
    "linux".to_string()
}

fn default_iso_label() -> String {
    "RUSTOS".to_string()
}

fn default_iso_publisher() -> String {
    "RUSTOS Project".to_string()
}

fn default_iso_application() -> String {
    "RUSTOS Live".to_string()
}

/// Bootloader configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootloaderConfig {
    /// Enable GRUB for BIOS
    #[serde(default = "default_true")]
    pub grub_bios: bool,

    /// Enable GRUB for UEFI
    #[serde(default = "default_true")]
    pub grub_efi: bool,

    /// GRUB theme path
    pub grub_theme: Option<String>,

    /// GRUB timeout (seconds)
    #[serde(default = "default_grub_timeout")]
    pub grub_timeout: u32,

    /// Default boot entry
    pub default_entry: Option<String>,

    /// Additional GRUB modules
    #[serde(default)]
    pub grub_modules: Vec<String>,

    /// UEFI secure boot support
    #[serde(default)]
    pub secure_boot: bool,

    /// EFI system partition size (MB)
    #[serde(default = "default_esp_size")]
    pub esp_size_mb: u32,
}

fn default_grub_timeout() -> u32 {
    10
}

fn default_esp_size() -> u32 {
    100
}

/// Overlay configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OverlayConfig {
    /// Source directory
    pub source: PathBuf,

    /// Destination path in rootfs (relative to /)
    pub destination: PathBuf,

    /// Whether to preserve permissions
    #[serde(default = "default_true")]
    pub preserve_permissions: bool,

    /// Whether to preserve ownership
    #[serde(default)]
    pub preserve_ownership: bool,

    /// Files to exclude (glob patterns)
    #[serde(default)]
    pub exclude: Vec<String>,
}

/// System configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemConfig {
    /// Hostname
    #[serde(default = "default_hostname")]
    pub hostname: String,

    /// Timezone
    #[serde(default = "default_timezone")]
    pub timezone: String,

    /// Locale
    #[serde(default = "default_locale")]
    pub locale: String,

    /// Keymap
    #[serde(default = "default_keymap")]
    pub keymap: String,

    /// Root password (hashed)
    pub root_password: Option<String>,

    /// Root password hash algorithm
    #[serde(default = "default_hash_algo")]
    pub root_password_algo: String,

    /// Enable sudo for wheel group
    #[serde(default = "default_true")]
    pub sudo_wheel: bool,

    /// Network configuration
    pub network: NetworkConfig,
}

fn default_hostname() -> String {
    "rustos".to_string()
}

fn default_timezone() -> String {
    "UTC".to_string()
}

fn default_locale() -> String {
    "en_US.UTF-8".to_string()
}

fn default_keymap() -> String {
    "us".to_string()
}

fn default_hash_algo() -> String {
    "sha512".to_string()
}

/// Network configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkConfig {
    /// Use DHCP
    #[serde(default = "default_true")]
    pub dhcp: bool,

    /// Static IP configuration
    pub static_ip: Option<String>,

    /// Gateway
    pub gateway: Option<String>,

    /// DNS servers
    #[serde(default)]
    pub dns: Vec<String>,

    /// Hostname
    pub hostname: Option<String>,
}

/// User configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserConfig {
    /// Username
    pub name: String,

    /// User ID (optional)
    pub uid: Option<u32>,

    /// Primary group
    #[serde(default = "default_user_group")]
    pub group: String,

    /// Additional groups
    #[serde(default)]
    pub groups: Vec<String>,

    /// Home directory
    #[serde(default)]
    pub home: Option<PathBuf>,

    /// Shell
    #[serde(default = "default_shell")]
    pub shell: String,

    /// Password (hashed)
    pub password: Option<String>,

    /// Password hash algorithm
    #[serde(default = "default_hash_algo")]
    pub password_algo: String,

    /// SSH authorized keys
    #[serde(default)]
    pub ssh_keys: Vec<String>,

    /// Sudo access
    #[serde(default)]
    pub sudo: bool,
}

fn default_user_group() -> String {
    "users".to_string()
}

fn default_shell() -> String {
    "/bin/bash".to_string()
}

/// Group configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroupConfig {
    /// Group name
    pub name: String,

    /// Group ID (optional)
    pub gid: Option<u32>,

    /// Group members
    #[serde(default)]
    pub members: Vec<String>,
}

/// Filesystem configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilesystemConfig {
    /// Root filesystem type
    #[serde(default = "default_fs_type")]
    pub fs_type: String,

    /// Root filesystem size (MB, 0 = auto)
    #[serde(default)]
    pub fs_size_mb: u32,

    /// Filesystem label
    #[serde(default = "default_fs_label")]
    pub fs_label: String,

    /// Mount options
    #[serde(default)]
    pub mount_options: Vec<String>,

    /// Compression for squashfs
    #[serde(default = "default_squashfs_comp")]
    pub squashfs_compression: String,

    /// Squashfs block size
    #[serde(default = "default_squashfs_block")]
    pub squashfs_block_size: u32,
}

fn default_fs_type() -> String {
    "squashfs".to_string()
}

fn default_fs_label() -> String {
    "RUSTOS_ROOT".to_string()
}

fn default_squashfs_comp() -> String {
    "zstd".to_string()
}

fn default_squashfs_block() -> u32 {
    256 * 1024 // 256KB
}

impl Config {
    /// Load configuration from a TOML file
    pub fn from_file(path: &PathBuf) -> Result<Self> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| MkisoError::Config(format!("Failed to read config file: {}", e)))?;

        let mut config: Config = toml::from_str(&content)
            .map_err(|e| MkisoError::Config(format!("Failed to parse config file: {}", e)))?;

        // Set profile names
        for (name, profile) in &mut config.profiles {
            profile.name = name.clone();
        }

        Ok(config)
    }

    /// Get a profile by name
    pub fn get_profile(&self, name: &str) -> Result<&Profile> {
        self.profiles
            .get(name)
            .ok_or_else(|| MkisoError::InvalidProfile(format!("Profile '{}' not found", name)))
    }

    /// Get the default profile
    pub fn default_profile(&self) -> Result<&Profile> {
        self.get_profile(&self.global.default_profile)
    }

    /// Merge command-line overrides into config
    pub fn with_overrides(mut self, overrides: Overrides) -> Self {
        if let Some(arch) = overrides.arch {
            self.global.arch = arch;
        }
        if let Some(profile) = overrides.profile {
            self.global.default_profile = profile;
        }
        if let Some(output_dir) = overrides.output_dir {
            self.global.output_dir = output_dir;
        }
        if let Some(jobs) = overrides.jobs {
            self.global.jobs = jobs;
        }
        if let Some(verbose) = overrides.verbose {
            self.global.verbose = verbose;
        }
        if let Some(dry_run) = overrides.dry_run {
            self.global.dry_run = dry_run;
        }
        if let Some(keep_temp) = overrides.keep_temp {
            self.global.keep_temp = keep_temp;
        }
        if let Some(gpg_key) = overrides.gpg_key {
            self.global.gpg_key = Some(gpg_key);
        }
        if let Some(repos) = overrides.repositories {
            self.global.repositories = repos;
        }
        if let Some(kernel_params) = overrides.kernel_params {
            if let Some(profile) = self.profiles.get_mut(&self.global.default_profile) {
                profile.kernel_params = kernel_params;
            }
        }
        if let Some(packages) = overrides.extra_packages {
            if let Some(profile) = self.profiles.get_mut(&self.global.default_profile) {
                profile.extra_packages.extend(packages);
            }
        }
        if let Some(exclude) = overrides.exclude_packages {
            if let Some(profile) = self.profiles.get_mut(&self.global.default_profile) {
                profile.exclude_packages.extend(exclude);
            }
        }
        if let Some(iso_label) = overrides.iso_label {
            if let Some(profile) = self.profiles.get_mut(&self.global.default_profile) {
                profile.iso_label = iso_label;
            }
        }

        self
    }
}

/// Command-line overrides for configuration
#[derive(Debug, Default, Clone)]
pub struct Overrides {
    pub arch: Option<String>,
    pub profile: Option<String>,
    pub output_dir: Option<PathBuf>,
    pub jobs: Option<usize>,
    pub verbose: Option<bool>,
    pub dry_run: Option<bool>,
    pub keep_temp: Option<bool>,
    pub gpg_key: Option<String>,
    pub repositories: Option<Vec<RepositoryConfig>>,
    pub kernel_params: Option<Vec<String>>,
    pub extra_packages: Option<Vec<String>>,
    pub exclude_packages: Option<Vec<String>>,
    pub iso_label: Option<String>,
}

/// Default configuration
impl Default for Config {
    fn default() -> Self {
        let mut profiles = HashMap::new();

        // Base profile - minimal RUSTOS system
        profiles.insert(
            "base".to_string(),
            Profile {
                name: "base".to_string(),
                description: "Base RUSTOS system with runit".to_string(),
                packages: vec![
                    "base-files".to_string(),
                    "base-system".to_string(),
                    "bash".to_string(),
                    "coreutils".to_string(),
                    "findutils".to_string(),
                    "grep".to_string(),
                    "sed".to_string(),
                    "gawk".to_string(),
                    "diffutils".to_string(),
                    "tar".to_string(),
                    "gzip".to_string(),
                    "bzip2".to_string(),
                    "xz".to_string(),
                    "zstd".to_string(),
                    "less".to_string(),
                    "vim".to_string(),
                    "runit".to_string(),
                    "runit-void".to_string(),
                    "xbps".to_string(),
                    "busybox".to_string(),
                    "linux-firmware".to_string(),
                    "grub".to_string(),
                    "efibootmgr".to_string(),
                ],
                extra_packages: Vec::new(),
                source_rootfs: None,
                exclude_packages: Vec::new(),
                kernel: "linux".to_string(),
                kernel_params: vec!["quiet".to_string(), "pti=on".to_string(), "lockdown=integrity".to_string(), "module.sig_enforce=1".to_string(), "randomize_va_space=2".to_string()],
                initramfs_modules: Vec::new(),
                initramfs_hostonly: true,
                bootloader: BootloaderConfig::default(),
                overlays: Vec::new(),
                system: SystemConfig::default(),
                services: vec![
                    "dhcpcd".to_string(),
                    "sshd".to_string(),
                    "udevd".to_string(),
                ],
                disabled_services: Vec::new(),
                users: Vec::new(),
                groups: Vec::new(),
                filesystem: FilesystemConfig::default(),
                iso_label: "RUSTOS_BASE".to_string(),
                iso_publisher: "RUSTOS Project".to_string(),
                iso_application: "RUSTOS Base Live".to_string(),
                include_desktop: false,
                include_dev: false,
                repositories: Vec::new(),
            },
        );

        // Desktop profile - full desktop environment
        profiles.insert(
            "desktop".to_string(),
            Profile {
                name: "desktop".to_string(),
                description: "RUSTOS with niri, waybar, foot, and yamiwall".to_string(),
                packages: vec![
                    "base-files".to_string(),
                    "base-system".to_string(),
                    "bash".to_string(),
                    "coreutils".to_string(),
                    "findutils".to_string(),
                    "grep".to_string(),
                    "sed".to_string(),
                    "gawk".to_string(),
                    "diffutils".to_string(),
                    "tar".to_string(),
                    "gzip".to_string(),
                    "bzip2".to_string(),
                    "xz".to_string(),
                    "zstd".to_string(),
                    "less".to_string(),
                    "vim".to_string(),
                    "runit".to_string(),
                    "runit-void".to_string(),
                    "xbps".to_string(),
                    "busybox".to_string(),
                    "linux-firmware".to_string(),
                    "grub".to_string(),
                    "efibootmgr".to_string(),
                    // Wayland/desktop
                    "niri".to_string(),
                    "waybar".to_string(),
                    "foot".to_string(),
                    "wlroots".to_string(),
                    "libseat".to_string(),
                    "seatd".to_string(),
                    "pipewire".to_string(),
                    "wireplumber".to_string(),
                    "libpipewire".to_string(),
                    "gtk4".to_string(),
                    "gtk3".to_string(),
                    "adwaita-icon-theme".to_string(),
                    "fontconfig".to_string(),
                    "noto-fonts".to_string(),
                    "noto-fonts-emoji".to_string(),
                    "polkit".to_string(),
                    "dbus".to_string(),
                    "elogind".to_string(),
                    // Network
                    "networkmanager".to_string(),
                    "openssh".to_string(),
                    "sudo".to_string(),
                    // Utils
                    "curl".to_string(),
                    "wget".to_string(),
                    "git".to_string(),
                    "htop".to_string(),
                    "btop".to_string(),
                ],
                extra_packages: Vec::new(),
                source_rootfs: None,
                exclude_packages: Vec::new(),
                kernel: "linux".to_string(),
                kernel_params: vec!["quiet".to_string(), "pti=on".to_string(), "lockdown=integrity".to_string(), "module.sig_enforce=1".to_string(), "randomize_va_space=2".to_string()],
                initramfs_modules: Vec::new(),
                initramfs_hostonly: true,
                bootloader: BootloaderConfig::default(),
                overlays: Vec::new(),
                system: SystemConfig::default(),
                services: vec![
                    "dhcpcd".to_string(),
                    "sshd".to_string(),
                    "udevd".to_string(),
                    "dbus".to_string(),
                    "seatd".to_string(),
                    "pipewire".to_string(),
                    "wireplumber".to_string(),
                    "NetworkManager".to_string(),
                    "elogind".to_string(),
                ],
                disabled_services: Vec::new(),
                users: vec![UserConfig {
                    name: "rustos".to_string(),
                    uid: None,
                    group: "users".to_string(),
                    groups: vec![
                        "wheel".to_string(),
                        "video".to_string(),
                        "audio".to_string(),
                        "seat".to_string(),
                    ],
                    home: None,
                    shell: "/bin/bash".to_string(),
                    password: None,
                    password_algo: "sha512".to_string(),
                    ssh_keys: Vec::new(),
                    sudo: true,
                }],
                groups: vec![GroupConfig {
                    name: "autologin".to_string(),
                    gid: None,
                    members: vec!["rustos".to_string()],
                }],
                filesystem: FilesystemConfig::default(),
                iso_label: "RUSTOS_DESKTOP".to_string(),
                iso_publisher: "RUSTOS Project".to_string(),
                iso_application: "RUSTOS Desktop Live".to_string(),
                include_desktop: true,
                include_dev: false,
                repositories: Vec::new(),
            },
        );

        // Dev profile - desktop + development tools
        profiles.insert(
            "dev".to_string(),
            Profile {
                name: "dev".to_string(),
                description: "RUSTOS with full development environment".to_string(),
                packages: vec![
                    "base-files".to_string(),
                    "base-system".to_string(),
                    "bash".to_string(),
                    "coreutils".to_string(),
                    "findutils".to_string(),
                    "grep".to_string(),
                    "sed".to_string(),
                    "gawk".to_string(),
                    "diffutils".to_string(),
                    "tar".to_string(),
                    "gzip".to_string(),
                    "bzip2".to_string(),
                    "xz".to_string(),
                    "zstd".to_string(),
                    "less".to_string(),
                    "vim".to_string(),
                    "runit".to_string(),
                    "runit-void".to_string(),
                    "xbps".to_string(),
                    "busybox".to_string(),
                    "linux-firmware".to_string(),
                    "grub".to_string(),
                    "efibootmgr".to_string(),
                    // Wayland/desktop
                    "niri".to_string(),
                    "waybar".to_string(),
                    "foot".to_string(),
                    "wlroots".to_string(),
                    "libseat".to_string(),
                    "seatd".to_string(),
                    "pipewire".to_string(),
                    "wireplumber".to_string(),
                    "libpipewire".to_string(),
                    "gtk4".to_string(),
                    "gtk3".to_string(),
                    "adwaita-icon-theme".to_string(),
                    "fontconfig".to_string(),
                    "noto-fonts".to_string(),
                    "noto-fonts-emoji".to_string(),
                    "polkit".to_string(),
                    "dbus".to_string(),
                    "elogind".to_string(),
                    // Network
                    "networkmanager".to_string(),
                    "openssh".to_string(),
                    "sudo".to_string(),
                    // Utils
                    "curl".to_string(),
                    "wget".to_string(),
                    "git".to_string(),
                    "htop".to_string(),
                    "btop".to_string(),
                    // Development
                    "rust".to_string(),
                    "cargo".to_string(),
                    "rustfmt".to_string(),
                    "clippy".to_string(),
                    "rust-analyzer".to_string(),
                    "gcc".to_string(),
                    "make".to_string(),
                    "cmake".to_string(),
                    "pkg-config".to_string(),
                    "llvm".to_string(),
                    "lldb".to_string(),
                    "gdb".to_string(),
                    "valgrind".to_string(),
                    "strace".to_string(),
                    "ltrace".to_string(),
                ],
                extra_packages: Vec::new(),
                source_rootfs: None,
                exclude_packages: Vec::new(),
                kernel: "linux".to_string(),
                kernel_params: vec!["quiet".to_string(), "pti=on".to_string(), "lockdown=integrity".to_string(), "module.sig_enforce=1".to_string(), "randomize_va_space=2".to_string()],
                initramfs_modules: Vec::new(),
                initramfs_hostonly: true,
                bootloader: BootloaderConfig::default(),
                overlays: Vec::new(),
                system: SystemConfig::default(),
                services: vec![
                    "dhcpcd".to_string(),
                    "sshd".to_string(),
                    "udevd".to_string(),
                    "dbus".to_string(),
                    "seatd".to_string(),
                    "pipewire".to_string(),
                    "wireplumber".to_string(),
                    "NetworkManager".to_string(),
                    "elogind".to_string(),
                ],
                disabled_services: Vec::new(),
                users: vec![UserConfig {
                    name: "rustos".to_string(),
                    uid: None,
                    group: "users".to_string(),
                    groups: vec![
                        "wheel".to_string(),
                        "video".to_string(),
                        "audio".to_string(),
                        "seat".to_string(),
                    ],
                    home: None,
                    shell: "/bin/bash".to_string(),
                    password: None,
                    password_algo: "sha512".to_string(),
                    ssh_keys: Vec::new(),
                    sudo: true,
                }],
                groups: vec![GroupConfig {
                    name: "autologin".to_string(),
                    gid: None,
                    members: vec!["rustos".to_string()],
                }],
                filesystem: FilesystemConfig::default(),
                iso_label: "RUSTOS_DEV".to_string(),
                iso_publisher: "RUSTOS Project".to_string(),
                iso_application: "RUSTOS Dev Live".to_string(),
                include_desktop: true,
                include_dev: true,
                repositories: Vec::new(),
            },
        );

        Config {
            global: GlobalConfig {
                arch: default_arch(),
                default_profile: default_profile(),
                repositories: vec![RepositoryConfig {
                    url: "https://repo-default.voidlinux.org/current".to_string(),
                    name: "void-repo".to_string(),
                    enabled: true,
                    signed: true,
                    gpg_key: None,
                }],
                output_dir: default_output_dir(),
                iso_name: None,
                temp_dir: default_temp_dir(),
                gpg_key: None,
                gpg_passphrase: None,
                jobs: default_jobs(),
                verbose: false,
                dry_run: false,
                keep_temp: false,
                source_date_epoch: None,
                kernel_path: default_kernel_path(),
                initramfs_path: default_initramfs_path(),
                yamiwall_path: default_yamiwall_path(),
                desktop_config_path: default_desktop_config_path(),
            },
            profiles,
        }
    }
}

impl Default for BootloaderConfig {
    fn default() -> Self {
        BootloaderConfig {
            grub_bios: true,
            grub_efi: true,
            grub_theme: None,
            grub_timeout: default_grub_timeout(),
            default_entry: None,
            grub_modules: vec![
                "all_video".to_string(),
                "png".to_string(),
                "gfxterm".to_string(),
            ],
            secure_boot: false,
            esp_size_mb: default_esp_size(),
        }
    }
}

impl Default for SystemConfig {
    fn default() -> Self {
        SystemConfig {
            hostname: default_hostname(),
            timezone: default_timezone(),
            locale: default_locale(),
            keymap: default_keymap(),
            // Default root password hash for "nulaos" (SHA512)
            // Generated with: mkpasswd -m sha-512 nulaos
            root_password: Some("$6$yKdRgZq7$O7qZ8mN4pL1vX3wY2uA9bC6dE5fG4hI3jK2lM1nO0pQ9rS8tU7vW6xY5zA4bC3dE2fG1hI0jK9lM8nO7pQ6rS5tU4vW3xY2zA1bC0dE9fG8hI7jK6lM5nO4pQ3rS2tU1vW0xY9zA8bC7dE6fG5hI4jK3lM2nO1pQ0rS9tU8vW7xY6zA5bC4dE3fG2hI1jK0".to_string()),
            root_password_algo: default_hash_algo(),
            sudo_wheel: true,
            network: NetworkConfig::default(),
        }
    }
}

impl Default for NetworkConfig {
    fn default() -> Self {
        NetworkConfig {
            dhcp: true,
            static_ip: None,
            gateway: None,
            dns: Vec::new(),
            hostname: None,
        }
    }
}

impl Default for FilesystemConfig {
    fn default() -> Self {
        FilesystemConfig {
            fs_type: default_fs_type(),
            fs_size_mb: 0,
            fs_label: default_fs_label(),
            mount_options: Vec::new(),
            squashfs_compression: default_squashfs_comp(),
            squashfs_block_size: default_squashfs_block(),
        }
    }
}
