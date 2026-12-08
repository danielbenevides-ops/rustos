//! lsblk - List block devices

use anyhow::{Context, Result};
use clap::Parser;
use std::fs;
use std::path::Path;

#[derive(Parser, Debug)]
#[command(name = "lsblk", about = "List block devices")]
pub struct Lsblk {
    /// Show all devices (including empty)
    #[arg(short = 'a', long = "all")]
    all: bool,
    
    /// Show size in bytes
    #[arg(short = 'b', long = "bytes")]
    bytes: bool,
    
    /// Output format
    #[arg(short = 'o', long = "output")]
    output: Option<String>,
    
    /// Show as JSON
    #[arg(short = 'J', long = "json")]
    json: bool,
    
    /// Show as tree (default)
    #[arg(short = 't', long = "tree")]
    tree: bool,
    
    /// Show filesystem info
    #[arg(short = 'f', long = "fs")]
    fs: bool,
    
    /// Show mount info
    #[arg(short = 'm', long = "mount")]
    mount: bool,
    
    /// Show topology info
    #[arg(short = 'T', long = "topology")]
    topology: bool,
    
    /// No headings
    #[arg(short = 'n', long = "noheadings")]
    noheadings: bool,
    
    /// Inverse output (show empty)
    #[arg(short = 'i', long = "inverse")]
    inverse: bool,
    
    /// Device to list
    #[arg()]
    device: Option<String>,
}

#[derive(Debug, serde::Serialize)]
struct BlockDevice {
    name: String,
    path: String,
    size: u64,
    fstype: Option<String>,
    label: Option<String>,
    uuid: Option<String>,
    mountpoint: Option<String>,
    model: Option<String>,
    vendor: Option<String>,
    rotational: bool,
    removable: bool,
    children: Vec<BlockDevice>,
}

impl Lsblk {
    pub fn run(&self) -> Result<()> {
        let devices = self.scan_devices()?;
        
        if self.json {
            println!("{}", serde_json::to_string_pretty(&devices)?);
        } else if self.tree {
            self.print_tree(&devices, 0)?;
        } else {
            self.print_list(&devices)?;
        }
        
        Ok(())
    }
    
    fn scan_devices(&self) -> Result<Vec<BlockDevice>> {
        let mut devices = Vec::new();
        
        // Scan /sys/block
        let block_dir = Path::new("/sys/block");
        if block_dir.exists() {
            for entry in fs::read_dir(block_dir)? {
                let entry = entry?;
                let name = entry.file_name().to_string_lossy().to_string();
                
                // Skip loop, ram, etc. unless -a
                if !self.all && (name.starts_with("loop") || name.starts_with("ram") || name.starts_with("dm-")) {
                    continue;
                }
                
                if let Some(device) = self.read_device_info(&name)? {
                    devices.push(device);
                }
            }
        }
        
        Ok(devices)
    }
    
    fn read_device_info(&self, name: &str) -> Result<Option<BlockDevice>> {
        let base_path = Path::new("/sys/block").join(name);
        
        // Read size
        let size_path = base_path.join("size");
        let size_str = fs::read_to_string(&size_path).unwrap_or_default();
        let sectors = size_str.trim().parse::<u64>().unwrap_or(0);
        let size = sectors * 512; // 512-byte sectors
        
        // Read model
        let model = fs::read_to_string(base_path.join("device/model")).ok()
            .map(|s| s.trim().to_string());
        
        // Read vendor
        let vendor = fs::read_to_string(base_path.join("device/vendor")).ok()
            .map(|s| s.trim().to_string());
        
        // Read rotational
        let rotational = fs::read_to_string(base_path.join("queue/rotational"))
            .map(|s| s.trim() == "1")
            .unwrap_or(false);
        
        // Read removable
        let removable = fs::read_to_string(base_path.join("removable"))
            .map(|s| s.trim() == "1")
            .unwrap_or(false);
        
        // Read partitions
        let mut children = Vec::new();
        for entry in fs::read_dir(&base_path)? {
            let entry = entry?;
            let part_name = entry.file_name().to_string_lossy().to_string();
            
            if part_name.starts_with(&format!("{}p", name)) || part_name.starts_with(name) && part_name != name {
                if let Some(child) = self.read_partition_info(&part_name, &base_path)? {
                    children.push(child);
                }
            }
        }
        
        // Try to get filesystem info from blkid
        let (fstype, label, uuid, mountpoint) = self.get_fs_info(&format!("/dev/{}", name)).unwrap_or((None, None, None, None));
        
        Ok(Some(BlockDevice {
            name: name.to_string(),
            path: format!("/dev/{}", name),
            size,
            fstype,
            label,
            uuid,
            mountpoint,
            model,
            vendor,
            rotational,
            removable,
            children,
        }))
    }
    
