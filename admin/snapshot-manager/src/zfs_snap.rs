use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ZfsSnapshot {
    pub name: String,
    pub used: String,
    pub refer: String,
    pub creation: String,
    pub holds: Vec<String>,
}

pub struct ZfsSnapshotManager;

impl ZfsSnapshotManager {
    pub fn new() -> Self {
        Self
    }

    pub fn create_snapshot(&self, dataset: &str, name: &str, recursive: bool) -> Result<()> {
        let mut args = vec!["snapshot"];
        
        if recursive {
            args.push("-r");
        }
        
        let snapshot_name = format!("{}@{}", dataset, name);
        args.push(&snapshot_name);

        let output = Command::new("zfs")
            .args(&args)
            .output()
            .context("Failed to run zfs snapshot")?;

        if !output.status.success() {
            anyhow::bail!("zfs snapshot failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn delete_snapshot(&self, snapshot: &str) -> Result<()> {
        let output = Command::new("zfs")
            .args(["destroy", snapshot])
            .output()
            .context("Failed to run zfs destroy")?;

        if !output.status.success() {
            anyhow::bail!("zfs destroy failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn list_snapshots(&self, dataset: Option<&str>) -> Result<Vec<ZfsSnapshot>> {
        let mut args = vec!["list", "-t", "snapshot", "-o", "name,used,refer,creation,holds", "-H"];
        
        if let Some(ds) = dataset {
            args.push("-r");
            args.push(ds);
        }

        let output = Command::new("zfs")
            .args(&args)
            .output()
            .context("Failed to run zfs list")?;

        if !output.status.success() {
            anyhow::bail!("zfs list failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut snapshots = Vec::new();

        for line in stdout.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() >= 5 {
                snapshots.push(ZfsSnapshot {
                    name: parts[0].to_string(),
                    used: parts[1].to_string(),
                    refer: parts[2].to_string(),
                    creation: parts[3].to_string(),
                    holds: if parts[4] != "-" { 
                        parts[4].split(',').map(|s| s.to_string()).collect() 
                    } else { 
                        Vec::new() 
                    },
                });
            }
        }

        Ok(snapshots)
    }

    pub fn rollback_snapshot(&self, snapshot: &str) -> Result<()> {
        let output = Command::new("zfs")
            .args(["rollback", snapshot])
            .output()
            .context("Failed to run zfs rollback")?;

        if !output.status.success() {
            anyhow::bail!("zfs rollback failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn clone_snapshot(&self, snapshot: &str, new_dataset: &str) -> Result<()> {
        let output = Command::new("zfs")
            .args(["clone", snapshot, new_dataset])
            .output()
            .context("Failed to run zfs clone")?;

        if !output.status.success() {
            anyhow::bail!("zfs clone failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn send_snapshot(&self, snapshot: &str, output: &str) -> Result<()> {
        let mut cmd = Command::new("zfs")
            .args(["send", snapshot])
            .stdout(std::process::Stdio::piped())
            .spawn()
            .context("Failed to run zfs send")?;

        let mut file = std::fs::File::create(output)
            .context("Failed to create output file")?;

        if let Some(ref mut stdout) = cmd.stdout {
            use std::io::{Read, Write};
            let mut buffer = Vec::new();
            stdout.read_to_end(&mut buffer)?;
            file.write_all(&buffer)?;
        }

        let status = cmd.wait()?;
        if !status.success() {
            anyhow::bail!("zfs send failed");
        }
        Ok(())
    }

    pub fn receive_snapshot(&self, dataset: &str, input: &str) -> Result<()> {
        let mut file = std::fs::File::open(input)
            .context("Failed to open input file")?;

        let mut cmd = Command::new("zfs")
            .args(["receive", dataset])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .context("Failed to run zfs receive")?;

        if let Some(ref mut stdin) = cmd.stdin {
            use std::io::{Read, Write};
            let mut buffer = Vec::new();
            file.read_to_end(&mut buffer)?;
            stdin.write_all(&buffer)?;
        }

        let status = cmd.wait()?;
        if !status.success() {
            anyhow::bail!("zfs receive failed");
        }
        Ok(())
    }

    pub fn hold_snapshot(&self, snapshot: &str, tag: &str) -> Result<()> {
        let output = Command::new("zfs")
            .args(["hold", tag, snapshot])
            .output()
            .context("Failed to run zfs hold")?;

        if !output.status.success() {
            anyhow::bail!("zfs hold failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn release_snapshot(&self, snapshot: &str, tag: &str) -> Result<()> {
        let output = Command::new("zfs")
            .args(["release", tag, snapshot])
            .output()
            .context("Failed to run zfs release")?;

        if !output.status.success() {
            anyhow::bail!("zfs release failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }
}

impl fmt::Display for ZfsSnapshot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:<60} {:<10} {:<10} {} {}", self.name, self.used, self.refer, self.creation, self.holds.join(","))
    }
}

use std::fmt;