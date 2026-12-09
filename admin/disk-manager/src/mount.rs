use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MountInfo {
    pub device: String,
    pub mountpoint: String,
    pub fstype: String,
    pub options: String,
    pub dump: u32,
    pub pass: u32,
}

pub struct MountManager;

impl MountManager {
    pub fn new() -> Self {
        Self
    }

    pub fn mount(&self, device: &str, mountpoint: &str, fstype: Option<&str>, options: &[String]) -> Result<()> {
        // Create mountpoint if it doesn't exist
        std::fs::create_dir_all(mountpoint)
            .context("Failed to create mountpoint")?;

        let mut args = vec!["mount"];
        
        if let Some(fs) = fstype {
            args.extend(["-t", fs]);
        }
        
        if !options.is_empty() {
            args.extend(["-o", &options.join(",")]);
        }
        
        args.extend([device, mountpoint]);

        let output = Command::new(args[0])
            .args(&args[1..])
            .output()
            .context("Failed to run mount")?;

        if !output.status.success() {
            anyhow::bail!("mount failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn unmount(&self, mountpoint: &str, force: bool) -> Result<()> {
        let mut args = vec!["umount"];
        
        if force {
            args.push("-f");
        }
        
        args.push(mountpoint);

        let output = Command::new(args[0])
            .args(&args[1..])
            .output()
            .context("Failed to run umount")?;

        if !output.status.success() {
            anyhow::bail!("umount failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn list_mounts(&self) -> Result<Vec<MountInfo>> {
        let output = Command::new("findmnt")
            .args(["-J", "-o", "TARGET,SOURCE,FSTYPE,OPTIONS"])
            .output()
            .context("Failed to run findmnt")?;

        if !output.status.success() {
            anyhow::bail!("findmnt failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let json: serde_json::Value = serde_json::from_str(&stdout)?;
        
        let mut mounts = Vec::new();
        
        if let Some(filesystems) = json["filesystems"].as_array() {
            for fs in filesystems {
                mounts.push(MountInfo {
                    device: fs["source"].as_str().unwrap_or("").to_string(),
                    mountpoint: fs["target"].as_str().unwrap_or("").to_string(),
                    fstype: fs["fstype"].as_str().unwrap_or("").to_string(),
                    options: fs["options"].as_str().unwrap_or("").to_string(),
                    dump: 0,
                    pass: 0,
                });
            }
        }

        Ok(mounts)
    }

    pub fn get_mount_info(&self, mountpoint: &str) -> Result<MountInfo> {
        let mounts = self.list_mounts()?;
        mounts.into_iter()
            .find(|m| m.mountpoint == mountpoint)
            .context(format!("Mountpoint '{}' not found", mountpoint))
    }

    pub fn bind_mount(&self, source: &str, target: &str) -> Result<()> {
        std::fs::create_dir_all(target)
            .context("Failed to create target directory")?;

        let output = Command::new("mount")
            .args(["--bind", source, target])
            .output()
            .context("Failed to run mount --bind")?;

        if !output.status.success() {
            anyhow::bail!("bind mount failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn move_mount(&self, source: &str, target: &str) -> Result<()> {
        let output = Command::new("mount")
            .args(["--move", source, target])
            .output()
            .context("Failed to run mount --move")?;

        if !output.status.success() {
            anyhow::bail!("move mount failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn get_fstab_entries(&self) -> Result<Vec<MountInfo>> {
        let content = std::fs::read_to_string("/etc/fstab")?;
        let mut entries = Vec::new();
        
        for line in content.lines() {
            let line = line.trim();
            if line.starts_with('#') || line.is_empty() {
                continue;
            }
            
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 6 {
                entries.push(MountInfo {
                    device: parts[0].to_string(),
                    mountpoint: parts[1].to_string(),
                    fstype: parts[2].to_string(),
                    options: parts[3].to_string(),
                    dump: parts[4].parse().unwrap_or(0),
                    pass: parts[5].parse().unwrap_or(0),
                });
            }
        }
        
        Ok(entries)
    }

    pub fn add_fstab_entry(&self, entry: &MountInfo) -> Result<()> {
        let line = format!("{} {} {} {} {} {}", 
            entry.device, entry.mountpoint, entry.fstype, entry.options, entry.dump, entry.pass);
        
        let mut content = std::fs::read_to_string("/etc/fstab").unwrap_or_default();
        content.push_str(&format!("\n{}\n", line));
        
        std::fs::write("/etc/fstab", content)
            .context("Failed to write /etc/fstab")?;
        
        Ok(())
    }

    pub fn remove_fstab_entry(&self, mountpoint: &str) -> Result<()> {
        let content = std::fs::read_to_string("/etc/fstab")?;
        let lines: Vec<&str> = content.lines()
            .filter(|l| {
                let parts: Vec<&str> = l.split_whitespace().collect();
                parts.len() < 2 || parts[1] != mountpoint
            })
            .collect();
        
        std::fs::write("/etc/fstab", lines.join("\n"))
            .context("Failed to write /etc/fstab")?;
        
        Ok(())
    }
}

impl fmt::Display for MountInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:<30} {:<20} {:<10} {}", self.device, self.mountpoint, self.fstype, self.options)
    }
}

impl MountInfo {
    pub fn detailed(&self) -> String {
        format!("Mount: {}\n  Device:     {}\n  Mountpoint: {}\n  Type:       {}\n  Options:    {}\n  Dump:       {}\n  Pass:       {}", 
            self.mountpoint, self.device, self.mountpoint, self.fstype, self.options, self.dump, self.pass)
    }
}

use std::fmt;