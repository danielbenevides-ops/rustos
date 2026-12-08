//! fsck - Check and repair filesystem

use anyhow::{Context, Result};
use clap::Parser;
use std::process::Command;

#[derive(Parser, Debug)]
#[command(name = "fsck", about = "Check and repair filesystem")]
pub struct Fsck {
    /// Check all filesystems in fstab
    #[arg(short = 'A', long = "all")]
    all: bool,
    
    /// Don't check root filesystem
    #[arg(short = 'R', long = "not-root")]
    not_root: bool,
    
    /// Filesystem type
    #[arg(short = 't', long = "type")]
    fstype: Option<String>,
    
    /// Skip checking if filesystem is clean
    #[arg(short = 'n', long = "no")]
    no: bool,
    
    /// Answer yes to all questions
    #[arg(short = 'y', long = "yes")]
    yes: bool,
    
    /// Answer no to all questions
    #[arg(short = 'N', long = "no-all")]
    no_all: bool,
    
    /// Verbose
    #[arg(short = 'v', long = "verbose")]
    verbose: bool,
    
    /// Show progress
    #[arg(short = 'C', long = "progress")]
    progress: bool,
    
    /// Device or mount point
    #[arg()]
    device: Option<String>,
    
    /// Additional arguments passed to fsck.fstype
    #[arg(last = true)]
    extra_args: Vec<String>,
}

impl Fsck {
    pub fn run(&self) -> Result<()> {
        if self.all {
            self.check_all()
        } else if let Some(device) = &self.device {
            self.check_device(device)
        } else {
            Err(anyhow::anyhow!("Device required"))
        }
    }
    
    fn check_all(&self) -> Result<()> {
        // Parse /etc/fstab
        let content = std::fs::read_to_string("/etc/fstab")?;
        
        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 6 {
                let source = parts[0];
                let target = parts[1];
                let fstype = parts[2];
                let options = parts[3];
                let dump = parts[4].parse::<i32>().unwrap_or(0);
                let pass = parts[5].parse::<i32>().unwrap_or(0);
                
                // Skip if noauto or pass is 0
                if options.contains("noauto") || pass == 0 {
                    continue;
                }
                
                // Skip root if -R
                if self.not_root && target == "/" {
                    continue;
                }
                
                // Check fstype filter
                if let Some(ref ft) = self.fstype {
                    if !ft.split(',').any(|t| t == fstype) {
                        continue;
                    }
                }
                
                self.run_fsck(fstype, source, target, pass)?;
            }
        }
        
        Ok(())
    }
    
    fn check_device(&self, device: &str) -> Result<()> {
        // Try to determine filesystem type
        let fstype = self.fstype.as_deref().unwrap_or_else(|| {
            // Try blkid
            if let Ok(output) = Command::new("blkid").arg("-o").arg("value").arg("-s").arg("TYPE").arg(device).output() {
                if output.status.success() {
                    return String::from_utf8_lossy(&output.stdout).trim().to_string();
                }
            }
            "auto".to_string()
        });
        
        self.run_fsck(fstype, device, device, 1)
    }
    
    fn run_fsck(&self, fstype: &str, device: &str, target: &str, pass: i32) -> Result<()> {
        let fsck_cmd = format!("fsck.{}", fstype);
        
        let mut cmd = Command::new(&fsck_cmd);
        
        if self.no {
            cmd.arg("-n");
        }
        
        if self.yes {
            cmd.arg("-y");
        }
        
        if self.no_all {
            cmd.arg("-N");
        }
        
        if self.verbose {
            cmd.arg("-v");
        }
        
        if self.progress {
            cmd.arg("-C");
        }
        
        cmd.args(&self.extra_args);
        cmd.arg(device);
        
        if self.verbose {
            println!("Running: {} {}", fsck_cmd, cmd.get_args().map(|s| s.to_string_lossy()).collect::<Vec<_>>().join(" "));
        }
        
        let status = cmd.status().context(format!("Failed to run {}", fsck_cmd))?;
        
        let exit_code = status.code().unwrap_or(-1);
        
        // fsck exit codes:
        // 0 - No errors
        // 1 - Errors corrected
        // 2 - System should be rebooted
        // 4 - Errors left uncorrected
        // 8 - Operational error
        // 16 - Usage/syntax error
        // 32 - Canceled by user
        // 128 - Shared library error
        
        match exit_code {
            0 => println!("{} clean", device),
            1 => println!("{} corrected", device),
            2 => println!("{} corrected, reboot needed", device),
            4 => eprintln!("{} has uncorrected errors", device),
            8 => eprintln!("{} operational error", device),
            16 => eprintln!("{} usage error", device),
            32 => println!("{} canceled", device),
            _ => eprintln!("{} unknown error: {}", device, exit_code),
        }
        
        Ok(())
    }
}