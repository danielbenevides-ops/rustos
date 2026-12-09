use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskInfo {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub sector_size: u32,
    pub model: String,
    pub vendor: String,
    pub serial: String,
    pub removable: bool,
    pub rotational: bool,
    pub partitions: Vec<PartitionInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartitionInfo {
    pub number: u32,
    pub start: u64,
    pub end: u64,
    pub size: u64,
    pub fs_type: String,
    pub label: String,
    pub flags: Vec<String>,
    pub path: String,
}

pub struct PartitionManager;

impl PartitionManager {
    pub fn new() -> Self {
        Self
    }

    pub fn list_disks(&self) -> Result<Vec<DiskInfo>> {
        let output = Command::new("lsblk")
            .args(["-J", "-o", "NAME,SIZE,TYPE,MODEL,VENDOR,SERIAL,ROTA,RM,SECTORSIZE,FSTYPE,LABEL,MOUNTPOINT,PARTFLAGS,PATH"])
            .output()
            .context("Failed to run lsblk")?;

        if !output.status.success() {
            anyhow::bail!("lsblk failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let json: serde_json::Value = serde_json::from_str(&stdout)?;
        
        let mut disks = Vec::new();
        
        if let Some(blockdevices) = json["blockdevices"].as_array() {
            for device in blockdevices {
                if device["type"].as_str() == Some("disk") {
                    let disk = self.parse_disk(device)?;
                    disks.push(disk);
                }
            }
        }

        Ok(disks)
    }

    fn parse_disk(&self, device: &serde_json::Value) -> Result<DiskInfo> {
        let name = device["name"].as_str().unwrap_or("").to_string();
        let path = device["path"].as_str().unwrap_or("").to_string();
        let size_str = device["size"].as_str().unwrap_or("0");
        let size = self.parse_size(size_str)?;
        let sector_size = device["sectorsize"].as_str().unwrap_or("512").parse().unwrap_or(512);
        let model = device["model"].as_str().unwrap_or("").to_string();
        let vendor = device["vendor"].as_str().unwrap_or("").to_string();
        let serial = device["serial"].as_str().unwrap_or("").to_string();
        let removable = device["rm"].as_bool().unwrap_or(false);
        let rotational = device["rota"].as_bool().unwrap_or(false);

        let mut partitions = Vec::new();
        if let Some(children) = device["children"].as_array() {
            for child in children {
                if child["type"].as_str() == Some("part") {
                    if let Some(part) = self.parse_partition(child) {
                        partitions.push(part);
                    }
                }
            }
        }

        Ok(DiskInfo {
            name,
            path,
            size,
            sector_size,
            model,
            vendor,
            serial,
            removable,
            rotational,
            partitions,
        })
    }

    fn parse_partition(&self, device: &serde_json::Value) -> Option<PartitionInfo> {
        let name = device["name"].as_str()?;
        let path = device["path"].as_str()?;
        let size_str = device["size"].as_str()?;
        let size = self.parse_size(size_str).ok()?;
        let fs_type = device["fstype"].as_str().unwrap_or("").to_string();
        let label = device["label"].as_str().unwrap_or("").to_string();
        
        let mut flags = Vec::new();
        if let Some(partflags) = device["partflags"].as_str() {
            for flag in partflags.split(',') {
                flags.push(flag.to_string());
            }
        }

        // Extract partition number from name (e.g., sda1 -> 1)
        let number = name.chars().rev().take_while(|c| c.is_ascii_digit()).collect::<String>().chars().rev().collect::<String>().parse().unwrap_or(0);

        Some(PartitionInfo {
            number,
            start: 0, // Would need additional parsing
            end: 0,
            size,
            fs_type,
            label,
            flags,
            path: path.to_string(),
        })
    }

    fn parse_size(&self, size_str: &str) -> Result<u64> {
        let size_str = size_str.trim();
        if size_str.ends_with('K') {
            Ok(size_str[..size_str.len()-1].parse::<u64>()? * 1024)
        } else if size_str.ends_with('M') {
            Ok(size_str[..size_str.len()-1].parse::<u64>()? * 1024 * 1024)
        } else if size_str.ends_with('G') {
            Ok(size_str[..size_str.len()-1].parse::<u64>()? * 1024 * 1024 * 1024)
        } else if size_str.ends_with('T') {
            Ok(size_str[..size_str.len()-1].parse::<u64>()? * 1024 * 1024 * 1024 * 1024)
        } else {
            Ok(size_str.parse::<u64>()?)
        }
    }

    pub fn get_disk(&self, device: &str) -> Result<DiskInfo> {
        let disks = self.list_disks()?;
        disks.into_iter()
            .find(|d| d.name == device || d.path == device)
            .context(format!("Disk '{}' not found", device))
    }

    pub fn create_label(&self, device: &str, label_type: &str) -> Result<()> {
        let output = Command::new("parted")
            .args([device, "mklabel", label_type])
            .output()
            .context("Failed to run parted")?;

        if !output.status.success() {
            anyhow::bail!("parted mklabel failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn create_partition(&self, device: &str, part_type: &str, fs_type: Option<&str>, start: &str, end: &str) -> Result<()> {
        let mut args = vec![device, "mkpart", part_type];
        
        if let Some(fs) = fs_type {
            args.push(fs);
        }
        
        args.extend([start, end]);

        let output = Command::new("parted")
            .args(&args)
            .output()
            .context("Failed to run parted")?;

        if !output.status.success() {
            anyhow::bail!("parted mkpart failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn delete_partition(&self, device: &str, partition: u32) -> Result<()> {
        let output = Command::new("parted")
            .args([device, "rm", &partition.to_string()])
            .output()
            .context("Failed to run parted")?;

        if !output.status.success() {
            anyhow::bail!("parted rm failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn resize_partition(&self, device: &str, partition: u32, end: &str) -> Result<()> {
        let output = Command::new("parted")
            .args([device, "resizepart", &partition.to_string(), end])
            .output()
            .context("Failed to run parted")?;

        if !output.status.success() {
            anyhow::bail!("parted resizepart failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn set_partition_flag(&self, device: &str, partition: u32, flag: &str, state: &str) -> Result<()> {
        let output = Command::new("parted")
            .args([device, "set", &partition.to_string(), flag, state])
            .output()
            .context("Failed to run parted")?;

        if !output.status.success() {
            anyhow::bail!("parted set failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }
}

impl fmt::Display for DiskInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:<8} {:<10} {:<20} {:<10} {:<10} {}", 
            self.name, 
            format_bytes(self.size),
            self.model,
            if self.rotational { "HDD" } else { "SSD" },
            if self.removable { "Removable" } else { "Fixed" },
            self.path
        )
    }
}

impl fmt::Display for PartitionInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "  {:<3} {:<10} {:<10} {:<10} {:<15} {}", 
            self.number,
            format_bytes(self.start),
            format_bytes(self.end),
            format_bytes(self.size),
            self.fs_type,
            self.flags.join(",")
        )
    }
}

impl DiskInfo {
    pub fn detailed(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("Disk: {}\n", self.name));
        out.push_str(&format!("  Path:         {}\n", self.path));
        out.push_str(&format!("  Size:         {} ({} bytes)\n", format_bytes(self.size), self.size));
        out.push_str(&format!("  Sector Size:  {}\n", self.sector_size));
        out.push_str(&format!("  Model:        {}\n", self.model));
        out.push_str(&format!("  Vendor:       {}\n", self.vendor));
        out.push_str(&format!("  Serial:       {}\n", self.serial));
        out.push_str(&format!("  Type:         {}\n", if self.rotational { "HDD (rotational)" } else { "SSD" }));
        out.push_str(&format!("  Removable:    {}\n", if self.removable { "Yes" } else { "No" }));
        
        if !self.partitions.is_empty() {
            out.push_str("\nPartitions:\n");
            out.push_str("  Num  Start        End          Size         FS Type      Flags\n");
            for part in &self.partitions {
                out.push_str(&format!("  {}\n", part));
            }
        }
        
        out
    }

    pub fn usage(&self) -> String {
        let used: u64 = self.partitions.iter().map(|p| p.size).sum();
        let free = self.size.saturating_sub(used);
        format!("{}: {} used, {} free ({:.1}%)", 
            self.name, 
            format_bytes(used), 
            format_bytes(free),
            if self.size > 0 { (used as f64 / self.size as f64) * 100.0 } else { 0.0 }
        )
    }

    pub fn summary(&self) -> String {
        format!("{:<8} {:<10} {:<20} {:<6} {}", 
            self.name, 
            format_bytes(self.size),
            self.model,
            if self.rotational { "HDD" } else { "SSD" },
            self.path
        )
    }
}

pub fn format_bytes(bytes: u64) -> String {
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