//! Filesystem operations for the installer

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use anyhow::{Context, Result};
use tracing::{debug, info, warn};
use uuid::Uuid;

use crate::config::*;
use crate::error::*;

/// Filesystem manager
pub struct FilesystemManager {
    dry_run: bool,
    mounted: HashMap<PathBuf, MountInfo>,
}

#[derive(Debug, Clone)]
struct MountInfo {
    device: String,
    fstype: String,
    options: Vec<String>,
}

impl FilesystemManager {
    pub fn new(dry_run: bool) -> Self {
        Self {
            dry_run,
            mounted: HashMap::new(),
        }
    }

    /// Create filesystem on device
    pub fn create_filesystem(&self, device: &str, fs_type: FilesystemType, label: Option<&str>, options: &[String]) -> Result<()> {
        info!("Creating {:?} filesystem on {}", fs_type, device);
        
        if self.dry_run {
            info!("DRY RUN: Would create {:?} on {}", fs_type, device);
            return Ok(());
        }

        let mut args = vec![device];
        
        match fs_type {
            FilesystemType::Ext4 => {
                args.insert(0, "-F"); // Force
                if let Some(l) = label {
                    args.extend(["-L", l]);
                }
                args.extend(options);
                self.run_command("mkfs.ext4", &args)?;
            }
            FilesystemType::Btrfs => {
                args.insert(0, "-f"); // Force
                if let Some(l) = label {
                    args.extend(["-L", l]);
                }
                args.extend(options);
                self.run_command("mkfs.btrfs", &args)?;
            }
            FilesystemType::Xfs => {
                args.insert(0, "-f"); // Force
                if let Some(l) = label {
                    args.extend(["-L", l]);
                }
                args.extend(options);
                self.run_command("mkfs.xfs", &args)?;
            }
            FilesystemType::F2fs => {
                args.insert(0, "-f"); // Force
                if let Some(l) = label {
                    args.extend(["-l", l]);
                }
                args.extend(options);
                self.run_command("mkfs.f2fs", &args)?;
            }
            FilesystemType::Fat32 | FilesystemType::Vfat => {
                if let Some(l) = label {
                    args.extend(["-n", l]);
                }
                args.extend(options);
                self.run_command("mkfs.vfat", &args)?;
            }
            FilesystemType::Swap => {
                if let Some(l) = label {
                    args.extend(["-L", l]);
                }
                args.extend(options);
                self.run_command("mkswap", &args)?;
            }
            FilesystemType::Zfs => {
                return Err(InstallError::Filesystem(FilesystemError::Unsupported {
                    fs: "zfs".to_string(),
                }).into());
            }
        }

        // Verify filesystem
        self.verify_filesystem(device, fs_type)?;

        Ok(())
    }

    /// Verify filesystem was created correctly
    fn verify_filesystem(&self, device: &str, fs_type: FilesystemType) -> Result<()> {
        let cmd = match fs_type {
            FilesystemType::Ext4 => "e2fsck",
            FilesystemType::Btrfs => "btrfsck",
            FilesystemType::Xfs => "xfs_repair",
            FilesystemType::F2fs => "fsck.f2fs",
            FilesystemType::Fat32 | FilesystemType::Vfat => "fsck.vfat",
            FilesystemType::Swap => return Ok(()), // swap doesn't need check
            FilesystemType::Zfs => return Ok(()),
        };

        // Dry run check
        self.run_command(cmd, &["-n", device])?;
        Ok(())
    }