    fn read_partition_info(&self, name: &str, base_path: &Path) -> Result<Option<BlockDevice>> {
        let part_path = base_path.join(name);
        
        // Read size
        let size_path = part_path.join("size");
        let size_str = fs::read_to_string(&size_path).unwrap_or_default();
        let sectors = size_str.trim().parse::<u64>().unwrap_or(0);
        let size = sectors * 512;
        
        // Read start
        let start_path = part_path.join("start");
        let _start_str = fs::read_to_string(&start_path).unwrap_or_default();
        
        // Get filesystem info
        let (fstype, label, uuid, mountpoint) = self.get_fs_info(&format!("/dev/{}", name)).unwrap_or((None, None, None, None));
        
        Ok(Some(BlockDevice {
            name: name.to_string(),
            path: format!("/dev/{}", name),
            size,
            fstype,
            label,
            uuid,
            mountpoint,
            model: None,
            vendor: None,
            rotational: false,
            removable: false,
            children: Vec::new(),
        }))
    }
    
    fn get_fs_info(&self, device: &str) -> Result<(Option<String>, Option<String>, Option<String>, Option<String>)> {
        let output = std::process::Command::new("blkid")
            .arg("-o")
            .arg("export")
            .arg(device)
            .output()?;
        
        let mut fstype = None;
        let mut label = None;
        let mut uuid = None;
        
        if output.status.success() {
            for line in String::from_utf8_lossy(&output.stdout).lines() {
                if line.starts_with("TYPE=") {
                    fstype = Some(line[5..].to_string());
                } else if line.starts_with("LABEL=") {
                    label = Some(line[6..].to_string());
                } else if line.starts_with("UUID=") {
                    uuid = Some(line[5..].to_string());
                }
            }
        }
        
        // Get mountpoint
        let mountpoint = self.get_mountpoint(device);
        
        Ok((fstype, label, uuid, mountpoint))
    }
    
    fn get_mountpoint(&self, device: &str) -> Option<String> {
        let content = fs::read_to_string("/proc/mounts").ok()?;
        for line in content.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2 && parts[0] == device {
                return Some(parts[1].to_string());
            }
        }
        None
    }
    
    fn format_size(&self, size: u64) -> String {
        if self.bytes {
            return size.to_string();
        }
        
        const UNITS: &[&str] = &["B", "K", "M", "G", "T", "P"];
        let mut size = size as f64;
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
    
    fn print_tree(&self, devices: &[BlockDevice], depth: usize) -> Result<()> {
        let indent = "  ".repeat(depth);
        
        for device in devices {
            let mut output = format!("{}{} ", indent, device.name);
            
            if !self.noheadings && depth == 0 {
                println!("NAME        SIZE  FSTYPE LABEL UUID                                 MOUNTPOINT");
                return self.print_tree(devices, depth);
            }
            
            output.push_str(&format!("{:>8}", self.format_size(device.size)));
            
            if self.fs || self.output.as_deref().unwrap_or("").contains("fstype") {
                output.push_str(&format!(" {:<8}", device.fstype.as_deref().unwrap_or("")));
            }
            
            if self.fs || self.output.as_deref().unwrap_or("").contains("label") {
                output.push_str(&format!(" {:<16}", device.label.as_deref().unwrap_or("")));
            }
            
            if self.fs || self.output.as_deref().unwrap_or("").contains("uuid") {
                output.push_str(&format!(" {:<36}", device.uuid.as_deref().unwrap_or("")));
            }
            
            if self.mount || self.output.as_deref().unwrap_or("").contains("mountpoint") {
                output.push_str(&format!(" {}", device.mountpoint.as_deref().unwrap_or("")));
            }
            
            println!("{}", output);
            
            if !device.children.is_empty() {
                self.print_tree(&device.children, depth + 1)?;
            }
        }
        
        Ok(())
    }
    
    fn print_list(&self, devices: &[BlockDevice]) -> Result<()> {
        if !self.noheadings {
            println!("NAME        SIZE  FSTYPE LABEL UUID                                 MOUNTPOINT");
        }
        
        for device in devices {
            self.print_device(device, 0)?;
            
            for child in &device.children {
                self.print_device(child, 1)?;
            }
        }
        
        Ok(())
    }
    
    fn print_device(&self, device: &BlockDevice, depth: usize) -> Result<()> {
        let indent = if depth > 0 { "  " } else { "" };
        
        let mut output = format!("{}{} ", indent, device.name);
        output.push_str(&format!("{:>8}", self.format_size(device.size)));
        
        if self.fs || self.output.as_deref().unwrap_or("").contains("fstype") {
            output.push_str(&format!(" {:<8}", device.fstype.as_deref().unwrap_or("")));
        }
        
        if self.fs || self.output.as_deref().unwrap_or("").contains("label") {
            output.push_str(&format!(" {:<16}", device.label.as_deref().unwrap_or("")));
        }
        
        if self.fs || self.output.as_deref().unwrap_or("").contains("uuid") {
            output.push_str(&format!(" {:<36}", device.uuid.as_deref().unwrap_or("")));
        }
        
        if self.mount || self.output.as_deref().unwrap_or("").contains("mountpoint") {
            output.push_str(&format!(" {}", device.mountpoint.as_deref().unwrap_or("")));
        }
        
        println!("{}", output);
        
        Ok(())
    }
}