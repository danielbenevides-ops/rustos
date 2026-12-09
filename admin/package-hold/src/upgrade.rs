use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpgradablePackage {
    pub name: String,
    pub current_version: String,
    pub new_version: String,
    pub repo: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpgradeHistoryEntry {
    pub date: String,
    pub action: String,
    pub packages: Vec<String>,
    pub success: bool,
    pub output: String,
}

pub struct UpgradeManager;

impl UpgradeManager {
    pub fn new() -> Self {
        Self
    }

    pub fn check_upgrades(&self) -> Result<Vec<UpgradablePackage>> {
        let output = Command::new("xbps-install")
            .args(["-nu"])
            .output()
            .context("Failed to run xbps-install")?;

        if !output.status.success() {
            anyhow::bail!("xbps-install -nu failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut upgradable = Vec::new();

        for line in stdout.lines() {
            // Format: package-version -> new-version [repo] size
            if let Some(arrow_pos) = line.find("->") {
                let before = &line[..arrow_pos].trim();
                let after = &line[arrow_pos+2..].trim();
                
                let before_parts: Vec<&str> = before.rsplitn(2, '-').collect();
                let after_parts: Vec<&str> = after.split_whitespace().collect();
                
                if before_parts.len() >= 2 && !after_parts.is_empty() {
                    let name = before_parts[1].to_string();
                    let current_version = before_parts[0].to_string();
                    let new_version = after_parts[0].to_string();
                    let repo = after_parts.get(1).unwrap_or(&"").trim_matches(|c| c == '[' || c == ']').to_string();
                    let size = after_parts.get(2).and_then(|s| self.parse_size(s)).unwrap_or(0);
                    
                    upgradable.push(UpgradablePackage {
                        name,
                        current_version,
                        new_version,
                        repo,
                        size,
                    });
                }
            }
        }

        Ok(upgradable)
    }

    fn parse_size(&self, s: &str) -> Option<u64> {
        let s = s.trim_matches(|c| c == '(' || c == ')');
        let parts: Vec<&str> = s.split_whitespace().collect();
        if parts.is_empty() { return None; }
        let num = parts[0].parse::<f64>().ok()?;
        if parts.len() > 1 {
            match parts[1].to_lowercase().as_str() {
                "kb" | "kib" => Some((num * 1024.0) as u64),
                "mb" | "mib" => Some((num * 1024.0 * 1024.0) as u64),
                "gb" | "gib" => Some((num * 1024.0 * 1024.0 * 1024.0) as u64),
                _ => Some(num as u64),
            }
        } else {
            Some(num as u64)
        }
    }

    pub async fn upgrade_all(&self, dry_run: bool, yes: bool) -> Result<()> {
        let mut args = vec!["xbps-install"];
        
        if dry_run {
            args.push("-n");
        }
        
        if yes {
            args.push("-y");
        }
        
        args.push("-u");

        let output = Command::new(args[0])
            .args(&args[1..])
            .output()
            .context("Failed to run xbps-install")?;

        if !output.status.success() {
            anyhow::bail!("xbps-install -u failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        self.record_history("upgrade_all", &[], output.status.success(), &String::from_utf8_lossy(&output.stdout)).await?;
        
        println!("{}", String::from_utf8_lossy(&output.stdout));
        Ok(())
    }

    pub async fn upgrade_packages(&self, packages: &[String], dry_run: bool) -> Result<()> {
        let mut args = vec!["xbps-install"];
        
        if dry_run {
            args.push("-n");
        }
        
        args.extend(packages.iter().map(|s| s.as_str()));

        let output = Command::new(args[0])
            .args(&args[1..])
            .output()
            .context("Failed to run xbps-install")?;

        if !output.status.success() {
            anyhow::bail!("xbps-install failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        self.record_history("upgrade_packages", packages, output.status.success(), &String::from_utf8_lossy(&output.stdout)).await?;
        
        println!("{}", String::from_utf8_lossy(&output.stdout));
        Ok(())
    }

    pub fn get_history(&self) -> Result<Vec<UpgradeHistoryEntry>> {
        let history_file = dirs::data_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("."))
            .join("rustos-admin")
            .join("upgrade-history.json");
        
        if !history_file.exists() {
            return Ok(Vec::new());
        }
        
        let content = std::fs::read_to_string(&history_file)?;
        let history: Vec<UpgradeHistoryEntry> = serde_json::from_str(&content)?;
        Ok(history)
    }

    async fn record_history(&self, action: &str, packages: &[String], success: bool, output: &str) -> Result<()> {
        let mut history = self.get_history()?;
        
        let entry = UpgradeHistoryEntry {
            date: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            action: action.to_string(),
            packages: packages.to_vec(),
            success,
            output: output.to_string(),
        };
        
        history.push(entry);
        
        // Keep only last 100 entries
        if history.len() > 100 {
            history = history.split_off(history.len() - 100);
        }
        
        let history_file = dirs::data_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("."))
            .join("rustos-admin")
            .join("upgrade-history.json");
        
        std::fs::create_dir_all(history_file.parent().unwrap())?;
        std::fs::write(history_file, serde_json::to_string_pretty(&history)?)?;
        
        Ok(())
    }

    pub fn rollback(&self) -> Result<()> {
        // This would require snapshot/rollback support
        anyhow::bail!("Rollback requires snapshot support. Use snapshot-manager instead.");
    }
}

impl fmt::Display for UpgradablePackage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:<40} {:<20} -> {:<20} [{}] {}", 
            self.name, self.current_version, self.new_version, self.repo, format_bytes(self.size))
    }
}

impl fmt::Display for UpgradeHistoryEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let status = if self.success { "OK" } else { "FAIL" };
        write!(f, "{} [{}] {} packages: {}", self.date, status, self.action, self.packages.join(", "))
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "K", "M", "G", "T", "P"];
    let mut size = bytes as f64;
    let mut unit = 0;
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{:.0}{}", size, UNITS[unit])
    } else {
        format!("{:.1}{}", size, UNITS[unit])
    }
}

use std::fmt;
use chrono;
use dirs;