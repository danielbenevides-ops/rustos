use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeldPackage {
    pub name: String,
    pub version: String,
    pub reason: String,
    pub date: String,
}

pub struct HoldManager;

impl HoldManager {
    pub fn new() -> Self {
        Self
    }

    pub fn hold_package(&self, package: &str) -> Result<()> {
        let output = Command::new("xbps-pkgdb")
            .args(["-m", "hold", package])
            .output()
            .context("Failed to run xbps-pkgdb")?;

        if !output.status.success() {
            anyhow::bail!("xbps-pkgdb hold failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn unhold_package(&self, package: &str) -> Result<()> {
        let output = Command::new("xbps-pkgdb")
            .args(["-m", "unhold", package])
            .output()
            .context("Failed to run xbps-pkgdb")?;

        if !output.status.success() {
            anyhow::bail!("xbps-pkgdb unhold failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn list_held(&self) -> Result<Vec<HeldPackage>> {
        let output = Command::new("xbps-query")
            .args(["-H"])
            .output()
            .context("Failed to run xbps-query")?;

        if !output.status.success() {
            anyhow::bail!("xbps-query -H failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut held = Vec::new();

        for line in stdout.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2 {
                held.push(HeldPackage {
                    name: parts[0].to_string(),
                    version: parts[1].to_string(),
                    reason: "manual".to_string(),
                    date: chrono::Local::now().format("%Y-%m-%d").to_string(),
                });
            }
        }

        Ok(held)
    }

    pub fn clear_holds(&self) -> Result<()> {
        let held = self.list_held()?;
        for pkg in held {
            self.unhold_package(&pkg.name)?;
        }
        Ok(())
    }

    pub fn is_held(&self, package: &str) -> Result<bool> {
        let held = self.list_held()?;
        Ok(held.iter().any(|p| p.name == package))
    }
}

impl fmt::Display for HeldPackage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:<40} {:<20} {}", self.name, self.version, self.reason)
    }
}

use std::fmt;
use chrono;