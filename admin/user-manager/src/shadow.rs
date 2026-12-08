use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShadowEntry {
    pub username: String,
    pub password_hash: String,
    pub last_change: i64, // Days since epoch
    pub min_days: i64,
    pub max_days: i64,
    pub warn_days: i64,
    pub inactive_days: i64,
    pub expire_date: i64, // Days since epoch
    pub reserved: String,
}

pub struct ShadowManager;

impl ShadowManager {
    pub fn new() -> Self {
        Self
    }

    pub fn list_entries(&self) -> Result<Vec<ShadowEntry>> {
        let content = fs::read_to_string("/etc/shadow")?;
        let mut entries = Vec::new();
        
        for line in content.lines() {
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            
            let parts: Vec<&str> = line.split(':').collect();
            if parts.len() >= 9 {
                entries.push(ShadowEntry {
                    username: parts[0].to_string(),
                    password_hash: parts[1].to_string(),
                    last_change: parts[2].parse().unwrap_or(0),
                    min_days: parts[3].parse().unwrap_or(0),
                    max_days: parts[4].parse().unwrap_or(99999),
                    warn_days: parts[5].parse().unwrap_or(7),
                    inactive_days: parts[6].parse().unwrap_or(-1),
                    expire_date: parts[7].parse().unwrap_or(-1),
                    reserved: parts[8].to_string(),
                });
            }
        }
        
        Ok(entries)
    }

    pub fn get_entry(&self, username: &str) -> Result<ShadowEntry> {
        let content = fs::read_to_string("/etc/shadow")?;
        
        for line in content.lines() {
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            
            let parts: Vec<&str> = line.split(':').collect();
            if parts.len() >= 9 && parts[0] == username {
                return Ok(ShadowEntry {
                    username: parts[0].to_string(),
                    password_hash: parts[1].to_string(),
                    last_change: parts[2].parse().unwrap_or(0),
                    min_days: parts[3].parse().unwrap_or(0),
                    max_days: parts[4].parse().unwrap_or(99999),
                    warn_days: parts[5].parse().unwrap_or(7),
                    inactive_days: parts[6].parse().unwrap_or(-1),
                    expire_date: parts[7].parse().unwrap_or(-1),
                    reserved: parts[8].to_string(),
                });
            }
        }
        
        anyhow::bail!("Shadow entry for '{}' not found", username);
    }

    pub fn set_password_expiry(&self, username: &str, max_days: i64, warn_days: i64, inactive_days: i64) -> Result<()> {
        let mut args = vec!["chage"];
        
        if max_days >= 0 {
            args.extend(["-M", &max_days.to_string()]);
        }
        
        if warn_days >= 0 {
            args.extend(["-W", &warn_days.to_string()]);
        }
        
        if inactive_days >= 0 {
            args.extend(["-I", &inactive_days.to_string()]);
        }
        
        args.push(username);

        let output = Command::new(args[0])
            .args(&args[1..])
            .output()
            .context("Failed to run chage")?;

        if !output.status.success() {
            anyhow::bail!("chage failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(())
    }

    pub fn set_account_expiry(&self, username: &str, expire_date: Option<&str>) -> Result<()> {
        let mut args = vec!["chage"];
        
        if let Some(date) = expire_date {
            args.extend(["-E", date]);
        } else {
            args.extend(["-E", "-1"]); // Never expire
        }
        
        args.push(username);

        let output = Command::new(args[0])
            .args(&args[1..])
            .output()
            .context("Failed to run chage")?;

        if !output.status.success() {
            anyhow::bail!("chage failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(())
    }

    pub fn lock_account(&self, username: &str) -> Result<()> {
        let output = Command::new("usermod")
            .args(["-L", username])
            .output()
            .context("Failed to run usermod")?;

        if !output.status.success() {
            anyhow::bail!("usermod -L failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(())
    }

    pub fn unlock_account(&self, username: &str) -> Result<()> {
        let output = Command::new("usermod")
            .args(["-U", username])
            .output()
            .context("Failed to run usermod")?;

        if !output.status.success() {
            anyhow::bail!("usermod -U failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(())
    }
}

impl ShadowEntry {
    pub fn is_locked(&self) -> bool {
        self.password_hash.starts_with('!') || self.password_hash.starts_with('*')
    }

    pub fn has_password(&self) -> bool {
        !self.password_hash.is_empty() && !self.is_locked()
    }

    pub fn days_since_last_change(&self) -> i64 {
        let now = chrono::Utc::now().timestamp() / 86400;
        now - self.last_change
    }

    pub fn is_expired(&self) -> bool {
        if self.expire_date <= 0 {
            return false;
        }
        let now = chrono::Utc::now().timestamp() / 86400;
        now > self.expire_date
    }

    pub fn password_expired(&self) -> bool {
        if self.max_days <= 0 {
            return false;
        }
        self.days_since_last_change() > self.max_days
    }
}

use chrono;