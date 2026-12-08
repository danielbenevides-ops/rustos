//! RUSTOS Initramfs Generator Integration
//! This module provides a Rust interface to build initramfs using initramfs-rust
//! and integrate with mkiso-rust.

use std::{
    path::{Path, PathBuf},
    process::Command,
};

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

/// Initramfs generator using initramfs-rust binary
pub struct InitramfsGenerator {
    config: InitramfsConfig,
    initramfs_gen_path: PathBuf,
    project_root: PathBuf,
}

impl InitramfsGenerator {
    /// Create a new initramfs generator
    pub fn new(config: InitramfsConfig, project_root: PathBuf) -> Result<Self> {
        let initramfs_gen_path = project_root
            .join("reconstruction")
            .join("initramfs-rust")
            .join("rust_faithful")
            .join("target")
            .join("release")
            .join("initramfs-gen");

        if !initramfs_gen_path.exists() {
            anyhow::bail!(
                "initramfs-gen binary not found at {}. Run 'cargo build --release --bin initramfs-gen' first.",
                initramfs_gen_path.display()
            );
        }

        Ok(Self {
            config,
            initramfs_gen_path,
            project_root,
        })
    }

    /// Create generator with default config
    pub fn with_defaults(project_root: PathBuf) -> Result<Self> {
        Self::new(InitramfsConfig::default(), project_root)
    }

    /// Set kernel version
    pub fn kernel_version(mut self, version: String) -> Self {
        self.config.kernel_version = Some(version);
        self
    }

    /// Set kernel directory
    pub fn kernel_dir(mut self, dir: PathBuf) -> Self {
        self.config.kernel_dir = Some(dir);
        self
    }

    /// Set output file
    pub fn output(mut self, output: PathBuf) -> Self {
        self.config.output = output;
        self
    }

    /// Set compression
    pub fn compression(mut self, compression: CompressionAlgorithm, level: Option<i32>) -> Self {
        self.config.compression = compression;
        self.config.compress_level = level;
        self
    }

    /// Set host-only mode
    pub fn host_only(mut self, mode: HostOnlyMode) -> Self {
        self.config.host_only = mode;
        self
    }

    /// Enable/disable early microcode
    pub fn early_microcode(mut self, enabled: bool) -> Self {
        self.config.early_microcode = enabled;
        self
    }

    /// Add force modules
    pub fn force_modules(mut self, modules: Vec<String>) -> Self {
        self.config.force_modules.extend(modules);
        self
    }

    /// Set kernel command line
    pub fn kernel_cmdline(mut self, cmdline: String) -> Self {
        self.config.kernel_cmdline = Some(cmdline);
        self
    }

    /// Enable verbose output
    pub fn verbose(mut self) -> Self {
        self.config.verbose = true;
        self
    }

    /// Enable quiet output
    pub fn quiet(mut self) -> Self {
        self.config.quiet = true;
        self
    }

    /// Enable dry run
    pub fn dry_run(mut self) -> Self {
        self.config.dry_run = true;
        self
    }

    /// Build the initramfs
    pub fn build(&self) -> Result<PathBuf> {
        let mut args = vec!["generate".to_string()];

        // Kernel version
        if let Some(kv) = &self.config.kernel_version {
            args.push("--kernel".to_string());
            args.push(kv.clone());
        }

        // Kernel directory
        if let Some(kd) = &self.config.kernel_dir {
            args.push("--kernel-dir".to_string());
            args.push(kd.to_string_lossy().to_string());
        }

        // Output
        args.push("--output".to_string());
        args.push(self.config.output.to_string_lossy().to_string());

        // Compression
        args.push("--compression".to_string());
        args.push(self.config.compression.as_arg().to_string());

        if let Some(level) = self.config.compress_level {
            args.push("--compress-level".to_string());
            args.push(level.to_string());
        }

        // Host-only
        args.push("--host-only".to_string());
        args.push(self.config.host_only.as_arg().to_string());

        // Early microcode
        if self.config.early_microcode {
            args.push("--early-microcode".to_string());
        } else {
            args.push("--no-early-microcode".to_string());
        }

        // Force modules
        for module in &self.config.force_modules {
            args.push("--force-modules".to_string());
            args.push(module.clone());
        }

        // Add modules
        for module in &self.config.add_modules {
            args.push("--add-modules".to_string());
            args.push(module.clone());
        }

        // Omit modules
        for module in &self.config.omit_modules {
            args.push("--omit-modules".to_string());
            args.push(module.clone());
        }

        // Kernel command line
        if let Some(cmdline) = &self.config.kernel_cmdline {
            args.push("--kernel-cmdline".to_string());
            args.push(cmdline.clone());
        }

        // Verbose/quiet
        if self.config.verbose {
            args.push("--verbose".to_string());
        }
        if self.config.quiet {
            args.push("--quiet".to_string());
        }

        // Dry run
        if self.config.dry_run {
            args.push("--dry-run".to_string());
        }

        // Config file (if exists)
        let config_file = self.project_root.join("scripts").join("initramfs").join("config.toml");
        if config_file.exists() {
            args.push("--conf".to_string());
            args.push(config_file.to_string_lossy().to_string());
        }

        log::info!("Running initramfs-gen with args: {:?}", args);

        let mut cmd = Command::new(&self.initramfs_gen_path);
        cmd.args(&args)
            .current_dir(&self.project_root)
            .stdout(std::process::Stdio::inherit())
            .stderr(std::process::Stdio::inherit());

        let status = cmd.status().context("Failed to execute initramfs-gen")?;

        if !status.success() {
            anyhow::bail!("initramfs-gen failed with exit code: {:?}", status.code());
        }

        log::info!("Initramfs generated successfully: {}", self.config.output.display());
        Ok(self.config.output.clone())
    }

