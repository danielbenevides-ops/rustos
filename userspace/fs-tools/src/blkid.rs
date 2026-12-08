//! blkid - Locate/print block device attributes

use anyhow::{Context, Result};
use clap::Parser;
use std::process::Command;

#[derive(Parser, Debug)]
#[command(name = "blkid", about = "Locate/print block device attributes")]
pub struct Blkid {
    /// Show all devices
    #[arg(short = 'a', long = "all")]
    all: bool,
    
    /// Output format (value, list, export, full)
    #[arg(short = 'o', long = "output", default_value = "list")]
    output: String,
    
    /// Show only specific tag
    #[arg(short = 's', long = "tag")]
    tag: Vec<String>,
    
    /// Search for device with tag=value
    #[arg(short = 't', long = "match-tag")]
    match_tag: Vec<String>,
    
    /// Verbose
    #[arg(short = 'v', long = "verbose")]
    verbose: bool,
    
    /// Device to query
    #[arg()]
    device: Option<String>,
}

impl Blkid {
    pub fn run(&self) -> Result<()> {
        let mut cmd = Command::new("blkid");
        
        if self.all {
            cmd.arg("-a");
        }
        
        cmd.arg("-o").arg(&self.output);
        
        for tag in &self.tag {
            cmd.arg("-s").arg(tag);
        }
        
        for match_tag in &self.match_tag {
            cmd.arg("-t").arg(match_tag);
        }
        
        if let Some(device) = &self.device {
            cmd.arg(device);
        }
        
        let output = cmd.output().context("Failed to run blkid")?;
        
        if output.status.success() {
            print!("{}", String::from_utf8_lossy(&output.stdout));
        } else {
            eprintln!("{}", String::from_utf8_lossy(&output.stderr));
        }
        
        Ok(())
    }
}