//! Mkiso-rust integration for initramfs-rust
//! This provides a drop-in replacement for mkiso's generate_initramfs function
//! that uses the initramfs-rust binary instead of the built-in implementation.

use std::{
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context, Result};
use log::{info, warn};

/// Configuration for mkiso initramfs integration
#[derive(Debug, Clone)]
pub struct MkisoInitramfsConfig {
    /// Path to initramfs-gen binary
    pub initramfs_gen_path: PathBuf,
    /// Kernel version
    pub kernel_version: String,
    /// Kernel modules directory
    pub kernel_dir: PathBuf,
    /// Output initramfs path
    pub output_path: PathBuf,
    /// Compression algorithm
    pub compression: CompressionAlgorithm,
    /// Compression level
    pub compress_level: i32,
    /// Host-only mode
    pub host_only: bool,
    /// Early microcode
    pub early_microcode: bool,
    /// Force modules
    pub force_modules: Vec<String>,
    /// Additional modules
    pub add_modules: Vec<String>,
    /// Kernel command line
    pub kernel_cmdline: String,
    /// Verbose output
    pub verbose: bool,
}

/// Compression algorithms
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompressionAlgorithm {
    Zstd,
    Gzip,
    Xz,
    Lz4,
}

impl CompressionAlgorithm {
    pub fn as_arg(&self) -> &'static str {
        match self {
            CompressionAlgorithm::Zstd => "zstd",
            CompressionAlgorithm::Gzip => "gzip",
            CompressionAlgorithm::Xz => "xz",
            CompressionAlgorithm::Lz4 => "lz4",
        }
    }

    pub fn extension(&self) -> &'static str {
        match self {
            CompressionAlgorithm::Zstd => "zst",
            CompressionAlgorithm::Gzip => "gz",
            CompressionAlgorithm::Xz => "xz",
            CompressionAlgorithm::Lz4 => "lz4",
        }
    }
}

impl Default for MkisoInitramfsConfig {
    fn default() -> Self {
        Self {
            initramfs_gen_path: PathBuf::new(),
            kernel_version: String::new(),
            kernel_dir: PathBuf::new(),
            output_path: PathBuf::new(),
            compression: CompressionAlgorithm::Zstd,
            compress_level: 19,
            host_only: true,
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
            kernel_cmdline: "root=LABEL=RUSTOS_ROOT rw quiet initrd=initramfs-linux.img".to_string(),
            verbose: false,
        }
    }
}

/// Generate initramfs using initramfs-rust binary
/// This replaces mkiso's built-in generate_initramfs function
pub fn generate_initramfs_mkiso(config: MkisoInitramfsConfig) -> Result<()> {
    info!("Generating initramfs for kernel {} using initramfs-rust", config.kernel_version);

    // Verify initramfs-gen binary exists
    if !config.initramfs_gen_path.exists() {
        anyhow::bail!(
            "initramfs-gen binary not found at {}",
            config.initramfs_gen_path.display()
        );
    }

    // Build command arguments
    let mut args = vec![
        "generate".to_string(),
        "--kernel".to_string(),
        config.kernel_version.clone(),
        "--kernel-dir".to_string(),
        config.kernel_dir.to_string_lossy().to_string(),
        "--output".to_string(),
        config.output_path.to_string_lossy().to_string(),
        "--compression".to_string(),
        config.compression.as_arg().to_string(),
        "--compress-level".to_string(),
        config.compress_level.to_string(),
        "--host-only".to_string(),
        if config.host_only { "hostonly" } else { "nohostonly" }.to_string(),
    ];

    // Early microcode
    if config.early_microcode {
        args.push("--early-microcode".to_string());
    } else {
        args.push("--no-early-microcode".to_string());
    }

    // Force modules
    for module in &config.force_modules {
        args.push("--force-modules".to_string());
        args.push(module.clone());
    }

    // Add modules
    for module in &config.add_modules {
        args.push("--add-modules".to_string());
        args.push(module.clone());
    }

    // Kernel command line
    args.push("--kernel-cmdline".to_string());
    args.push(config.kernel_cmdline.clone());

    // Verbose
    if config.verbose {
        args.push("--verbose".to_string());
    }

    // Run initramfs-gen
    info!("Running initramfs-gen with {} args", args.len());
    let mut cmd = Command::new(&config.initramfs_gen_path);
    cmd.args(&args)
        .stdout(std::process::Stdio::inherit())
        .stderr(std::process::Stdio::inherit());

    let status = cmd.status().context("Failed to execute initramfs-gen")?;

    if !status.success() {
        anyhow::bail!("initramfs-gen failed with exit code: {:?}", status.code());
    }

    info!("Initramfs generated successfully: {}", config.output_path.display());
    Ok(())
}

