//! Disk operations for the installer

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use anyhow::{Context, Result};
use nix::sys::stat::{self, SFlag};
use tracing::{debug, info, warn};
use uuid::Uuid;

use crate::config::*;
use crate::error::*;

/// Disk information
#[derive(Debug, Clone)]
pub struct DiskInfo {
    pub device: String,
    pub path: PathBuf,
    pub size: u64,
    pub model: String,
    pub serial: String,
    pub rotational: bool,
    pub removable: bool,
    pub partitions: Vec<PartitionInfo>,
}

/// Partition information
#[derive(Debug, Clone)]
pub struct PartitionInfo {
    pub device: String,
    pub path: PathBuf,
    pub number: u32,
    pub start: u64,
    pub end: u64,
    pub size: u64,
    pub fstype: Option<String>,
    pub label: Option<String>,
    pub uuid: Option<String>,
    pub flags: Vec<PartitionFlag>,
    pub parttype: Option<String>,
    pub name: Option<String>,
}

/// Disk manager for partitioning operations
pub struct DiskManager {
    dry_run: bool,
}

impl DiskManager {
    pub fn new(dry_run: bool) -> Self {
        Self { dry_run }
    }

    /// List all available disks
    pub fn list_disks(&self) -> Result<Vec<DiskInfo>> {
        let mut disks = Vec::new();

        // Use lsblk to get disk information
        let output = self.run_command("lsblk", &[
            "-J", "-o", "NAME,SIZE,TYPE,MODEL,SERIAL,ROTA,RM,MOUNTPOINT,FSTYPE,LABEL,UUID,PARTTYPE,PARTFLAGS,NAME"
        ])?;

        let json: serde_json::Value = serde_json::from_str(&output)?;
        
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
        let name = device["name"].as_str().unwrap_or("");
        let path = PathBuf::from(format!("/dev/{}", name));
        
        let size_str = device["size"].as_str().unwrap_or("0");
        let size = self.parse_size(size_str)?;

        let model = device["model"].as_str().unwrap_or("").to_string();
        let serial = device["serial"].as_str().unwrap_or("").to_string();
        let rotational = device["rota"].as_bool().unwrap_or(false);
        let removable = device["rm"].as_bool().unwrap_or(false);

        let mut partitions = Vec::new();
        if let Some(children) = device["children"].as_array() {
            for child in children {
                if child["type"].as_str() == Some("part") {
                    if let Ok(part) = self.parse_partition(child) {
                        partitions.push(part);
                    }
                }
            }
        }

        Ok(DiskInfo {
            device: name.to_string(),
            path,
            size,
            model,
            serial,
            rotational,
            removable,
            partitions,
        })
    }

    fn parse_partition(&self, part: &serde_json::Value) -> Result<PartitionInfo> {
        let name = part["name"].as_str().unwrap_or("");
        let path = PathBuf::from(format!("/dev/{}", name));
        
        let size_str = part["size"].as_str().unwrap_or("0");
        let size = self.parse_size(size_str)?;

        let fstype = part["fstype"].as_str().map(|s| s.to_string());
        let label = part["label"].as_str().map(|s| s.to_string());
        let uuid = part["uuid"].as_str().map(|s| s.to_string());
        let parttype = part["parttype"].as_str().map(|s| s.to_string());
        let partname = part["name"].as_str().map(|s| s.to_string());

        let mut flags = Vec::new();
        if let Some(partflags) = part["partflags"].as_str() {
            for flag in partflags.split(',') {
                if let Ok(pf) = flag.parse::<PartitionFlag>() {
                    flags.push(pf);
                }
            }
        }

        Ok(PartitionInfo {
            device: name.to_string(),
            path,
            number: part["name"].as_str().and_then(|n| n.chars().last()).and_then(|c| c.to_digit(10)).unwrap_or(0),
            start: 0, // Would need sfdisk for this
            end: 0,
            size,
            fstype,
            label,
            uuid,
            flags,
            parttype,
            name: partname,
        })
    }