    /// Mount filesystem
    pub fn mount(&mut self, device: &str, mountpoint: &Path, fstype: FilesystemType, options: &[String]) -> Result<()> {
        info!("Mounting {} at {}", device, mountpoint.display());
        
        if self.dry_run {
            info!("DRY RUN: Would mount {} at {}", device, mountpoint.display());
            return Ok(());
        }

        // Create mountpoint
        std::fs::create_dir_all(mountpoint)?;

        let mut args = Vec::new();
        let fstype_str = match fstype {
            FilesystemType::Ext4 => "ext4",
            FilesystemType::Btrfs => "btrfs",
            FilesystemType::Xfs => "xfs",
            FilesystemType::F2fs => "f2fs",
            FilesystemType::Fat32 | FilesystemType::Vfat => "vfat",
            FilesystemType::Swap => "swap",
            FilesystemType::Zfs => "zfs",
        };
        
        args.push("-t".to_string());
        args.push(fstype_str.to_string());

        if !options.is_empty() {
            args.push("-o".to_string());
            args.push(options.join(","));
        }

        args.push(device.to_string());
        args.push(mountpoint.to_string_lossy().to_string());

        self.run_command("mount", &args)?;

        // Track mount
        self.mounted.insert(
            mountpoint.to_path_buf(),
            MountInfo {
                device: device.to_string(),
                fstype: fstype_str.to_string(),
                options: options.to_vec(),
            }
        );

        Ok(())
    }

    /// Unmount filesystem
    pub fn unmount(&mut self, mountpoint: &Path) -> Result<()> {
        info!("Unmounting {}", mountpoint.display());
        
        if self.dry_run {
            info!("DRY RUN: Would unmount {}", mountpoint.display());
            self.mounted.remove(mountpoint);
            return Ok(());
        }

        // Unmount with lazy option if busy
        let result = self.run_command("umount", &[mountpoint.to_string_lossy().as_ref()]);
        if result.is_err() {
            warn!("Normal unmount failed, trying lazy unmount");
            self.run_command("umount", &["-l", mountpoint.to_string_lossy().as_ref()])?;
        }

        self.mounted.remove(mountpoint);
        Ok(())
    }

    /// Unmount all tracked filesystems in reverse order
    pub fn unmount_all(&mut self) -> Result<()> {
        let mut mountpoints: Vec<PathBuf> = self.mounted.keys().cloned().collect();
        // Sort by depth (deepest first)
        mountpoints.sort_by_key(|p| -(p.components().count() as i32));
        
        for mp in mountpoints {
            if let Err(e) = self.unmount(&mp) {
                warn!("Failed to unmount {}: {}", mp.display(), e);
            }
        }
        Ok(())
    }

    /// Create Btrfs subvolume
    pub fn create_btrfs_subvolume(&self, parent: &Path, name: &str) -> Result<()> {
        info!("Creating Btrfs subvolume {}/{}", parent.display(), name);
        
        if self.dry_run {
            return Ok(());
        }

        self.run_command("btrfs", &["subvolume", "create", &parent.join(name).to_string_lossy()])?;
        Ok(())
    }

    /// Create Btrfs snapshot
    pub fn create_btrfs_snapshot(&self, source: &Path, dest: &Path, readonly: bool) -> Result<()> {
        info!("Creating Btrfs snapshot {} -> {} (readonly: {})", source.display(), dest.display(), readonly);
        
        if self.dry_run {
            return Ok(());
        }

        let mut args = vec!["subvolume", "snapshot"];
        if readonly {
            args.push("-r");
        }
        args.push(&source.to_string_lossy());
        args.push(&dest.to_string_lossy());

        self.run_command("btrfs", &args)?;
        Ok(())
    }

    /// List Btrfs subvolumes
    pub fn list_btrfs_subvolumes(&self, mountpoint: &Path) -> Result<Vec<BtrfsSubvolumeInfo>> {
        let output = self.run_command("btrfs", &["subvolume", "list", "-p", mountpoint.to_string_lossy().as_ref()])?;
        
        let mut subvols = Vec::new();
        for line in output.stdout.lines().skip(1) { // Skip header
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 9 {
                subvols.push(BtrfsSubvolumeInfo {
                    id: parts[1].parse()?,
                    gen: parts[3].parse()?,
                    top_level: parts[5].parse()?,
                    path: parts[8].to_string(),
                });
            }
        }
        Ok(subvols)
    }

