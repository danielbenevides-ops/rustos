//! Initramfs generator using initramfs-rust binary

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result};
use log::info;

use crate::config::{InitramfsConfig, CompressionAlgorithm, HostOnlyMode};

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

        info!("Running initramfs-gen with args: {:?}", args);

        let mut cmd = Command::new(&self.initramfs_gen_path);
        cmd.args(&args)
            .current_dir(&self.project_root)
            .stdout(std::process::Stdio::inherit())
            .stderr(std::process::Stdio::inherit());

        let status = cmd.status().context("Failed to execute initramfs-gen")?;

        if !status.success() {
            anyhow::bail!("initramfs-gen failed with exit code: {:?}", status.code());
        }

        info!("Initramfs generated successfully: {}", self.config.output.display());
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

        info!("Copied initramfs to ISO: {}", iso_initramfs.display());
        Ok(iso_initramfs)
    }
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

/// Get kernel version from rootfs
pub fn get_kernel_version(rootfs: &Path) -> Result<String> {
    let modules_dir = rootfs.join("lib/modules");
    if let Ok(entries) = std::fs::read_dir(&modules_dir) {
        for entry in entries.flatten() {
            if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                return Ok(entry.file_name().to_string_lossy().to_string());
            }
        }
    }
    anyhow::bail!("No kernel version found in rootfs");
}