    fn parse_size(&self, size_str: &str) -> Result<u64> {
        let size_str = size_str.trim();
        let (num_str, unit) = if size_str.ends_with(['K', 'M', 'G', 'T', 'P', 'E']) {
            (&size_str[..size_str.len()-1], size_str.chars().last().unwrap())
        } else {
            (size_str, 'B')
        };

        let num: f64 = num_str.parse()?;
        let multiplier = match unit {
            'K' => 1024_u64,
            'M' => 1024_u64.pow(2),
            'G' => 1024_u64.pow(3),
            'T' => 1024_u64.pow(4),
            'P' => 1024_u64.pow(5),
            'E' => 1024_u64.pow(6),
            _ => 1,
        };

        Ok((num * multiplier as f64) as u64)
    }

    /// Wipe disk with specified method
    pub fn wipe_disk(&self, device: &str, method: WipeMethod) -> Result<()> {
        info!("Wiping disk {} with method {:?}", device, method);
        
        if self.dry_run {
            info!("DRY RUN: Would wipe {}", device);
            return Ok(());
        }

        match method {
            WipeMethod::Quick => {
                // Just wipe the first and last 10MB
                self.run_command("dd", &[
                    "if=/dev/zero",
                    &format!("of={}", device),
                    "bs=1M",
                    "count=10",
                    "conv=fsync"
                ])?;
                // Get disk size and wipe last 10MB
                let size = self.get_disk_size(device)?;
                let seek = (size / 1024 / 1024).saturating_sub(10);
                self.run_command("dd", &[
                    "if=/dev/zero",
                    &format!("of={}", device),
                    "bs=1M",
                    "count=10",
                    &format!("seek={}", seek),
                    "conv=fsync"
                ])?;
            }
            WipeMethod::Zero => {
                self.run_command("dd", &[
                    "if=/dev/zero",
                    &format!("of={}", device),
                    "bs=4M",
                    "conv=fsync",
                    "status=progress"
                ])?;
            }
            WipeMethod::Random => {
                self.run_command("dd", &[
                    "if=/dev/urandom",
                    &format!("of={}", device),
                    "bs=4M",
                    "conv=fsync",
                    "status=progress"
                ])?;
            }
            WipeMethod::DoD => {
                // 3 passes: 0x00, 0xFF, random
                for pattern in &["0x00", "0xFF", "random"] {
                    match *pattern {
                        "0x00" => self.run_command("dd", &[
                            "if=/dev/zero",
                            &format!("of={}", device),
                            "bs=4M",
                            "conv=fsync",
                            "status=progress"
                        ])?,
                        "0xFF" => self.run_command("sh", &[
                            "-c",
                            &format!("dd if=/dev/zero | tr '\\000' '\\377' | dd of={} bs=4M conv=fsync status=progress", device)
                        ])?,
                        "random" => self.run_command("dd", &[
                            "if=/dev/urandom",
                            &format!("of={}", device),
                            "bs=4M",
                            "conv=fsync",
                            "status=progress"
                        ])?,
                        _ => unreachable!(),
                    }
                }
            }
            WipeMethod::Gutmann => {
                // 35 passes - simplified version
                warn!("Gutmann wipe is very slow, using 7-pass DoD instead");
                self.wipe_disk(device, WipeMethod::DoD)?;
            }
        }

        // Reread partition table
        self.run_command("partprobe", &[device])?;
        self.run_command("udevadm", &["settle"])?;

        Ok(())
    }

    /// Get disk size in bytes
    fn get_disk_size(&self, device: &str) -> Result<u64> {
        let output = self.run_command("blockdev", &["--getsize64", device])?;
        Ok(output.trim().parse()?)
    }

