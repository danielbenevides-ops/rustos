//! df - Report file system disk space usage

use anyhow::{Context, Result};
use clap::Parser;
use std::fs;
use std::os::unix::fs::MetadataExt;

#[derive(Parser, Debug)]
#[command(name = "df", about = "Report file system disk space usage")]
pub struct Df {
    /// Show all filesystems
    #[arg(short = 'a', long = "all")]
    all: bool,
    
    /// Human readable sizes
    #[arg(short = 'h', long = "human-readable")]
    human: bool,
    
    /// Use powers of 1000 instead of 1024
    #[arg(short = 'H', long = "si")]
    si: bool,
    
    /// Block size (default 1K)
    #[arg(short = 'B', long = "block-size")]
    block_size: Option<String>,
    
    /// Show inode usage
    #[arg(short = 'i', long = "inodes")]
    inodes: bool,
    
    /// Show only local filesystems
    #[arg(short = 'l', long = "local")]
    local: bool,
    
    /// Show filesystem type
    #[arg(short = 'T', long = "print-type")]
    print_type: bool,
    
    /// Sync before getting usage
    #[arg(short = 's', long = "sync")]
    sync: bool,
    
    /// No header
    #[arg(short = 'n', long = "no-headers")]
    no_headers: bool,
    
    /// File or directory to check
    #[arg()]
    paths: Vec<String>,
}

#[derive(Debug)]
struct FilesystemInfo {
    filesystem: String,
    blocks: u64,
    used: u64,
    available: u64,
    use_percent: u64,
    inodes: u64,
    iused: u64,
    ifree: u64,
    iuse_percent: u64,
    mounted_on: String,
    fstype: String,
}

impl Df {
    pub fn run(&self) -> Result<()> {
        let paths = if self.paths.is_empty() {
            vec![".".to_string()]
        } else {
            self.paths.clone()
        };
        
        let mut filesystems = Vec::new();
        
        for path in &paths {
            let info = self.get_fs_info(path)?;
            filesystems.push(info);
        }
        
        // Also show all if -a
        if self.all {
            let all_fs = self.get_all_filesystems()?;
            for fs in all_fs {
                if !filesystems.iter().any(|f| f.mounted_on == fs.mounted_on) {
                    filesystems.push(fs);
                }
            }
        }
        
        self.print_filesystems(&filesystems)
    }
    
    fn get_fs_info(&self, path: &str) -> Result<FilesystemInfo> {
        let path = std::path::Path::new(path);
        let canonical = path.canonicalize()?;
        
        // Use statvfs
        let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
        let path_cstr = std::ffi::CString::new(canonical.to_string_lossy().as_bytes())?;
        let result = unsafe { libc::statvfs(path_cstr.as_ptr(), &mut stat) };
        
        if result != 0 {
            return Err(anyhow::anyhow!("statvfs failed"));
        }
        
        let block_size = stat.f_frsize as u64;
        let total_blocks = stat.f_blocks;
        let free_blocks = stat.f_bfree;
        let avail_blocks = stat.f_bavail;
        let used_blocks = total_blocks - free_blocks;
        
        let total_inodes = stat.f_files;
        let free_inodes = stat.f_ffree;
        let used_inodes = total_inodes - free_inodes;
        
        let use_percent = if total_blocks > 0 {
            (used_blocks * 100) / total_blocks
        } else { 0 };
        
        let iuse_percent = if total_inodes > 0 {
            (used_inodes * 100) / total_inodes
        } else { 0 };
        
        // Get mount point and fstype from /proc/mounts
        let (mounted_on, fstype) = self.get_mount_info(&canonical)?;
        
        Ok(FilesystemInfo {
            filesystem: self.get_device_for_mount(&mounted_on).unwrap_or_else(|| "unknown".to_string()),
            blocks: total_blocks * block_size / 1024,
            used: used_blocks * block_size / 1024,
            available: avail_blocks * block_size / 1024,
            use_percent,
            inodes: total_inodes,
            iused: used_inodes,
            ifree: free_inodes,
            iuse_percent,
            mounted_on,
            fstype,
        })
    }
    
    fn get_all_filesystems(&self) -> Result<Vec<FilesystemInfo>> {
        let mut filesystems = Vec::new();
        
        let content = fs::read_to_string("/proc/mounts")?;
        for line in content.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 4 {
                let source = parts[0];
                let target = parts[1];
                let fstype = parts[2];
                let options = parts[3];
                
                // Skip virtual filesystems unless -a
                if !self.all && matches!(fstype, "proc" | "sysfs" | "devtmpfs" | "devpts" | "tmpfs" | "cgroup" | "cgroup2" | "pstore" | "efivarfs" | "fusectl" | "configfs" | "debugfs" | "tracefs" | "securityfs" | "hugetlbfs" | "mqueue" | "binfmt_misc") {
                    continue;
                }
                
                // Skip if local only and it's a network fs
                if self.local && matches!(fstype, "nfs" | "nfs4" | "cifs" | "smbfs" | "fuse.sshfs" | "fuse.davfs") {
                    continue;
                }
                
                if let Ok(info) = self.get_fs_info(target) {
                    filesystems.push(info);
                }
            }
        }
        
