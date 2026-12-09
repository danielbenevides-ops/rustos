use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BtrfsUsage {
    pub path: String,
    pub device_size: u64,
    pub device_allocated: u64,
    pub device_unallocated: u64,
    pub device_missing: u64,
    pub used: u64,
    pub free: u64,
    pub free_estimated: u64,
    pub data_ratio: f64,
    pub metadata_ratio: f64,
    pub global_reserve_used: u64,
    pub global_reserve_total: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BtrfsInfo {
    pub path: String,
    pub label: String,
    pub uuid: String,
    pub total_devices: u32,
    pub fs_bytes_used: u64,
    pub dev_nodes: Vec<BtrfsDevice>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BtrfsDevice {
    pub devid: u32,
    pub size: u64,
    pub used: u64,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BtrfsSubvolume {
    pub id: u64,
    pub gen: u64,
    pub top_level: u64,
    pub path: String,
}

pub struct BtrfsManager;

impl BtrfsManager {
    pub fn new() -> Self {
        Self
    }

    pub fn mkfs(&self, device: &str, label: Option<&str>) -> Result<()> {
        let mut args = vec!["mkfs.btrfs"];
        
        if let Some(l) = label {
            args.extend(["-L", l]);
        }
        
        args.push(device);

        let output = Command::new(args[0])
            .args(&args[1..])
            .output()
            .context("Failed to run mkfs.btrfs")?;

        if !output.status.success() {
            anyhow::bail!("mkfs.btrfs failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn usage(&self, path: &str) -> Result<BtrfsUsage> {
        let output = Command::new("btrfs")
            .args(["filesystem", "usage", "-b", path])
            .output()
            .context("Failed to run btrfs filesystem usage")?;

        if !output.status.success() {
            anyhow::bail!("btrfs usage failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut usage = BtrfsUsage {
            path: path.to_string(),
            device_size: 0,
            device_allocated: 0,
            device_unallocated: 0,
            device_missing: 0,
            used: 0,
            free: 0,
            free_estimated: 0,
            data_ratio: 1.0,
            metadata_ratio: 1.0,
            global_reserve_used: 0,
            global_reserve_total: 0,
        };

        for line in stdout.lines() {
            let line = line.trim();
            if line.starts_with("Device size:") {
                usage.device_size = self.parse_bytes(line.split(':').nth(1).unwrap_or(""))?;
            } else if line.starts_with("Device allocated:") {
                usage.device_allocated = self.parse_bytes(line.split(':').nth(1).unwrap_or(""))?;
            } else if line.starts_with("Device unallocated:") {
                usage.device_unallocated = self.parse_bytes(line.split(':').nth(1).unwrap_or(""))?;
            } else if line.starts_with("Device missing:") {
                usage.device_missing = self.parse_bytes(line.split(':').nth(1).unwrap_or(""))?;
            } else if line.starts_with("Used:") && !line.starts_with("Free") {
                usage.used = self.parse_bytes(line.split(':').nth(1).unwrap_or(""))?;
            } else if line.starts_with("Free (estimated):") {
                usage.free_estimated = self.parse_bytes(line.split(':').nth(1).unwrap_or(""))?;
            } else if line.starts_with("Free:") {
                usage.free = self.parse_bytes(line.split(':').nth(1).unwrap_or(""))?;
            } else if line.starts_with("Data ratio:") {
                usage.data_ratio = line.split(':').nth(1).unwrap_or("1.0").trim().parse().unwrap_or(1.0);
            } else if line.starts_with("Metadata ratio:") {
                usage.metadata_ratio = line.split(':').nth(1).unwrap_or("1.0").trim().parse().unwrap_or(1.0);
            } else if line.starts_with("Global reserve used:") {
                usage.global_reserve_used = self.parse_bytes(line.split(':').nth(1).unwrap_or(""))?;
            } else if line.starts_with("Global reserve total:") {
                usage.global_reserve_total = self.parse_bytes(line.split(':').nth(1).unwrap_or(""))?;
            }
        }

        Ok(usage)
    }

    fn parse_bytes(&self, s: &str) -> Result<u64> {
        let s = s.trim();
        let parts: Vec<&str> = s.split_whitespace().collect();
        if parts.is_empty() { return Ok(0); }
        let num = parts[0].parse::<f64>().unwrap_or(0.0);
        if parts.len() > 1 {
            match parts[1].to_lowercase().as_str() {
                "kib" | "kb" => Ok((num * 1024.0) as u64),
                "mib" | "mb" => Ok((num * 1024.0 * 1024.0) as u64),
                "gib" | "gb" => Ok((num * 1024.0 * 1024.0 * 1024.0) as u64),
                "tib" | "tb" => Ok((num * 1024.0 * 1024.0 * 1024.0 * 1024.0) as u64),
                _ => Ok(num as u64),
            }
        } else {
            Ok(num as u64)
        }
    }

    pub fn info(&self, path: &str) -> Result<BtrfsInfo> {
        let output = Command::new("btrfs")
            .args(["filesystem", "show", path])
            .output()
            .context("Failed to run btrfs filesystem show")?;

        if !output.status.success() {
            anyhow::bail!("btrfs show failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut info = BtrfsInfo {
            path: path.to_string(),
            label: String::new(),
            uuid: String::new(),
            total_devices: 0,
            fs_bytes_used: 0,
            dev_nodes: Vec::new(),
        };

        for line in stdout.lines() {
            let line = line.trim();
            if line.starts_with("Label:") {
                info.label = line[6..].trim().to_string();
            } else if line.starts_with("uuid:") {
                info.uuid = line[5..].trim().to_string();
            } else if line.starts_with("Total devices") {
                info.total_devices = line.split_whitespace().nth(2).unwrap_or("0").parse().unwrap_or(0);
            } else if line.starts_with("fsbytes used:") {
                info.fs_bytes_used = self.parse_bytes(line.split(':').nth(1).unwrap_or(""))?;
            } else if line.starts_with("devid") {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 4 {
                    let devid = parts[1].parse().unwrap_or(0);
                    let size = self.parse_bytes(parts[3]).unwrap_or(0);
                    let used = if parts.len() > 5 { self.parse_bytes(parts[5]).unwrap_or(0) } else { 0 };
                    let path = parts.last().unwrap_or(&"").to_string();
                    
                    info.dev_nodes.push(BtrfsDevice {
                        devid,
                        size,
                        used,
                        path,
                    });
                }
            }
        }

        Ok(info)
    }

    pub fn subvol_create(&self, path: &str, name: &str) -> Result<()> {
        let full_path = format!("{}/{}", path.trim_end_matches('/'), name);
        let output = Command::new("btrfs")
            .args(["subvolume", "create", &full_path])
            .output()
            .context("Failed to run btrfs subvolume create")?;

        if !output.status.success() {
            anyhow::bail!("btrfs subvolume create failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn subvol_delete(&self, path: &str) -> Result<()> {
        let output = Command::new("btrfs")
            .args(["subvolume", "delete", path])
            .output()
            .context("Failed to run btrfs subvolume delete")?;

        if !output.status.success() {
            anyhow::bail!("btrfs subvolume delete failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn subvol_list(&self, path: &str) -> Result<Vec<BtrfsSubvolume>> {
        let output = Command::new("btrfs")
            .args(["subvolume", "list", path])
            .output()
            .context("Failed to run btrfs subvolume list")?;

        if !output.status.success() {
            anyhow::bail!("btrfs subvolume list failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut subvols = Vec::new();

        for line in stdout.lines() {
            // ID 257 gen 0 top level 5 path @
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 7 && parts[0] == "ID" {
                subvols.push(BtrfsSubvolume {
                    id: parts[1].parse().unwrap_or(0),
                    gen: parts[3].parse().unwrap_or(0),
                    top_level: parts[6].parse().unwrap_or(0),
                    path: parts[8..].join(" "),
                });
            }
        }

        Ok(subvols)
    }

    pub fn snapshot(&self, path: &str, name: &str, readonly: bool) -> Result<()> {
        let full_path = format!("{}/{}", path.trim_end_matches('/'), name);
        let mut args = vec!["subvolume", "snapshot"];
        
        if readonly {
            args.push("-r");
        }
        
        args.extend([path, &full_path]);

        let output = Command::new("btrfs")
            .args(&args)
            .output()
            .context("Failed to run btrfs subvolume snapshot")?;

        if !output.status.success() {
            anyhow::bail!("btrfs snapshot failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn send(&self, path: &str, output: &str) -> Result<()> {
        let output_cmd = Command::new("btrfs")
            .args(["send", path])
            .stdout(std::process::Stdio::piped())
            .spawn()
            .context("Failed to run btrfs send")?;

        let mut file = std::fs::File::create(output)
            .context("Failed to create output file")?;

        if let Some(mut stdout) = output_cmd.stdout {
            use std::io::Read;
            let mut buffer = Vec::new();
            stdout.read_to_end(&mut buffer)?;
            use std::io::Write;
            file.write_all(&buffer)?;
        }

        let status = output_cmd.wait()?;
        if !status.success() {
            anyhow::bail!("btrfs send failed");
        }
        Ok(())
    }

    pub fn receive(&self, path: &str, input: &str) -> Result<()> {
        let mut file = std::fs::File::open(input)
            .context("Failed to open input file")?;

        let output = Command::new("btrfs")
            .args(["receive", path])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .context("Failed to run btrfs receive")?;

        if let Some(mut stdin) = output.stdin {
            use std::io::{Read, Write};
            let mut buffer = Vec::new();
            file.read_to_end(&mut buffer)?;
            stdin.write_all(&buffer)?;
        }

        let status = output.wait()?;
        if !status.success() {
            anyhow::bail!("btrfs receive failed");
        }
        Ok(())
    }

    pub fn balance(&self, path: &str) -> Result<()> {
        let output = Command::new("btrfs")
            .args(["balance", "start", path])
            .output()
            .context("Failed to run btrfs balance")?;

        if !output.status.success() {
            anyhow::bail!("btrfs balance failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn scrub(&self, path: &str) -> Result<()> {
        let output = Command::new("btrfs")
            .args(["scrub", "start", path])
            .output()
            .context("Failed to run btrfs scrub")?;

        if !output.status.success() {
            anyhow::bail!("btrfs scrub failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn device_add(&self, path: &str, device: &str) -> Result<()> {
        let output = Command::new("btrfs")
            .args(["device", "add", device, path])
            .output()
            .context("Failed to run btrfs device add")?;

        if !output.status.success() {
            anyhow::bail!("btrfs device add failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn device_remove(&self, path: &str, device: &str) -> Result<()> {
        let output = Command::new("btrfs")
            .args(["device", "remove", device, path])
            .output()
            .context("Failed to run btrfs device remove")?;

        if !output.status.success() {
            anyhow::bail!("btrfs device remove failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn device_delete(&self, path: &str, device: &str) -> Result<()> {
        let output = Command::new("btrfs")
            .args(["device", "delete", device, path])
            .output()
            .context("Failed to run btrfs device delete")?;

        if !output.status.success() {
            anyhow::bail!("btrfs device delete failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn device_scan(&self) -> Result<()> {
        let output = Command::new("btrfs")
            .args(["device", "scan"])
            .output()
            .context("Failed to run btrfs device scan")?;

        if !output.status.success() {
            anyhow::bail!("btrfs device scan failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn device_stats(&self, path: &str) -> Result<String> {
        let output = Command::new("btrfs")
            .args(["device", "stats", path])
            .output()
            .context("Failed to run btrfs device stats")?;

        if !output.status.success() {
            anyhow::bail!("btrfs device stats failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }
}

impl fmt::Display for BtrfsUsage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Btrfs Usage for {}\n", self.path)?;
        write!(f, "  Device Size:         {}\n", format_bytes(self.device_size))?;
        write!(f, "  Device Allocated:    {}\n", format_bytes(self.device_allocated))?;
        write!(f, "  Device Unallocated:  {}\n", format_bytes(self.device_unallocated))?;
        write!(f, "  Device Missing:      {}\n", format_bytes(self.device_missing))?;
        write!(f, "  Used:                {}\n", format_bytes(self.used))?;
        write!(f, "  Free (estimated):    {}\n", format_bytes(self.free_estimated))?;
        write!(f, "  Free:                {}\n", format_bytes(self.free))?;
        write!(f, "  Data Ratio:          {:.2}\n", self.data_ratio)?;
        write!(f, "  Metadata Ratio:      {:.2}\n", self.metadata_ratio)?;
        write!(f, "  Global Reserve Used: {}\n", format_bytes(self.global_reserve_used))?;
        write!(f, "  Global Reserve Total: {}", format_bytes(self.global_reserve_total))
    }
}

impl fmt::Display for BtrfsInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Btrfs Info for {}\n", self.path)?;
        write!(f, "  Label:           {}\n", self.label)?;
        write!(f, "  UUID:            {}\n", self.uuid)?;
        write!(f, "  Total Devices:   {}\n", self.total_devices)?;
        write!(f, "  FS Bytes Used:   {}\n", format_bytes(self.fs_bytes_used))?;
        write!(f, "  Devices:\n")?;
        for dev in &self.dev_nodes {
            write!(f, "    devid {}: {} size={} used={}\n", dev.devid, dev.path, format_bytes(dev.size), format_bytes(dev.used))?;
        }
        Ok(())
    }
}

impl fmt::Display for BtrfsSubvolume {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ID {:<6} gen {:<6} top level {:<6} path {}", self.id, self.gen, self.top_level, self.path)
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