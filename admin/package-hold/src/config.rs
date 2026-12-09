use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PackageHoldConfig {
    pub auto_hold_kernels: bool,
    pub auto_hold_critical: bool,
    pub hold_patterns: Vec<String>,
    pub upgrade_schedule: Option<String>,
    pub notify_upgrades: bool,
    pub dry_run_default: bool,
    pub max_history_entries: usize,
    pub custom_repos: HashMap<String, String>,
}

pub struct ConfigManager;

impl ConfigManager {
    pub fn new() -> Self {
        Self
    }

    fn config_path(&self) -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("rustos-admin")
            .join("package-hold.toml")
    }

    pub fn get_config(&self) -> Result<PackageHoldConfig> {
        let path = self.config_path();
        if !path.exists() {
            return Ok(PackageHoldConfig::default());
        }
        
        let content = fs::read_to_string(&path)?;
        let config: PackageHoldConfig = toml::from_str(&content)?;
        Ok(config)
    }

    pub fn set_config(&self, key: &str, value: &str) -> Result<()> {
        let mut config = self.get_config()?;
        
        match key {
            "auto_hold_kernels" => config.auto_hold_kernels = value.parse()?,
            "auto_hold_critical" => config.auto_hold_critical = value.parse()?,
            "upgrade_schedule" => config.upgrade_schedule = Some(value.to_string()),
            "notify_upgrades" => config.notify_upgrades = value.parse()?,
            "dry_run_default" => config.dry_run_default = value.parse()?,
            "max_history_entries" => config.max_history_entries = value.parse()?,
            _ if key.starts_with("hold_patterns.") => {
                let idx = key.strip_prefix("hold_patterns.").unwrap().parse::<usize>()?;
                if idx < config.hold_patterns.len() {
                    config.hold_patterns[idx] = value.to_string();
                } else {
                    config.hold_patterns.push(value.to_string());
                }
            }
            _ if key.starts_with("custom_repos.") => {
                let repo = key.strip_prefix("custom_repos.").unwrap();
                config.custom_repos.insert(repo.to_string(), value.to_string());
            }
            _ => anyhow::bail!("Unknown config key: {}", key),
        }
        
        self.save_config(&config)
    }

    pub fn get_config_value(&self, key: &str) -> Result<Option<String>> {
        let config = self.get_config()?;
        
        let value = match key {
            "auto_hold_kernels" => Some(config.auto_hold_kernels.to_string()),
            "auto_hold_critical" => Some(config.auto_hold_critical.to_string()),
            "upgrade_schedule" => config.upgrade_schedule,
            "notify_upgrades" => Some(config.notify_upgrades.to_string()),
            "dry_run_default" => Some(config.dry_run_default.to_string()),
            "max_history_entries" => Some(config.max_history_entries.to_string()),
            _ if key.starts_with("hold_patterns.") => {
                let idx = key.strip_prefix("hold_patterns.").unwrap().parse::<usize>()?;
                config.hold_patterns.get(idx).cloned()
            }
            _ if key.starts_with("custom_repos.") => {
                let repo = key.strip_prefix("custom_repos.").unwrap();
                config.custom_repos.get(repo).cloned()
            }
            _ => None,
        };
        
        Ok(value)
    }

    pub fn edit_config(&self) -> Result<()> {
        let path = self.config_path();
        std::fs::create_dir_all(path.parent().unwrap())?;
        
        if !path.exists() {
            let default = PackageHoldConfig::default();
            fs::write(&path, toml::to_string_pretty(&default)?)?;
        }
        
        let editor = std::env::var("EDITOR").unwrap_or_else(|_| "vi".to_string());
        let output = std::process::Command::new(editor)
            .arg(&path)
            .status()
            .context("Failed to run editor")?;
        
        if !output.success() {
            anyhow::bail!("Editor exited with error");
        }
        
        Ok(())
    }

    fn save_config(&self, config: &PackageHoldConfig) -> Result<()> {
        let path = self.config_path();
        std::fs::create_dir_all(path.parent().unwrap())?;
        fs::write(&path, toml::to_string_pretty(config)?)?;
        Ok(())
    }
}

use dirs;
use toml;