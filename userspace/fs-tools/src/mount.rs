//! mount - Mount filesystem

use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use anyhow::{Context, Result};
use clap::Parser;
use nix::mount::{mount, MsFlags, MntFlags};

#[derive(Parser, Debug)]
#[command(name = "mount", about = "Mount filesystem")]
pub struct Mount {
    /// Show all mounted filesystems
    #[arg(short = 'l', long = "list")]
    list: bool,
    
    /// Show kernel mount table
    #[arg(short = 'k', long = "kernel")]
    kernel: bool,
    
    /// Mount all filesystems in fstab
    #[arg(short = 'a', long = "all")]
    all: bool,
    
    /// Filesystem type
    #[arg(short = 't', long = "type")]
    fstype: Option<String>,
    
    /// Mount options
    #[arg(short = 'o', long = "options")]
    options: Vec<String>,
    
    /// Read-only mount
    #[arg(short = 'r', long = "read-only")]
    read_only: bool,
    
    /// Read-write mount
    #[arg(short = 'w', long = "read-write")]
    read_write: bool,
    
    /// Bind mount
    #[arg(long = "bind")]
    bind: bool,
    
    /// Move mount
    #[arg(long = "move")]
    move_: bool,
    
    /// Verbose
    #[arg(short = 'v', long = "verbose")]
    verbose: bool,
    
    /// Fake mount (dry run)
    #[arg(short = 'f', long = "fake")]
    fake: bool,
    
    /// Source device/path
    #[arg()]
    source: Option<String>,
    
    /// Target mount point
    #[arg()]
    target: Option<String>,
}

impl Mount {
    pub fn run(&self) -> Result<()> {
        if self.list || (self.source.is_none() && self.target.is_none()) {
            self.list_mounts()
        } else if self.all {
            self.mount_all()
        } else {
            self.mount_single()
        }
    }
    
    fn list_mounts(&self) -> Result<()> {
        let content = fs::read_to_string("/proc/mounts")?;
        
        println!("{} on {} type {} ({})",
            "SOURCE", "TARGET", "FSTYPE", "OPTIONS");
        
        for line in content.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 4 {
                println!("{} on {} type {} ({})", parts[0], parts[1], parts[2], parts[3]);
            }
        }
        
        Ok(())
    }
    
    fn mount_all(&self) -> Result<()> {
        // Parse /etc/fstab
        let content = fs::read_to_string("/etc/fstab")?;
        
        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 3 {
                let source = parts[0];
                let target = parts[1];
                let fstype = parts[2];
                let options = if parts.len() > 3 { parts[3] } else { "defaults" };
                
                // Skip if noauto
                if options.contains("noauto") {
                    continue;
                }
                
                self.do_mount(source, target, Some(fstype), options)?;
            }
        }
        
        Ok(())
    }
    
    fn mount_single(&self) -> Result<()> {
        let source = self.source.as_ref().ok_or_else(|| anyhow::anyhow!("Source required"))?;
        let target = self.target.as_ref().ok_or_else(|| anyhow::anyhow!("Target required"))?;
        
        let fstype = self.fstype.as_deref();
        let options = self.options.join(",");
        
        self.do_mount(source, target, fstype, &options)
    }
    
    fn do_mount(&self, source: &str, target: &str, fstype: Option<&str>, options: &str) -> Result<()> {
        // Ensure target exists
        let target_path = Path::new(target);
        if !target_path.exists() {
            if target_path.extension().is_some() {
                // It's a file, create parent dirs
                if let Some(parent) = target_path.parent() {
                    fs::create_dir_all(parent)?;
                }
            } else {
                fs::create_dir_all(target_path)?;
            }
        }
        
        // Parse options
        let mut flags = MsFlags::empty();
        let mut data = String::new();
        
        for opt in options.split(',') {
            match opt {
                "ro" => flags |= MsFlags::MS_RDONLY,
                "rw" => flags.remove(MsFlags::MS_RDONLY),
                "nosuid" => flags |= MsFlags::MS_NOSUID,
                "nodev" => flags |= MsFlags::MS_NODEV,
                "noexec" => flags |= MsFlags::MS_NOEXEC,
                "sync" => flags |= MsFlags::MS_SYNCHRONOUS,
                "dirsync" => flags |= MsFlags::MS_DIRSYNC,
                "mand" => flags |= MsFlags::MS_MANDLOCK,
                "remount" => flags |= MsFlags::MS_REMOUNT,
                "bind" => flags |= MsFlags::MS_BIND,
                "rec" => flags |= MsFlags::MS_REC,
                "private" => flags |= MsFlags::MS_PRIVATE,
                "slave" => flags |= MsFlags::MS_SLAVE,
                "shared" => flags |= MsFlags::MS_SHARED,
                "unbindable" => flags |= MsFlags::MS_UNBINDABLE,
                "defaults" => {},
                _ => {
                    if !data.is_empty() {
                        data.push(',');
                    }
                    data.push_str(opt);
                }
            }
        }
        
        if self.read_only {
            flags |= MsFlags::MS_RDONLY;
        }
        
        if self.bind {
            flags |= MsFlags::MS_BIND;
        }
        
        if self.move_ {
            flags |= MsFlags::MS_MOVE;
        }
        
        if self.fake {
            println!("Would mount {} on {} type {:?} with options: {} flags: {:?}",
                source, target, fstype, data, flags);
            return Ok(());
        }
        
        // Perform mount
        mount(
            Some(source),
            target,
            fstype,
            flags,
            if data.is_empty() { None } else { Some(data.as_str()) },
        ).context("Mount failed")?;
        
        if self.verbose {
            println!("Mounted {} on {}", source, target);
        }
        
        Ok(())
    }
}