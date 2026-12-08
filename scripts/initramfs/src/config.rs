//! Configuration for initramfs generation

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

/// Configuration for initramfs generation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InitramfsConfig {
    /// Kernel version (empty = auto-detect)
    pub kernel_version: Option<String>,
    /// Kernel modules directory (empty = auto-detect)
    pub kernel_dir: Option<PathBuf>,
    /// Output initramfs file
    pub output: PathBuf,
    /// Compression algorithm
    pub compression: CompressionAlgorithm,
    /// Compression level
    pub compress_level: Option<i32>,
    /// Host-only mode
    pub host_only: HostOnlyMode,
    /// Early microcode
    pub early_microcode: bool,
    /// Force modules
    pub force_modules: Vec<String>,
    /// Additional modules
    pub add_modules: Vec<String>,
    /// Omit modules
    pub omit_modules: Vec<String>,
    /// Install items
    pub install_items: Vec<String>,
    /// Hooks to include
    pub hooks: Vec<String>,
    /// Firmware directories
    pub firmware_dirs: Vec<PathBuf>,
    /// Binary directories
    pub binary_dirs: Vec<PathBuf>,
    /// Kernel command line
    pub kernel_cmdline: Option<String>,
    /// Verbose output
    pub verbose: bool,
    /// Quiet output
    pub quiet: bool,
    /// Dry run
    pub dry_run: bool,
}

impl InitramfsConfig {
    /// Load configuration from file
    pub fn from_file(path: &Path) -> Result<Self> {
        let content = std::fs::read_to_string(path)
            .with_context(|| format!("Failed to read config file: {}", path.display()))?;
        let config: InitramfsConfig = toml::from_str(&content)
            .with_context(|| format!("Failed to parse config file: {}", path.display()))?;
        Ok(config)
    }
}

impl Default for InitramfsConfig {
    fn default() -> Self {
        Self {
            kernel_version: None,
            kernel_dir: None,
            output: PathBuf::from("initramfs-linux.img"),
            compression: CompressionAlgorithm::Zstd,
            compress_level: Some(19),
            host_only: HostOnlyMode::Auto,
            early_microcode: true,
            force_modules: vec![
                // Virtio modules
                "virtio".to_string(),
                "virtio_blk".to_string(),
                "virtio_net".to_string(),
                "virtio_scsi".to_string(),
                // SCSI modules
                "scsi_mod".to_string(),
                "sd_mod".to_string(),
                "sr_mod".to_string(),
                "cdrom".to_string(),
                // Loop device
                "loop".to_string(),
                // Filesystem modules
                "squashfs".to_string(),
                "zstd".to_string(),
                "xfs".to_string(),
                "btrfs".to_string(),
                "ext4".to_string(),
                "vfat".to_string(),
                // NLS modules
                "nls_utf8".to_string(),
                "nls_cp437".to_string(),
            ],
            add_modules: vec![],
            omit_modules: vec![],
            install_items: vec![
                "busybox".to_string(),
                "sh".to_string(),
                "mount".to_string(),
                "umount".to_string(),
                "switch_root".to_string(),
                "cryptsetup".to_string(),
                "dmsetup".to_string(),
                "mdadm".to_string(),
                "iscsistart".to_string(),
                "udevd".to_string(),
                "udevadm".to_string(),
                "modprobe".to_string(),
                "lsmod".to_string(),
                "insmod".to_string(),
                "rmmod".to_string(),
                "blkid".to_string(),
                "findfs".to_string(),
                "fsck".to_string(),
                "fsck.ext4".to_string(),
                "fsck.xfs".to_string(),
                "fsck.btrfs".to_string(),
                "kexec".to_string(),
                "reboot".to_string(),
                "poweroff".to_string(),
            ],
            hooks: vec![
                "base".to_string(),
                "udev".to_string(),
                "autodetect".to_string(),
                "modconf".to_string(),
                "block".to_string(),
                "filesystems".to_string(),
                "keyboard".to_string(),
                "fsck".to_string(),
                "resume".to_string(),
            ],
            firmware_dirs: vec![
                PathBuf::from("/usr/lib/firmware"),
                PathBuf::from("/lib/firmware"),
            ],
            binary_dirs: vec![
                PathBuf::from("/usr/bin"),
                PathBuf::from("/bin"),
                PathBuf::from("/usr/sbin"),
                PathBuf::from("/sbin"),
            ],
            kernel_cmdline: Some("root=LABEL=RUSTOS_ROOT rw quiet initrd=initramfs-linux.img".to_string()),
            verbose: false,
            quiet: false,
            dry_run: false,
        }
    }
}