    /// Build and copy to ISO boot directory
    pub fn build_for_iso(&self, iso_dir: &Path) -> Result<PathBuf> {
        let output = self.build()?;

        // Copy to ISO boot directory
        let iso_boot_dir = iso_dir.join("boot");
        std::fs::create_dir_all(&iso_boot_dir)?;

        let iso_initramfs = iso_boot_dir.join("initramfs-linux.img");
        std::fs::copy(&output, &iso_initramfs)
            .context("Failed to copy initramfs to ISO boot directory")?;

        log::info!("Copied initramfs to ISO: {}", iso_initramfs.display());
        Ok(iso_initramfs)
    }
}

/// Configuration for mkiso integration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MkisoInitramfsConfig {
    /// Enable initramfs generation
    pub enabled: bool,
    /// Path to initramfs configuration
    pub config_path: Option<PathBuf>,
    /// Kernel version for initramfs
    pub kernel_version: Option<String>,
    /// Kernel modules directory
    pub kernel_dir: Option<PathBuf>,
    /// Output initramfs filename in ISO
    pub iso_initramfs_name: String,
    /// Kernel command line for bootloader
    pub kernel_cmdline: String,
}

impl Default for MkisoInitramfsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            config_path: None,
            kernel_version: None,
            kernel_dir: None,
            iso_initramfs_name: "initramfs-linux.img".to_string(),
            kernel_cmdline: "root=LABEL=RUSTOS_ROOT rw quiet initrd=initramfs-linux.img".to_string(),
        }
    }
}

/// Integration with mkiso-rust
pub struct MkisoInitramfsIntegration {
    config: MkisoInitramfsConfig,
    project_root: PathBuf,
}

impl MkisoInitramfsIntegration {
    /// Create new mkiso integration
    pub fn new(config: MkisoInitramfsConfig, project_root: PathBuf) -> Self {
        Self { config, project_root }
    }

    /// Generate initramfs for ISO build
    pub fn generate_for_iso(&self, iso_dir: &Path, kernel_version: Option<String>) -> Result<PathBuf> {
        if !self.config.enabled {
            log::info!("Initramfs generation disabled in mkiso config");
            return Ok(iso_dir.join("boot").join(&self.config.iso_initramfs_name));
        }

        let mut initramfs_config = InitramfsConfig::default();

        // Override with mkiso config
        if let Some(kv) = kernel_version.or(self.config.kernel_version.clone()) {
            initramfs_config.kernel_version = Some(kv);
        }
        if let Some(kd) = &self.config.kernel_dir {
            initramfs_config.kernel_dir = Some(kd.clone());
        }
        initramfs_config.output = iso_dir.join("boot").join(&self.config.iso_initramfs_name);
        initramfs_config.kernel_cmdline = Some(self.config.kernel_cmdline.clone());

        let generator = InitramfsGenerator::new(initramfs_config, self.project_root.clone())?;
        generator.build()
    }

    /// Update mkiso.toml with initramfs configuration
    pub fn update_mkiso_config(&self, mkiso_toml_path: &Path) -> Result<()> {
        use std::fs;

        let content = fs::read_to_string(mkiso_toml_path)?;
        let mut config: toml::Value = content.parse()?;

        // Update kernel_params in profiles to include initrd
        if let Some(profiles) = config.get_mut("profiles") {
            if let Some(profiles_table) = profiles.as_table_mut() {
                for (_, profile) in profiles_table {
                    if let Some(profile_table) = profile.as_table_mut() {
                        // Update kernel_params to include initrd
                        if let Some(kernel_params) = profile_table.get_mut("kernel_params") {
                            if let Some(params_array) = kernel_params.as_array_mut() {
                                // Check if initrd is already in params
                                let has_initrd = params_array.iter().any(|v| {
                                    v.as_str().map(|s| s.contains("initrd")).unwrap_or(false)
                                });
                                if !has_initrd {
                                    params_array.push(toml::Value::String(
                                        "initrd=initramfs-linux.img".to_string()
                                    ));
                                }
                            }
                        }
                    }
                }
            }
        }

        // Write back
        let new_content = toml::to_string_pretty(&config)?;
        fs::write(mkiso_toml_path, new_content)?;

        log::info!("Updated mkiso configuration at {}", mkiso_toml_path.display());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = InitramfsConfig::default();
        assert_eq!(config.compression, CompressionAlgorithm::Zstd);
        assert_eq!(config.compress_level, Some(19));
        assert!(config.force_modules.contains(&"virtio".to_string()));
        assert!(config.force_modules.contains(&"ext4".to_string()));
        assert!(config.hooks.contains(&"base".to_string()));
        assert!(config.hooks.contains(&"resume".to_string()));
    }

    #[test]
    fn test_compression_extension() {
        assert_eq!(CompressionAlgorithm::Zstd.extension(), "zst");
        assert_eq!(CompressionAlgorithm::Gzip.extension(), "gz");
        assert_eq!(CompressionAlgorithm::Xz.extension(), "xz");
    }
}