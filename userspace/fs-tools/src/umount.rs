//! umount - Unmount filesystem

use anyhow::{Context, Result};
use clap::Parser;
use nix::mount::umount2;
use nix::mount::MntFlags;

#[derive(Parser, Debug)]
#[command(name = "umount", about = "Unmount filesystem")]
pub struct Umount {
    /// Unmount all filesystems
    #[arg(short = 'a', long = "all")]
    all: bool,
    
    /// Force unmount
    #[arg(short = 'f', long = "force")]
    force: bool,
    
    /// Lazy unmount
    #[arg(short = 'l', long = "lazy")]
    lazy: bool,
    
    /// Read-only unmount
    #[arg(short = 'r', long = "read-only")]
    read_only: bool,
    
    /// Unmount by device
    #[arg(short = 'd', long = "device")]
    device: bool,
    
    /// Verbose
    #[arg(short = 'v', long = "verbose")]
    verbose: bool,
    
    /// Fake unmount (dry run)
    #[arg(short = 'n', long = "fake")]
    fake: bool,
    
    /// Target mount point or device
    #[arg()]
    target: Option<String>,
}

impl Umount {
    pub fn run(&self) -> Result<()> {
        if self.all {
            self.unmount_all()
        } else if let Some(target) = &self.target {
            self.unmount_single(target)
        } else {
            Err(anyhow::anyhow!("Target required"))
        }
    }
    
    fn unmount_all(&self) -> Result<()> {
        // Read /proc/mounts and unmount all non-system mounts
        let content = std::fs::read_to_string("/proc/mounts")?;
        
        let mut mounts = Vec::new();
        for line in content.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2 {
                let source = parts[0];
                let target = parts[1];
                let fstype = parts.get(2).unwrap_or(&"");
                
                // Skip virtual filesystems
                if matches!(*fstype, "proc" | "sysfs" | "devtmpfs" | "devpts" | "tmpfs" | "cgroup" | "cgroup2" | "pstore" | "efivarfs") {
                    continue;
                }
                
                // Skip root filesystem
                if target == "/" {
                    continue;
                }
                
                mounts.push((source.to_string(), target.to_string()));
            }
        }
        
        // Unmount in reverse order (children first)
        mounts.sort_by(|a, b| b.1.len().cmp(&a.1.len()));
        
        for (source, target) in mounts {
            self.do_unmount(&target)?;
        }
        
        Ok(())
    }
    
    fn unmount_single(&self, target: &str) -> Result<()> {
        self.do_unmount(target)
    }
    
    fn do_unmount(&self, target: &str) -> Result<()> {
        let mut flags = MntFlags::empty();
        
        if self.force {
            flags |= MntFlags::MNT_FORCE;
        }
        
        if self.lazy {
            flags |= MntFlags::MNT_DETACH;
        }
        
        if self.fake {
            println!("Would unmount {} with flags: {:?}", target, flags);
            return Ok(());
        }
        
        umount2(target, flags).context("Unmount failed")?;
        
        if self.verbose {
            println!("Unmounted {}", target);
        }
        
        Ok(())
    }
}