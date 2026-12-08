//! mkfs - Create filesystem

use anyhow::{Context, Result};
use clap::Parser;
use std::process::Command;

#[derive(Parser, Debug)]
#[command(name = "mkfs", about = "Create filesystem")]
pub struct Mkfs {
    /// Filesystem type
    #[arg(short = 't', long = "type", default_value = "ext4")]
    fstype: String,
    
    /// Volume label
    #[arg(short = 'L', long = "label")]
    label: Option<String>,
    
    /// UUID
    #[arg(short = 'U', long = "uuid")]
    uuid: Option<String>,
    
    /// Block size
    #[arg(short = 'b', long = "block-size")]
    block_size: Option<u32>,
    
    /// Force creation
    #[arg(short = 'F', long = "force")]
    force: bool,
    
    /// Verbose
    #[arg(short = 'v', long = "verbose")]
    verbose: bool,
    
    /// Dry run
    #[arg(short = 'n', long = "dry-run")]
    dry_run: bool,
    
    /// Device
    #[arg()]
    device: String,
    
    /// Additional arguments passed to mkfs.fstype
    #[arg(last = true)]
    extra_args: Vec<String>,
}

impl Mkfs {
    pub fn run(&self) -> Result<()> {
        let mkfs_cmd = format!("mkfs.{}", self.fstype);
        
        let mut cmd = Command::new(&mkfs_cmd);
        
        if let Some(label) = &self.label {
            cmd.arg("-L").arg(label);
        }
        
        if let Some(uuid) = &self.uuid {
            cmd.arg("-U").arg(uuid);
        }
        
        if let Some(bs) = self.block_size {
            cmd.arg("-b").arg(bs.to_string());
        }
        
        if self.force {
            cmd.arg("-F");
        }
        
        if self.verbose {
            cmd.arg("-v");
        }
        
        if self.dry_run {
            cmd.arg("-n");
        }
        
        cmd.args(&self.extra_args);
        cmd.arg(&self.device);
        
        if self.verbose || self.dry_run {
            println!("Running: {} {}", mkfs_cmd, cmd.get_args().map(|s| s.to_string_lossy()).collect::<Vec<_>>().join(" "));
        }
        
        if self.dry_run {
            return Ok(());
        }
        
        let status = cmd.status().context(format!("Failed to run {}", mkfs_cmd))?;
        
        if !status.success() {
            return Err(anyhow::anyhow!("mkfs failed with exit code: {}", status.code().unwrap_or(-1)));
        }
        
        println!("Filesystem created on {}", self.device);
        
        Ok(())
    }
}