use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartitionLayout {
    pub partitions: Vec<PartitionSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartitionSpec {
    pub name: String,
    pub size: String,
    pub fs_type: String,
    pub mountpoint: String,
    pub flags: Vec<String>,
    pub encrypted: bool,
}

pub struct PartitionManager;

impl PartitionManager {
    pub fn new() -> Self {
        Self
    }

    pub fn list_disks(&self) -> Result<Vec<String>> {
        let output = Command::new("lsblk")
            .args(["-d", "-n", "-o", "NAME,SIZE,TYPE"])
            .output()
            .context("Failed to run lsblk")?;

        if !output.status.success() {
            anyhow::bail!("lsblk failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut disks = Vec::new();

        for line in stdout.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2 && parts[2] == "disk" {
                disks.push(format!("/dev/{}", parts[0]));
            }
        }

        Ok(disks)
    }

    pub fn get_disk_info(&self, disk: &str) -> Result<String> {
        let output = Command::new("lsblk")
            .args(["-o", "NAME,SIZE,TYPE,FSTYPE,MOUNTPOINT,MODEL", disk])
            .output()
            .context("Failed to run lsblk")?;

        if !output.status.success() {
            anyhow::bail!("lsblk failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }

    pub fn create_layout(&self, disk: &str, layout: &str, dry_run: bool) -> Result<()> {
        // Parse layout (could be a file path or predefined layout name)
        let layout_spec = self.parse_layout(layout)?;
        
        // Wipe existing partition table
        if !dry_run {
            let output = Command::new("wipefs")
                .args(["-a", disk])
                .output()
                .context("Failed to run wipefs")?;
            
            if !output.status.success() {
                anyhow::bail!("wipefs failed: {}", String::from_utf8_lossy(&output.stderr));
            }
        }

        // Create new GPT partition table
        if !dry_run {
            let output = Command::new("parted")
                .args([disk, "mklabel", "gpt"])
                .output()
                .context("Failed to run parted mklabel")?;
            
            if !output.status.success() {
                anyhow::bail!("parted mklabel failed: {}", String::from_utf8_lossy(&output.stderr));
            }
        }

        // Create partitions
        let mut start = "1MiB".to_string();
        for (i, part) in layout_spec.partitions.iter().enumerate() {
            let end = if i == layout_spec.partitions.len() - 1 {
                "100%".to_string()
            } else {
                format!("+{}", part.size)
            };

            let part_type = if part.flags.contains(&"boot".to_string()) || part.mountpoint == "/boot" || part.mountpoint == "/boot/efi" {
                "primary"
            } else {
                "primary"
            };

            if !dry_run {
                let output = Command::new("parted")
                    .args([disk, "mkpart", part_type, part.fs_type.as_str(), &start, &end])
                    .output()
                    .context("Failed to run parted mkpart")?;
                
                if !output.status.success() {
                    anyhow::bail!("parted mkpart failed: {}", String::from_utf8_lossy(&output.stderr));
                }
            }

            // Set flags
            for flag in &part.flags {
                if !dry_run {
                    let output = Command::new("parted")
                        .args([disk, "set", &format!("{}", i + 1), flag, "on"])
                        .output()
                        .context("Failed to run parted set")?;
                    
                    if !output.status.success() {
                        anyhow::bail!("parted set failed: {}", String::from_utf8_lossy(&output.stderr));
                    }
                }
            }

            start = end;
        }

        Ok(())
    }

    fn parse_layout(&self, layout: &str) -> Result<PartitionLayout> {
        // Try to load from file first
        let path = std::path::Path::new(layout);
        if path.exists() {
            let content = std::fs::read_to_string(path)?;
            let layout_spec: PartitionLayout = toml::from_str(&content)?;
            return Ok(layout_spec);
        }

        // Predefined layouts
        match layout {
            "default" | "auto" => Ok(PartitionLayout {
                partitions: vec![
                    PartitionSpec {
                        name: "boot".to_string(),
                        size: "512MiB".to_string(),
                        fs_type: "fat32".to_string(),
                        mountpoint: "/boot/efi".to_string(),
                        flags: vec!["boot".to_string(), "esp".to_string()],
                        encrypted: false,
                    },
                    PartitionSpec {
                        name: "root".to_string(),
                        size: "100%".to_string(),
                        fs_type: "ext4".to_string(),
                        mountpoint: "/".to_string(),
                        flags: vec![],
                        encrypted: false,
                    },
                ],
            }),
            "lvm" => Ok(PartitionLayout {
                partitions: vec![
                    PartitionSpec {
                        name: "boot".to_string(),
                        size: "512MiB".to_string(),
                        fs_type: "fat32".to_string(),
                        mountpoint: "/boot/efi".to_string(),
                        flags: vec!["boot".to_string(), "esp".to_string()],
                        encrypted: false,
                    },
                    PartitionSpec {
                        name: "lvm".to_string(),
                        size: "100%".to_string(),
                        fs_type: "lvm".to_string(),
                        mountpoint: "".to_string(),
                        flags: vec!["lvm".to_string()],
                        encrypted: false,
                    },
                ],
            }),
            "encrypted" => Ok(PartitionLayout {
                partitions: vec![
                    PartitionSpec {
                        name: "boot".to_string(),
                        size: "512MiB".to_string(),
                        fs_type: "fat32".to_string(),
                        mountpoint: "/boot/efi".to_string(),
                        flags: vec!["boot".to_string(), "esp".to_string()],
                        encrypted: false,
                    },
                    PartitionSpec {
                        name: "root".to_string(),
                        size: "100%".to_string(),
                        fs_type: "ext4".to_string(),
                        mountpoint: "/".to_string(),
                        flags: vec![],
                        encrypted: true,
                    },
                ],
            }),
            _ => anyhow::bail!("Unknown layout: {}", layout),
        }
    }

    pub fn format_partitions(&self, disk: &str, layout: &str, dry_run: bool) -> Result<()> {
        let layout_spec = self.parse_layout(layout)?;
        
        for (i, part) in layout_spec.partitions.iter().enumerate() {
            if part.mountpoint.is_empty() {
                continue; // Skip LVM partitions
            }

            let partition = format!("{}{}", disk, i + 1);
            
            if !dry_run {
                let output = match part.fs_type.as_str() {
                    "ext4" | "ext3" | "ext2" => Command::new(format!("mkfs.{}", part.fs_type))
                        .args(["-F", &partition])
                        .output(),
                    "fat32" | "vfat" => Command::new("mkfs.vfat")
                        .args(["-F", "32", &partition])
                        .output(),
                    "xfs" => Command::new("mkfs.xfs")
                        .args(["-f", &partition])
                        .output(),
                    "btrfs" => Command::new("mkfs.btrfs")
                        .args(["-f", &partition])
                        .output(),
                    _ => anyhow::bail!("Unsupported filesystem: {}", part.fs_type),
                }.context("Failed to run mkfs")?;

                if !output.status.success() {
                    anyhow::bail!("mkfs failed: {}", String::from_utf8_lossy(&output.stderr));
                }
            }
        }

        Ok(())
    }

    pub fn mount_partitions(&self, disk: &str, layout: &str, dry_run: bool) -> Result<()> {
        let layout_spec = self.parse_layout(layout)?;
        
        // Mount root first
        let root_part = layout_spec.partitions.iter().find(|p| p.mountpoint == "/");
        if let Some(part) = root_part {
            let idx = layout_spec.partitions.iter().position(|p| p.mountpoint == "/").unwrap();
            let partition = format!("{}{}", disk, idx + 1);
            let mountpoint = "/mnt";
            
            if !dry_run {
                std::fs::create_dir_all(mountpoint)?;
                let output = Command::new("mount")
                    .args([&partition, mountpoint])
                    .output()
                    .context("Failed to mount root")?;
                
                if !output.status.success() {
                    anyhow::bail!("mount failed: {}", String::from_utf8_lossy(&output.stderr));
                }
            }
        }

        // Mount other partitions
        for (i, part) in layout_spec.partitions.iter().enumerate() {
            if part.mountpoint.is_empty() || part.mountpoint == "/" {
                continue;
            }

            let partition = format!("{}{}", disk, i + 1);
            let mountpoint = format!("/mnt{}", part.mountpoint);
            
            if !dry_run {
                std::fs::create_dir_all(&mountpoint)?;
                let output = Command::new("mount")
                    .args([&partition, &mountpoint])
                    .output()
                    .context("Failed to mount partition")?;
                
                if !output.status.success() {
                    anyhow::bail!("mount failed: {}", String::from_utf8_lossy(&output.stderr));
                }
            }
        }

        Ok(())
    }

    pub fn wipe_disk(&self, disk: &str, dry_run: bool) -> Result<()> {
        if !dry_run {
            let output = Command::new("wipefs")
                .args(["-a", disk])
                .output()
                .context("Failed to run wipefs")?;
            
            if !output.status.success() {
                anyhow::bail!("wipefs failed: {}", String::from_utf8_lossy(&output.stderr));
            }

            // Also zero first few MB
            let output = Command::new("dd")
                .args(["if=/dev/zero", &format!("of={}", disk), "bs=1M", "count=10"])
                .output()
                .context("Failed to run dd")?;
            
            if !output.status.success() {
                anyhow::bail!("dd failed: {}", String::from_utf8_lossy(&output.stderr));
            }
        }
        
        Ok(())
    }
}