/// Compression algorithms supported by initramfs-rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CompressionAlgorithm {
    Gzip,
    Xz,
    Zstd,
    Lz4,
    Lzo,
    Lzma,
    Bzip2,
    Cat,
}

impl Default for CompressionAlgorithm {
    fn default() -> Self {
        CompressionAlgorithm::Zstd
    }
}

impl CompressionAlgorithm {
    pub fn extension(&self) -> &'static str {
        match self {
            CompressionAlgorithm::Gzip => "gz",
            CompressionAlgorithm::Xz => "xz",
            CompressionAlgorithm::Zstd => "zst",
            CompressionAlgorithm::Lz4 => "lz4",
            CompressionAlgorithm::Lzo => "lzo",
            CompressionAlgorithm::Lzma => "lzma",
            CompressionAlgorithm::Bzip2 => "bz2",
            CompressionAlgorithm::Cat => "cpio",
        }
    }

    pub fn as_arg(&self) -> &'static str {
        match self {
            CompressionAlgorithm::Gzip => "gzip",
            CompressionAlgorithm::Xz => "xz",
            CompressionAlgorithm::Zstd => "zstd",
            CompressionAlgorithm::Lz4 => "lz4",
            CompressionAlgorithm::Lzo => "lzo",
            CompressionAlgorithm::Lzma => "lzma",
            CompressionAlgorithm::Bzip2 => "bzip2",
            CompressionAlgorithm::Cat => "cat",
        }
    }

    pub fn from_str(s: &str) -> Result<Self> {
        match s.to_lowercase().as_str() {
            "gzip" | "gz" => Ok(CompressionAlgorithm::Gzip),
            "xz" => Ok(CompressionAlgorithm::Xz),
            "zstd" | "zst" => Ok(CompressionAlgorithm::Zstd),
            "lz4" => Ok(CompressionAlgorithm::Lz4),
            "lzo" => Ok(CompressionAlgorithm::Lzo),
            "lzma" => Ok(CompressionAlgorithm::Lzma),
            "bzip2" | "bz2" => Ok(CompressionAlgorithm::Bzip2),
            "cat" | "none" => Ok(CompressionAlgorithm::Cat),
            _ => anyhow::bail!("Unknown compression algorithm: {}", s),
        }
    }
}

/// Host-only modes
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HostOnlyMode {
    HostOnly,
    NoHostOnly,
    Auto,
}

impl Default for HostOnlyMode {
    fn default() -> Self {
        HostOnlyMode::Auto
    }
}

impl HostOnlyMode {
    pub fn as_arg(&self) -> &'static str {
        match self {
            HostOnlyMode::HostOnly => "hostonly",
            HostOnlyMode::NoHostOnly => "nohostonly",
            HostOnlyMode::Auto => "auto",
        }
    }

    pub fn from_str(s: &str) -> Result<Self> {
        match s.to_lowercase().as_str() {
            "hostonly" => Ok(HostOnlyMode::HostOnly),
            "nohostonly" => Ok(HostOnlyMode::NoHostOnly),
            "auto" => Ok(HostOnlyMode::Auto),
            _ => anyhow::bail!("Unknown host-only mode: {}", s),
        }
    }
}