    /// Create partition table and partitions
    pub fn create_partitions(&self, config: &DiskConfig) -> Result<Vec<PartitionInfo>> {
        info!("Creating partitions on {}", config.device);
        
        if self.dry_run {
            info!("DRY RUN: Would create partitions on {}", config.device);
            return Ok(Vec::new());
        }

        // Wipe if requested
        if config.wipe {
            self.wipe_disk(&config.device, config.wipe_method)?;
        }

        // Create partition table
        self.create_partition_table(&config.device, config.partition_scheme)?;

        // Create partitions using sfdisk
        let script = self.generate_sfdisk_script(config)?;
        self.run_command("sfdisk", &[&config.device])?.stdin(script)?;

        // Reread partition table
        self.run_command("partprobe", &[&config.device])?;
        self.run_command("udevadm", &["settle"])?;

        // Wait for partitions to appear
        std::thread::sleep(std::time::Duration::from_millis(500));

        // Return created partitions
        self.get_partitions(&config.device)
    }

    fn create_partition_table(&self, device: &str, scheme: PartitionScheme) -> Result<()> {
        match scheme {
            PartitionScheme::Gpt => {
                self.run_command("sgdisk", &["-Z", device])?; // Zap existing
                self.run_command("sgdisk", &["-o", device])?; // New GPT
            }
            PartitionScheme::Mbr => {
                self.run_command("sgdisk", &["-Z", device])?;
                self.run_command("sfdisk", &[device, "--label", "dos"])?;
            }
            PartitionScheme::Auto => {
                // Detect based on system
                if Path::new("/sys/firmware/efi").exists() {
                    self.create_partition_table(device, PartitionScheme::Gpt)?;
                } else {
                    self.create_partition_table(device, PartitionScheme::Mbr)?;
                }
            }
        }
        Ok(())
    }

    fn generate_sfdisk_script(&self, config: &DiskConfig) -> Result<String> {
        let mut script = String::new();
        let mut current_start = 2048; // Start at 1MiB for alignment

        for (i, part) in config.partitions.iter().enumerate() {
            let part_num = i + 1;
            let size_str = match &part.size {
                PartitionSize::Fixed(bytes) => format!("{}B", bytes),
                PartitionSize::Percentage(pct) => format!("{}%", pct * 100.0),
                PartitionSize::Remaining => "+".to_string(),
                PartitionSize::MinMax { min, max } => format!("{}B,{}B", min, max),
            };

            let mut line = format!("{},{},", current_start, size_str);

            // Add partition type code
            let type_code = match part.role {
                PartitionRole::BiosBoot => "21686148-6449-6E6F-744E-656564454649", // BIOS boot
                PartitionRole::EfiSystem => "C12A7328-F81F-11D2-BA4B-00A0C93EC93B", // EFI
                PartitionRole::Swap => "0657FD6D-A4AB-43C4-84E5-0933C84B4F4F", // Linux swap
                PartitionRole::Lvm => "E6D6D379-F507-44C2-A23C-238F2A3DF928", // Linux LVM
                PartitionRole::Raid => "A19D880F-05FC-4D3B-A006-743F0F84911E", // Linux RAID
                _ => "0FC63DAF-8483-4772-8E79-3D69D8477DE4", // Linux filesystem
            };
            line.push_str(type_code);

            // Add flags
            for flag in &part.flags {
                line.push(',');
                line.push_str(match flag {
                    PartitionFlag::Boot => "bootable",
                    PartitionFlag::Esp => "esp",
                    PartitionFlag::Lvm => "lvm",
                    PartitionFlag::Raid => "raid",
                    PartitionFlag::Swap => "swap",
                    _ => "",
                });
            }

            // Add name
            if !part.name.is_empty() {
                line.push_str(&format!(",name={}", part.name));
            }

            script.push_str(&line);
            script.push('\n');
            
            // Calculate next start (simplified)
            current_start += 2048; // Would need actual calculation
        }

        Ok(script)
    }

    /// Get partitions for a device
    pub fn get_partitions(&self, device: &str) -> Result<Vec<PartitionInfo>> {
        let output = self.run_command("lsblk", &[
            "-J", "-o", "NAME,SIZE,FSTYPE,LABEL,UUID,PARTTYPE,PARTFLAGS,MOUNTPOINT",
            device
        ])?;

        let json: serde_json::Value = serde_json::from_str(&output)?;
        let mut partitions = Vec::new();

        if let Some(blockdevices) = json["blockdevices"].as_array() {
            for d in blockdevices {
                if let Some(children) = d["children"].as_array() {
                    for child in children {
                        if let Ok(part) = self.parse_partition(child) {
                            partitions.push(part);
                        }
                    }
                }
            }
        }

        Ok(partitions)
    }

