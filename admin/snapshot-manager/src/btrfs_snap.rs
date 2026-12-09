use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BtrfsSnapshot {
    pub path: String,
    pub id: u64,
    pub gen: u64,
    pub top_level: u64,
    pub otime: u64,
    pub parent_uuid: String,
    pub received_uuid: String,
    pub readonly: bool,
}

pub struct BtrfsSnapshotManager;

impl BtrfsSnapshotManager {
    pub fn new() -> Self {
        Self
    }

    pub fn create_snapshot(&self, path: &str, name: &str, readonly: bool) -> Result<()> {
        let full_path = format!("{}/{}", path.trim_end_matches('/'), name);
        let mut args = vec!["subvolume", "snapshot"];
        
        if readonly {
            args.push("-r");
        }
        
        args.extend([path, &full_path]);

        let output = Command::new("btrfs")
            .args(&args)
            .output()
            .context("Failed to run btrfs subvolume snapshot")?;

        if !output.status.success() {
            anyhow::bail!("btrfs snapshot failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn delete_snapshot(&self, path: &str) -> Result<()> {
        let output = Command::new("btrfs")
            .args(["subvolume", "delete", path])
            .output()
            .context("Failed to run btrfs subvolume delete")?;

        if !output.status.success() {
            anyhow::bail!("btrfs subvolume delete failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn list_snapshots(&self, path: &str) -> Result<Vec<BtrfsSnapshot>> {
        let output = Command::new("btrfs")
            .args(["subvolume", "list", "-t", path])
            .output()
            .context("Failed to run btrfs subvolume list")?;

        if !output.status.success() {
            anyhow::bail!("btrfs subvolume list failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut snapshots = Vec::new();

        for line in stdout.lines() {
            // ID 257 gen 0 top level 5 path @
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 7 && parts[0] == "ID" {
                snapshots.push(BtrfsSnapshot {
                    path: parts[8..].join(" "),
                    id: parts[1].parse().unwrap_or(0),
                    gen: parts[3].parse().unwrap_or(0),
                    top_level: parts[6].parse().unwrap_or(0),
                    otime: 0,
                    parent_uuid: String::new(),
                    received_uuid: String::new(),
                    readonly: false,
                });
            }
        }

        Ok(snapshots)
    }

    pub fn rollback_snapshot(&self, snapshot_path: &str) -> Result<()> {
        // For btrfs, rollback is typically done by:
        // 1. Creating a read-only snapshot of current state
        // 2. Deleting current subvolume
        // 3. Creating a read-write snapshot from the backup
        
        // This is a simplified version - in practice you'd want more safety checks
        let output = Command::new("btrfs")
            .args(["subvolume", "set-default", snapshot_path])
            .output()
            .context("Failed to run btrfs subvolume set-default")?;

        if !output.status.success() {
            anyhow::bail!("btrfs set-default failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn get_snapshot_info(&self, path: &str) -> Result<String> {
        let output = Command::new("btrfs")
            .args(["subvolume", "show", path])
            .output()
            .context("Failed to run btrfs subvolume show")?;

        if !output.status.success() {
            anyhow::bail!("btrfs subvolume show failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }

    pub fn send_snapshot(&self, path: &str, output: &str) -> Result<()> {
        let mut cmd = Command::new("btrfs")
            .args(["send", path])
            .stdout(std::process::Stdio::piped())
            .spawn()
            .context("Failed to run btrfs send")?;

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
            anyhow::bail!("btrfs send failed");
        }
        Ok(())
    }

    pub fn receive_snapshot(&self, path: &str, input: &str) -> Result<()> {
        let mut file = std::fs::File::open(input)
            .context("Failed to open input file")?;

        let mut cmd = Command::new("btrfs")
            .args(["receive", path])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .context("Failed to run btrfs receive")?;

        if let Some(ref mut stdin) = cmd.stdin {
            use std::io::{Read, Write};
            let mut buffer = Vec::new();
            file.read_to_end(&mut buffer)?;
            stdin.write_all(&buffer)?;
        }

        let status = cmd.wait()?;
        if !status.success() {
            anyhow::bail!("btrfs receive failed");
        }
        Ok(())
    }
}

impl fmt::Display for BtrfsSnapshot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ID {:<8} gen {:<8} top level {:<8} path {}", self.id, self.gen, self.top_level, self.path)
    }
}

use std::fmt;