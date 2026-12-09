use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhysicalVolume {
    pub name: String,
    pub vg_name: String,
    pub size: u64,
    pub free: u64,
    pub used: u64,
    pub attrs: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VolumeGroup {
    pub name: String,
    pub size: u64,
    pub free: u64,
    pub pv_count: u32,
    pub lv_count: u32,
    pub snap_count: u32,
    pub attrs: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogicalVolume {
    pub name: String,
    pub vg_name: String,
    pub size: u64,
    pub attrs: String,
    pub devices: String,
    pub origin: String,
}

pub struct LvmManager;

impl LvmManager {
    pub fn new() -> Self {
        Self
    }

    pub fn pv_create(&self, device: &str) -> Result<()> {
        let output = Command::new("pvcreate")
            .arg(device)
            .output()
            .context("Failed to run pvcreate")?;

        if !output.status.success() {
            anyhow::bail!("pvcreate failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn pv_remove(&self, device: &str) -> Result<()> {
        let output = Command::new("pvremove")
            .arg(device)
            .output()
            .context("Failed to run pvremove")?;

        if !output.status.success() {
            anyhow::bail!("pvremove failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn pv_display(&self) -> Result<Vec<PhysicalVolume>> {
        let output = Command::new("pvs")
            .args(["--noheadings", "--units", "b", "-o", "pv_name,vg_name,pv_size,pv_free,pv_used,pv_attr"])
            .output()
            .context("Failed to run pvs")?;

        if !output.status.success() {
            anyhow::bail!("pvs failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut pvs = Vec::new();

        for line in stdout.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 6 {
                pvs.push(PhysicalVolume {
                    name: parts[0].to_string(),
                    vg_name: parts[1].to_string(),
                    size: self.parse_size(parts[2])?,
                    free: self.parse_size(parts[3])?,
                    used: self.parse_size(parts[4])?,
                    attrs: parts[5].to_string(),
                });
            }
        }

        Ok(pvs)
    }

    pub fn pv_scan(&self) -> Result<()> {
        let output = Command::new("pvscan")
            .output()
            .context("Failed to run pvscan")?;

        if !output.status.success() {
            anyhow::bail!("pvscan failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn vg_create(&self, name: &str, devices: &[String]) -> Result<()> {
        let mut args = vec!["vgcreate", name];
        args.extend(devices.iter().map(|s| s.as_str()));
        
        let output = Command::new(args[0])
            .args(&args[1..])
            .output()
            .context("Failed to run vgcreate")?;

        if !output.status.success() {
            anyhow::bail!("vgcreate failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn vg_remove(&self, name: &str) -> Result<()> {
        let output = Command::new("vgremove")
            .args(["-y", name])
            .output()
            .context("Failed to run vgremove")?;

        if !output.status.success() {
            anyhow::bail!("vgremove failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn vg_extend(&self, name: &str, devices: &[String]) -> Result<()> {
        let mut args = vec!["vgextend", name];
        args.extend(devices.iter().map(|s| s.as_str()));
        
        let output = Command::new(args[0])
            .args(&args[1..])
            .output()
            .context("Failed to run vgextend")?;

        if !output.status.success() {
            anyhow::bail!("vgextend failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn vg_reduce(&self, name: &str, devices: &[String]) -> Result<()> {
        let mut args = vec!["vgreduce", name];
        args.extend(devices.iter().map(|s| s.as_str()));
        
        let output = Command::new(args[0])
            .args(&args[1..])
            .output()
            .context("Failed to run vgreduce")?;

        if !output.status.success() {
            anyhow::bail!("vgreduce failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn vg_display(&self) -> Result<Vec<VolumeGroup>> {
        let output = Command::new("vgs")
            .args(["--noheadings", "--units", "b", "-o", "vg_name,vg_size,vg_free,pv_count,lv_count,snap_count,vg_attr"])
            .output()
            .context("Failed to run vgs")?;

        if !output.status.success() {
            anyhow::bail!("vgs failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut vgs = Vec::new();

        for line in stdout.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 7 {
                vgs.push(VolumeGroup {
                    name: parts[0].to_string(),
                    size: self.parse_size(parts[1])?,
                    free: self.parse_size(parts[2])?,
                    pv_count: parts[3].parse().unwrap_or(0),
                    lv_count: parts[4].parse().unwrap_or(0),
                    snap_count: parts[5].parse().unwrap_or(0),
                    attrs: parts[6].to_string(),
                });
            }
        }

        Ok(vgs)
    }

    pub fn vg_rename(&self, name: &str, new_name: &str) -> Result<()> {
        let output = Command::new("vgrename")
            .args([name, new_name])
            .output()
            .context("Failed to run vgrename")?;

        if !output.status.success() {
            anyhow::bail!("vgrename failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn lv_create(&self, name: &str, vg: &str, size: &str, thin: bool) -> Result<()> {
        let mut args = vec!["lvcreate", "-n", name, "-L", size];
        
        if thin {
            args.extend(["-T", &format!("{}/{}", vg, name)]);
        } else {
            args.push(vg);
        }

        let output = Command::new(args[0])
            .args(&args[1..])
            .output()
            .context("Failed to run lvcreate")?;

        if !output.status.success() {
            anyhow::bail!("lvcreate failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn lv_remove(&self, vg: &str, name: &str) -> Result<()> {
        let output = Command::new("lvremove")
            .args(["-y", &format!("{}/{}", vg, name)])
            .output()
            .context("Failed to run lvremove")?;

        if !output.status.success() {
            anyhow::bail!("lvremove failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn lv_extend(&self, vg: &str, name: &str, size: &str) -> Result<()> {
        let output = Command::new("lvextend")
            .args(["-L", size, &format!("{}/{}", vg, name)])
            .output()
            .context("Failed to run lvextend")?;

        if !output.status.success() {
            anyhow::bail!("lvextend failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn lv_resize(&self, vg: &str, name: &str, size: &str) -> Result<()> {
        let output = Command::new("lvresize")
            .args(["-L", size, &format!("{}/{}", vg, name)])
            .output()
            .context("Failed to run lvresize")?;

        if !output.status.success() {
            anyhow::bail!("lvresize failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn lv_display(&self) -> Result<Vec<LogicalVolume>> {
        let output = Command::new("lvs")
            .args(["--noheadings", "--units", "b", "-o", "lv_name,vg_name,lv_size,lv_attr,devices,origin"])
            .output()
            .context("Failed to run lvs")?;

        if !output.status.success() {
            anyhow::bail!("lvs failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut lvs = Vec::new();

        for line in stdout.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 6 {
                lvs.push(LogicalVolume {
                    name: parts[0].to_string(),
                    vg_name: parts[1].to_string(),
                    size: self.parse_size(parts[2])?,
                    attrs: parts[3].to_string(),
                    devices: parts[4].to_string(),
                    origin: parts[5].to_string(),
                });
            }
        }

        Ok(lvs)
    }

    pub fn lv_rename(&self, vg: &str, name: &str, new_name: &str) -> Result<()> {
        let output = Command::new("lvrename")
            .args([vg, name, new_name])
            .output()
            .context("Failed to run lvrename")?;

        if !output.status.success() {
            anyhow::bail!("lvrename failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn lv_snapshot(&self, vg: &str, name: &str, snap_name: &str, size: &str) -> Result<()> {
        let output = Command::new("lvcreate")
            .args(["-s", "-n", snap_name, "-L", size, &format!("{}/{}", vg, name)])
            .output()
            .context("Failed to run lvcreate snapshot")?;

        if !output.status.success() {
            anyhow::bail!("lvcreate snapshot failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    fn parse_size(&self, size_str: &str) -> Result<u64> {
        let size_str = size_str.trim();
        if size_str.ends_with('b') || size_str.ends_with('B') {
            let num_str = &size_str[..size_str.len()-1];
            if num_str.ends_with('k') || num_str.ends_with('K') {
                Ok(num_str[..num_str.len()-1].parse::<u64>()? * 1024)
            } else if num_str.ends_with('m') || num_str.ends_with('M') {
                Ok(num_str[..num_str.len()-1].parse::<u64>()? * 1024 * 1024)
            } else if num_str.ends_with('g') || num_str.ends_with('G') {
                Ok(num_str[..num_str.len()-1].parse::<u64>()? * 1024 * 1024 * 1024)
            } else if num_str.ends_with('t') || num_str.ends_with('T') {
                Ok(num_str[..num_str.len()-1].parse::<u64>()? * 1024 * 1024 * 1024 * 1024)
            } else {
                Ok(num_str.parse::<u64>()?)
            }
        } else {
            Ok(size_str.parse::<u64>()?)
        }
    }
}

impl fmt::Display for PhysicalVolume {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:<20} {:<20} {:<10} {:<10} {:<10} {}", 
            self.name, self.vg_name, format_bytes(self.size), format_bytes(self.free), format_bytes(self.used), self.attrs)
    }
}

impl fmt::Display for VolumeGroup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:<20} {:<10} {:<10} {:<4} {:<4} {:<4} {}", 
            self.name, format_bytes(self.size), format_bytes(self.free), self.pv_count, self.lv_count, self.snap_count, self.attrs)
    }
}

impl fmt::Display for LogicalVolume {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:<20} {:<20} {:<10} {} {}", 
            self.name, self.vg_name, format_bytes(self.size), self.attrs, self.devices)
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