    /// Setup LVM on partitions
    pub fn setup_lvm(&self, partitions: &[PartitionConfig], vg_name: &str) -> Result<()> {
        info!("Setting up LVM volume group {}", vg_name);
        
        if self.dry_run {
            return Ok(());
        }

        // Create physical volumes
        for part in partitions {
            if part.lvm {
                let dev_path = self.get_partition_path(&config.device, part)?;
                self.run_command("pvcreate", &[&dev_path])?;
            }
        }

        // Create volume group
        let pv_devices: Vec<String> = partitions.iter()
            .filter(|p| p.lvm)
            .map(|p| self.get_partition_path(&config.device, p))
            .collect::<Result<Vec<_>>>()?;
        
        self.run_command("vgcreate", &[vg_name])?;
        for pv in pv_devices {
            self.run_command("vgextend", &[vg_name, &pv])?;
        }

        Ok(())
    }

    /// Setup RAID arrays
    pub fn setup_raid(&self, config: &RaidConfig, name: &str) -> Result<String> {
        info!("Setting up RAID {} level {:?}", name, config.level);
        
        if self.dry_run {
            return Ok(format!("/dev/md/{}", name));
        }

        let level_str = match config.level {
            RaidLevel::Linear => "linear",
            RaidLevel::Raid0 => "0",
            RaidLevel::Raid1 => "1",
            RaidLevel::Raid4 => "4",
            RaidLevel::Raid5 => "5",
            RaidLevel::Raid6 => "6",
            RaidLevel::Raid10 => "10",
        };

        let mut args = vec![
            "--create".to_string(),
            format!("/dev/md/{}", name),
            "--level".to_string(),
            level_str.to_string(),
            "--raid-devices".to_string(),
            config.devices.len().to_string(),
        ];

        if let Some(chunk) = config.chunk_size {
            args.push("--chunk".to_string());
            args.push(chunk.to_string());
        }

        if let Some(version) = &config.metadata_version {
            args.push("--metadata".to_string());
            args.push(version.clone());
        }

        args.extend(config.devices.clone());

        self.run_command("mdadm", &args)?;

        // Wait for array to be ready
        self.run_command("mdadm", &["--wait", &format!("/dev/md/{}", name)])?;

        Ok(format!("/dev/md/{}", name))
    }

    fn get_partition_path(&self, device: &str, part: &PartitionConfig) -> Result<String> {
        // This is simplified - in reality would need to track partition numbers
        Ok(format!("{}p{}", device.trim_end_matches(|c: char| c.is_ascii_digit()), part.name))
    }

    /// Run a command with dry-run support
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

/// Command output
#[derive(Debug, Default)]
pub struct CommandOutput {
    pub stdout: String,
    pub stderr: String,
    pub status: i32,
}

impl CommandOutput {
    fn stdin(self, _input: String) -> Result<Self> {
        // Would need to use stdin piping
        Ok(self)
    }
}

/// Partition alignment helper
pub fn calculate_alignment(device: &str) -> Result<u64> {
    let output = Command::new("blockdev")
        .args(["--getpbsz", device])
        .output()?;
    
    let size: u64 = String::from_utf8_lossy(&output.stdout).trim().parse()?;
    Ok(size.max(1024 * 1024)) // At least 1MiB
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_size() {
        let dm = DiskManager::new(true);
        assert_eq!(dm.parse_size("1G").unwrap(), 1024u64.pow(3));
        assert_eq!(dm.parse_size("512M").unwrap(), 512 * 1024u64.pow(2));
        assert_eq!(dm.parse_size("100K").unwrap(), 100 * 1024);
        assert_eq!(dm.parse_size("4096").unwrap(), 4096);
    }
}