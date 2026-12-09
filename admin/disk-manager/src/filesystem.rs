use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilesystemInfo {
    pub device: String,
    pub fs_type: String,
    pub label: String,
    pub uuid: String,
    pub size: u64,
    pub used: u64,
    pub available: u64,
    pub mountpoint: String,
    pub options: String,
}

pub struct FilesystemManager;

impl FilesystemManager {
    pub fn new() -> Self {
        Self
    }

    pub fn create_filesystem(&self, device: &str, fs_type: &str, label: Option<&str>, force: bool) -> Result<()> {
        let mut args = Vec::new();
        
        match fs_type {
            "ext4" | "ext3" | "ext2" => {
                args.push(format!("mkfs.{}", fs_type));
                if force { args.push("-F".to_string()); }
                if let Some(l) = label { args.extend(["-L", l].map(String::from)); }
                args.push(device.to_string());
            }
            "xfs" => {
                args.push("mkfs.xfs".to_string());
                if force { args.push("-f".to_string()); }
                if let Some(l) = label { args.extend(["-L", l].map(String::from)); }
                args.push(device.to_string());
            }
            "btrfs" => {
                args.push("mkfs.btrfs".to_string());
                if force { args.push("-f".to_string()); }
                if let Some(l) = label { args.extend(["-L", l].map(String::from)); }
                args.push(device.to_string());
            }
            "vfat" | "fat32" | "fat16" => {
                args.push("mkfs.vfat".to_string());
                if let Some(l) = label { args.extend(["-n", l].map(String::from)); }
                args.push(device.to_string());
            }
            "ntfs" => {
                args.push("mkfs.ntfs".to_string());
                if force { args.push("-f".to_string()); }
                if let Some(l) = label { args.extend(["-L", l].map(String::from)); }
                args.push(device.to_string());
            }
            _ => anyhow::bail!("Unsupported filesystem type: {}", fs_type),
        }

        let output = Command::new(&args[0])
            .args(&args[1..])
            .output()
            .context("Failed to create filesystem")?;

        if !output.status.success() {
            anyhow::bail!("mkfs failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn check_filesystem(&self, device: &str, fs_type: Option<&str>) -> Result<()> {
        let fs_type = fs_type.unwrap_or("");
        let mut args = vec!["fsck"];
        
        if !fs_type.is_empty() {
            args.extend(["-t", fs_type]);
        }
        
        args.extend(["-y", device]);

        let output = Command::new(args[0])
            .args(&args[1..])
            .output()
            .context("Failed to run fsck")?;

        if !output.status.success() {
            anyhow::bail!("fsck failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn resize_filesystem(&self, device: &str, size: Option<&str>) -> Result<()> {
        // First detect filesystem type
        let fs_info = self.get_filesystem_info(device)?;
        
        match fs_info.fs_type.as_str() {
            "ext4" | "ext3" | "ext2" => {
                let mut args = vec!["resize2fs", device];
                if let Some(s) = size {
                    args.push(s);
                }
                let output = Command::new(args[0])
                    .args(&args[1..])
                    .output()
                    .context("Failed to run resize2fs")?;
                if !output.status.success() {
                    anyhow::bail!("resize2fs failed: {}", String::from_utf8_lossy(&output.stderr));
                }
            }
            "xfs" => {
                // XFS can only be grown, not shrunk
                let output = Command::new("xfs_growfs")
                    .arg(device)
                    .output()
                    .context("Failed to run xfs_growfs")?;
                if !output.status.success() {
                    anyhow::bail!("xfs_growfs failed: {}", String::from_utf8_lossy(&output.stderr));
                }
            }
            "btrfs" => {
                let mut args = vec!["btrfs", "filesystem", "resize"];
                if let Some(s) = size {
                    args.push(s);
                } else {
                    args.push("max");
                }
                args.push(device);
                let output = Command::new(args[0])
                    .args(&args[1..])
                    .output()
                    .context("Failed to run btrfs resize")?;
                if !output.status.success() {
                    anyhow::bail!("btrfs resize failed: {}", String::from_utf8_lossy(&output.stderr));
                }
            }
            _ => anyhow::bail!("Resize not supported for filesystem: {}", fs_info.fs_type),
        }
        Ok(())
    }

    pub fn label_filesystem(&self, device: &str, label: &str) -> Result<()> {
        let fs_info = self.get_filesystem_info(device)?;
        
        match fs_info.fs_type.as_str() {
            "ext4" | "ext3" | "ext2" => {
                let output = Command::new("e2label")
                    .args([device, label])
                    .output()
                    .context("Failed to run e2label")?;
                if !output.status.success() {
                    anyhow::bail!("e2label failed: {}", String::from_utf8_lossy(&output.stderr));
                }
            }
            "xfs" => {
                let output = Command::new("xfs_admin")
                    .args(["-L", label, device])
                    .output()
                    .context("Failed to run xfs_admin")?;
                if !output.status.success() {
                    anyhow::bail!("xfs_admin failed: {}", String::from_utf8_lossy(&output.stderr));
                }
            }
            "btrfs" => {
                let output = Command::new("btrfs")
                    .args(["filesystem", "label", device, label])
                    .output()
                    .context("Failed to run btrfs label")?;
                if !output.status.success() {
                    anyhow::bail!("btrfs label failed: {}", String::from_utf8_lossy(&output.stderr));
                }
            }
            "vfat" | "fat32" | "fat16" => {
                let output = Command::new("fatlabel")
                    .args([device, label])
                    .output()
                    .context("Failed to run fatlabel")?;
                if !output.status.success() {
                    anyhow::bail!("fatlabel failed: {}", String::from_utf8_lossy(&output.stderr));
                }
            }
            "ntfs" => {
                let output = Command::new("ntfslabel")
                    .args([device, label])
                    .output()
                    .context("Failed to run ntfslabel")?;
                if !output.status.success() {
                    anyhow::bail!("ntfslabel failed: {}", String::from_utf8_lossy(&output.stderr));
                }
            }
            _ => anyhow::bail!("Label not supported for filesystem: {}", fs_info.fs_type),
        }
        Ok(())
    }

    pub fn get_filesystem_info(&self, device: &str) -> Result<FilesystemInfo> {
        // Use blkid to get UUID, label, type
        let output = Command::new("blkid")
            .args(["-p", "-o", "export", device])
            .output()
            .context("Failed to run blkid")?;

        let mut fs_type = String::new();
        let mut label = String::new();
        let mut uuid = String::new();

        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            for line in stdout.lines() {
                if line.starts_with("TYPE=") {
                    fs_type = line[5..].to_string();
                } else if line.starts_with("LABEL=") {
                    label = line[6..].to_string();
                } else if line.starts_with("UUID=") {
                    uuid = line[5..].to_string();
                }
            }
        }

        // Use df to get size/usage
        let (size, used, available, mountpoint, options) = self.get_df_info(device).unwrap_or((0, 0, 0, String::new(), String::new()));

        Ok(FilesystemInfo {
            device: device.to_string(),
            fs_type,
            label,
            uuid,
            size,
            used,
            available,
            mountpoint,
            options,
        })
    }

    fn get_df_info(&self, device: &str) -> Option<(u64, u64, u64, String, String)> {
        let output = Command::new("df")
            .args(["-B1", "--output=source,size,used,avail,target,fstype", device])
            .output()
            .ok()?;

        if !output.status.success() {
            return None;
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let lines: Vec<&str> = stdout.lines().collect();
        if lines.len() >= 2 {
            let parts: Vec<&str> = lines[1].split_whitespace().collect();
            if parts.len() >= 6 {
                let size = parts[1].parse().unwrap_or(0);
                let used = parts[2].parse().unwrap_or(0);
                let available = parts[3].parse().unwrap_or(0);
                let mountpoint = parts[4].to_string();
                let fs_type = parts[5].to_string();
                return Some((size, used, available, mountpoint, fs_type));
            }
        }
        None
    }
}

impl fmt::Display for FilesystemInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:<20} {:<8} {:<10} {:<10} {:<10} {:<8} {}", 
            self.device, self.fs_type, 
            format_bytes(self.size), format_bytes(self.used), format_bytes(self.available),
            if self.size > 0 { format!("{:.0}%", (self.used as f64 / self.size as f64) * 100.0) } else { "0%".to_string() },
            self.mountpoint
        )
    }
}

fn format_bytes(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "K", "M", "G", "T", "P"];
    let mut size = bytes as f64;
    let mut unit = 0;
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{:.0}{}", size, UNITS[unit])
    } else {
        format!("{:.1}{}", size, UNITS[unit])
    }
}

use std::fmt;