/// Auto-detect initramfs-gen binary path
pub fn find_initramfs_gen(project_root: &Path) -> Option<PathBuf> {
    let candidates = [
        project_root.join("reconstruction/initramfs-rust/rust_faithful/target/release/initramfs-gen"),
        project_root.join("target/release/initramfs-gen"),
        project_root.join("dist/initramfs/initramfs-gen"),
        PathBuf::from("/usr/bin/initramfs-gen"),
    ];

    for candidate in &candidates {
        if candidate.exists() {
            return Some(candidate.clone());
        }
    }
    None
}

/// Auto-detect kernel directory
pub fn find_kernel_dir(rootfs: &Path, kernel_version: &str) -> Option<PathBuf> {
    let candidates = [
        rootfs.join("lib/modules").join(kernel_version),
        rootfs.join("usr/lib/modules").join(kernel_version),
    ];

    for candidate in &candidates {
        if candidate.exists() {
            return Some(candidate.clone());
        }
    }
    None
}

/// Create config from mkiso build context
pub fn create_mkiso_initramfs_config(
    project_root: &Path,
    rootfs: &Path,
    iso_dir: &Path,
    kernel_version: &str,
    kernel_params: &str,
    verbose: bool,
) -> Result<MkisoInitramfsConfig> {
    let initramfs_gen_path = find_initramfs_gen(project_root)
        .context("initramfs-gen binary not found. Build it with: cargo build --release --bin initramfs-gen")?;

    let kernel_dir = find_kernel_dir(rootfs, kernel_version)
        .context("Kernel modules directory not found in rootfs")?;

    let output_path = iso_dir.join("boot").join(format!("initramfs-{}.img", kernel_version));

    Ok(MkisoInitramfsConfig {
        initramfs_gen_path,
        kernel_version: kernel_version.to_string(),
        kernel_dir,
        output_path,
        compression: CompressionAlgorithm::Zstd,
        compress_level: 19,
        host_only: true,
        early_microcode: true,
        force_modules: vec![
            "virtio".to_string(),
            "virtio_blk".to_string(),
            "virtio_net".to_string(),
            "virtio_scsi".to_string(),
            "scsi_mod".to_string(),
            "sd_mod".to_string(),
            "sr_mod".to_string(),
            "cdrom".to_string(),
            "loop".to_string(),
            "squashfs".to_string(),
            "zstd".to_string(),
            "xfs".to_string(),
            "btrfs".to_string(),
            "ext4".to_string(),
            "vfat".to_string(),
            "nls_utf8".to_string(),
            "nls_cp437".to_string(),
        ],
        add_modules: vec![],
        kernel_cmdline: format!("{} initrd=initramfs-{}.img", kernel_params, kernel_version),
        verbose,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compression_args() {
        assert_eq!(CompressionAlgorithm::Zstd.as_arg(), "zstd");
        assert_eq!(CompressionAlgorithm::Zstd.extension(), "zst");
        assert_eq!(CompressionAlgorithm::Gzip.as_arg(), "gzip");
        assert_eq!(CompressionAlgorithm::Gzip.extension(), "gz");
    }
}