        Ok(filesystems)
    }
    
    fn get_mount_info(&self, path: &std::path::Path) -> Result<(String, String)> {
        let content = fs::read_to_string("/proc/mounts")?;
        let path_str = path.to_string_lossy();
        
        for line in content.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 3 {
                let mount_point = parts[1];
                if path_str.starts_with(mount_point) {
                    return Ok((mount_point.to_string(), parts[2].to_string()));
                }
            }
        }
        
        Ok(("/".to_string(), "unknown".to_string()))
    }
    
    fn get_device_for_mount(&self, mount_point: &str) -> Option<String> {
        let content = fs::read_to_string("/proc/mounts").ok()?;
        for line in content.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2 && parts[1] == mount_point {
                return Some(parts[0].to_string());
            }
        }
        None
    }
    
    fn print_filesystems(&self, filesystems: &[FilesystemInfo]) -> Result<()> {
        if !self.no_headers {
            if self.inodes {
                println!("{:<20} {:>10} {:>10} {:>10} {:>5} {:<15}", "Filesystem", "Inodes", "IUsed", "IFree", "IUse%", "Mounted on");
            } else {
                let header = if self.print_type {
                    "{:<20} {:>10} {:>10} {:>10} {:>5} {:<8} {:<15}"
                } else {
                    "{:<20} {:>10} {:>10} {:>10} {:>5} {:<15}"
                };
                if self.print_type {
                    println!("{:<20} {:>10} {:>10} {:>10} {:>5} {:<8} {:<15}", "Filesystem", "1K-blocks", "Used", "Available", "Use%", "Type", "Mounted on");
                } else {
                    println!("{:<20} {:>10} {:>10} {:>10} {:>5} {:<15}", "Filesystem", "1K-blocks", "Used", "Available", "Use%", "Mounted on");
                }
            }
        }
        
        for fs in filesystems {
            if self.inodes {
                println!("{:<20} {:>10} {:>10} {:>10} {:>4}% {:<15}",
                    &fs.filesystem[..fs.filesystem.len().min(20)],
                    fs.inodes,
                    fs.iused,
                    fs.ifree,
                    fs.iuse_percent,
                    fs.mounted_on);
            } else {
                let blocks = self.format_size(fs.blocks);
                let used = self.format_size(fs.used);
                let avail = self.format_size(fs.available);
                
                if self.print_type {
                    println!("{:<20} {:>10} {:>10} {:>10} {:>4}% {:<8} {:<15}",
                        &fs.filesystem[..fs.filesystem.len().min(20)],
                        blocks, used, avail, fs.use_percent, fs.fstype, fs.mounted_on);
                } else {
                    println!("{:<20} {:>10} {:>10} {:>10} {:>4}% {:<15}",
                        &fs.filesystem[..fs.filesystem.len().min(20)],
                        blocks, used, avail, fs.use_percent, fs.mounted_on);
                }
            }
        }
        
        Ok(())
    }
    
    fn format_size(&self, size_kb: u64) -> String {
        if self.human {
            let size = size_kb as f64 * 1024.0;
            const UNITS: &[&str] = &["B", "K", "M", "G", "T", "P"];
            let mut size = size;
            let mut unit = 0;
            let base = if self.si { 1000.0 } else { 1024.0 };
            
            while size >= base && unit < UNITS.len() - 1 {
                size /= base;
                unit += 1;
            }
            
            if unit == 0 {
                format!("{:.0}{}", size, UNITS[unit])
            } else {
                format!("{:.1}{}", size, UNITS[unit])
            }
        } else if let Some(bs) = &self.block_size {
            // Custom block size
            let multiplier = self.parse_block_size(bs);
            (size_kb * 1024 / multiplier).to_string()
        } else {
            size_kb.to_string()
        }
    }
    
    fn parse_block_size(&self, s: &str) -> u64 {
        let s = s.to_lowercase();
        if s.ends_with('k') {
            s[..s.len()-1].parse::<u64>().unwrap_or(1) * 1024
        } else if s.ends_with('m') {
            s[..s.len()-1].parse::<u64>().unwrap_or(1) * 1024 * 1024
        } else if s.ends_with('g') {
            s[..s.len()-1].parse::<u64>().unwrap_or(1) * 1024 * 1024 * 1024
        } else {
            s.parse::<u64>().unwrap_or(1024)
        }
    }
}