    /// Setup Btrfs subvolumes for installation
    pub fn setup_btrfs_subvolumes(&self, config: &BtrfsSubvolumeConfig, root_mount: &Path) -> Result<()> {
        if !config.create_default {
            return Ok(());
        }

        // Create default subvolumes
        let default_subvols = vec![
            ("@", "/"),
            ("@home", "/home"),
            ("@snapshots", "/.snapshots"),
            ("@var_log", "/var/log"),
            ("@var_cache", "/var/cache"),
            ("@var_tmp", "/var/tmp"),
            ("@srv", "/srv"),
            ("@opt", "/opt"),
            ("@tmp", "/tmp"),
        ];

        for (name, _mount) in default_subvols {
            self.create_btrfs_subvolume(root_mount, name)?;
        }

        // Create custom subvolumes
        for subvol in &config.subvolumes {
            self.create_btrfs_subvolume(root_mount, &subvol.name)?;
        }

        // Set default subvolume to @
        self.run_command("btrfs", &["subvolume", "set-default", &root_mount.join("@").to_string_lossy()])?;

        Ok(())
    }

    /// Create ZFS pool and datasets
    pub fn create_zfs_pool(&self, config: &ZfsConfig, devices: &[String]) -> Result<()> {
        info!("Creating ZFS pool {}", config.pool_name);
        
        if self.dry_run {
            return Ok(());
        }

        let mut args = vec![
            "create".to_string(),
            "-f".to_string(), // Force
            "-o".to_string(),
            format!("ashift=12"),
            "-O".to_string(),
            format!("compression={}", config.compression.to_string().to_lowercase()),
            "-O".to_string(),
            format!("atime={}", if config.atime { "on" } else { "off" }),
            "-O".to_string(),
            format!("dedup={}", if config.dedup { "on" } else { "off" }),
        ];

        if let Some(rs) = config.recordsize {
            args.push("-O".to_string());
            args.push(format!("recordsize={}", rs));
        }

        args.push(config.pool_name.clone());
        args.extend(devices.iter().cloned());

        self.run_command("zpool", &args)?;

        // Create datasets
        for dataset in &config.dataset_config {
            self.create_zfs_dataset(&config.pool_name, dataset)?;
        }

        Ok(())
    }

    fn create_zfs_dataset(&self, pool: &str, dataset: &ZfsDataset) -> Result<()> {
        let mut args = vec!["create".to_string()];
        
        for (key, value) in &dataset.options {
            args.push("-o".to_string());
            args.push(format!("{}={}", key, value));
        }

        if let Some(mp) = &dataset.mountpoint {
            args.push("-o".to_string());
            args.push(format!("mountpoint={}", mp));
        }

        args.push(format!("{}/{}", pool, dataset.name));
        self.run_command("zfs", &args)?;

        Ok(())
    }

    /// Enable swap
    pub fn enable_swap(&self, device: &str) -> Result<()> {
        info!("Enabling swap on {}", device);
        
        if self.dry_run {
            return Ok(());
        }

        self.run_command("swapon", &[device])?;
        Ok(())
    }

    /// Disable swap
    pub fn disable_swap(&self, device: &str) -> Result<()> {
        info!("Disabling swap on {}", device);
        
        if self.dry_run {
            return Ok(());
        }

        self.run_command("swapoff", &[device])?;
        Ok(())
    }

    /// Get filesystem UUID
    pub fn get_uuid(&self, device: &str) -> Result<String> {
        let output = self.run_command("blkid", &["-s", "UUID", "-o", "value", device])?;
        Ok(output.stdout.trim().to_string())
    }

    /// Get filesystem label
    pub fn get_label(&self, device: &str) -> Result<String> {
        let output = self.run_command("blkid", &["-s", "LABEL", "-o", "value", device])?;
        Ok(output.stdout.trim().to_string())
    }

