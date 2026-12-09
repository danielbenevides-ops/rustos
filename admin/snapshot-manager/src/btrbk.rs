use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BtrbkBackup {
    pub name: String,
    pub timestamp: String,
    pub size: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BtrbkConfig {
    pub version: u32,
    pub timestamp_format: String,
    pub snapshot_preserve_min: String,
    pub snapshot_preserve_hourly: String,
    pub snapshot_preserve_daily: String,
    pub snapshot_preserve_weekly: String,
    pub snapshot_preserve_monthly: String,
    pub snapshot_preserve_yearly: String,
    pub target: String,
    pub source: String,
    pub subvolumes: Vec<String>,
}

pub struct BtrbkManager;

impl BtrbkManager {
    pub fn new() -> Self {
        Self
    }

    pub fn run_backup(&self, config: Option<&std::path::Path>) -> Result<()> {
        let mut args = vec!["btrbk", "run"];
        
        if let Some(cfg) = config {
            args.extend(["-c", cfg.to_str().unwrap()]);
        }

        let output = Command::new(args[0])
            .args(&args[1..])
            .output()
            .context("Failed to run btrbk")?;

        if !output.status.success() {
            anyhow::bail!("btrbk run failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        
        println!("{}", String::from_utf8_lossy(&output.stdout));
        Ok(())
    }

    pub fn list_backups(&self, config: Option<&std::path::Path>) -> Result<Vec<BtrbkBackup>> {
        let mut args = vec!["btrbk", "list"];
        
        if let Some(cfg) = config {
            args.extend(["-c", cfg.to_str().unwrap()]);
        }

        let output = Command::new(args[0])
            .args(&args[1..])
            .output()
            .context("Failed to run btrbk")?;

        if !output.status.success() {
            anyhow::bail!("btrbk list failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut backups = Vec::new();

        for line in stdout.lines() {
            // Parse btrbk list output
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 4 {
                backups.push(BtrbkBackup {
                    name: parts[0].to_string(),
                    timestamp: parts[1].to_string(),
                    size: parts[2].to_string(),
                    status: parts[3..].join(" "),
                });
            }
        }

        Ok(backups)
    }

    pub fn get_config(&self, config: Option<&std::path::Path>) -> Result<String> {
        let mut args = vec!["btrbk", "config"];
        
        if let Some(cfg) = config {
            args.extend(["-c", cfg.to_str().unwrap()]);
        }

        let output = Command::new(args[0])
            .args(&args[1..])
            .output()
            .context("Failed to run btrbk")?;

        if !output.status.success() {
            anyhow::bail!("btrbk config failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }

    pub fn check_config(&self, config: Option<&std::path::Path>) -> Result<()> {
        let mut args = vec!["btrbk", "check"];
        
        if let Some(cfg) = config {
            args.extend(["-c", cfg.to_str().unwrap()]);
        }

        let output = Command::new(args[0])
            .args(&args[1..])
            .output()
            .context("Failed to run btrbk")?;

        if !output.status.success() {
            anyhow::bail!("btrbk check failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        
        println!("Configuration OK");
        Ok(())
    }
}

impl fmt::Display for BtrbkBackup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:<40} {:<20} {:<10} {}", self.name, self.timestamp, self.size, self.status)
    }
}

use std::fmt;