    /// Set filesystem label
    pub fn set_label(&self, device: &str, label: &str, fstype: FilesystemType) -> Result<()> {
        let cmd = match fstype {
            FilesystemType::Ext4 => "e2label",
            FilesystemType::Btrfs => "btrfs",
            FilesystemType::Xfs => "xfs_admin",
            FilesystemType::F2fs => "fsck.f2fs",
            FilesystemType::Fat32 | FilesystemType::Vfat => "fatlabel",
            FilesystemType::Swap => "swaplabel",
            FilesystemType::Zfs => return Ok(()), // ZFS uses dataset names
        };

        let args = match fstype {
            FilesystemType::Btrfs => vec!["filesystem", "label", device, label],
            FilesystemType::Xfs => vec!["-L", label, device],
            FilesystemType::F2fs => vec!["-L", label, device],
            FilesystemType::Swap => vec!["-L", label, device],
            _ => vec![device, label],
        };

        self.run_command(cmd, &args)?;
        Ok(())
    }

    /// Resize filesystem
    pub fn resize(&self, device: &str, fstype: FilesystemType, size: Option<u64>) -> Result<()> {
        info!("Resizing {:?} filesystem on {}", fstype, device);
        
        if self.dry_run {
            return Ok(());
        }

        match fstype {
            FilesystemType::Ext4 => {
                let args = if let Some(s) = size {
                    vec![device, &format!("{}", s)]
                } else {
                    vec![device]
                };
                self.run_command("resize2fs", &args)?;
            }
            FilesystemType::Btrfs => {
                let args = if let Some(s) = size {
                    vec!["filesystem", "resize", &format!("{}", s), device]
                } else {
                    vec!["filesystem", "resize", "max", device]
                };
                self.run_command("btrfs", &args)?;
            }
            FilesystemType::Xfs => {
                // XFS growfs needs mountpoint
                self.run_command("xfs_growfs", &[device])?;
            }
            FilesystemType::F2fs => {
                self.run_command("resize.f2fs", &[device])?;
            }
            FilesystemType::Fat32 | FilesystemType::Vfat => {
                // FAT32 resize not commonly supported
                return Err(InstallError::Filesystem(FilesystemError::ResizeFailed {
                    device: device.to_string(),
                    reason: "FAT32 resize not supported".to_string(),
                }).into());
            }
            FilesystemType::Swap => {
                // Swap resize requires recreate
                return Err(InstallError::Filesystem(FilesystemError::ResizeFailed {
                    device: device.to_string(),
                    reason: "Swap resize not supported, recreate instead".to_string(),
                }).into());
            }
            FilesystemType::Zfs => {
                // ZFS auto-expands
            }
        }

        Ok(())
    }

    /// Run command with dry-run support
    fn run_command(&self, program: &str, args: &[&str]) -> Result<CommandOutput> {
        debug!("Running: {} {}", program, args.join(" "));
        
        if self.dry_run {
            info!("DRY RUN: {} {}", program, args.join(" "));
            return Ok(CommandOutput::default());
        }

        let mut cmd = Command::new(program);
        cmd.args(args);
        
        let output = cmd.output()
            .with_context(|| format!("Failed to execute {}", program))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(InstallError::Exec(ExecError::Failed {
                command: format!("{} {}", program, args.join(" ")),
                code: output.status.code().unwrap_or(-1),
            }).into());
        }

        Ok(CommandOutput {
            stdout: String::from_utf8_lossy(&output.stdout).to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).to_string(),
            status: output.status.code().unwrap_or(0),
        })
    }
}

/// Btrfs subvolume info
#[derive(Debug, Clone)]
pub struct BtrfsSubvolumeInfo {
    pub id: u64,
    pub gen: u64,
    pub top_level: u64,
    pub path: String,
}

/// Command output
#[derive(Debug, Default)]
pub struct CommandOutput {
    pub stdout: String,
    pub stderr: String,
    pub status: i32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fstype_strings() {
        assert_eq!(format!("{:?}", FilesystemType::Ext4), "Ext4");
        assert_eq!(format!("{:?}", FilesystemType::Btrfs), "Btrfs");
    }
}