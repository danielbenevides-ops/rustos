use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallConfig {
    pub dry_run: bool,
    pub efi: bool,
    pub partition_layout: String,
    pub root_password: Option<String>,
    pub users: Vec<UserConfig>,
    pub hostname: String,
    pub timezone: String,
    pub locale: String,
    pub keymap: String,
    pub packages: Vec<String>,
    pub services: Vec<String>,
    pub network: NetworkConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserConfig {
    pub username: String,
    pub password: Option<String>,
    pub sudo: bool,
    pub groups: Vec<String>,
    pub shell: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkConfig {
    pub dhcp: bool,
    pub static_ip: Option<String>,
    pub gateway: Option<String>,
    pub dns: Vec<String>,
    pub hostname: String,
}

impl Default for UserConfig {
    fn default() -> Self {
        Self {
            username: String::new(),
            password: None,
            sudo: true,
            groups: vec!["wheel".to_string()],
            shell: "/bin/bash".to_string(),
        }
    }
}

impl Default for NetworkConfig {
    fn default() -> Self {
        Self {
            dhcp: true,
            static_ip: None,
            gateway: None,
            dns: vec!["8.8.8.8".to_string(), "1.1.1.1".to_string()],
            hostname: "rustos".to_string(),
        }
    }
}

impl Default for InstallConfig {
    fn default() -> Self {
        Self {
            dry_run: false,
            efi: true,
            partition_layout: "default".to_string(),
            root_password: None,
            users: Vec::new(),
            hostname: "rustos".to_string(),
            timezone: "UTC".to_string(),
            locale: "en_US.UTF-8".to_string(),
            keymap: "us".to_string(),
            packages: vec![
                "base-system".to_string(),
                "vim".to_string(),
                "networkmanager".to_string(),
                "sudo".to_string(),
            ],
            services: vec![
                "NetworkManager".to_string(),
                "sshd".to_string(),
            ],
            network: NetworkConfig::default(),
        }
    }
}

impl InstallConfig {
    pub fn load(path: &Path) -> Result<Self> {
        let content = fs::read_to_string(path)?;
        let config: InstallConfig = toml::from_str(&content)?;
        Ok(config)
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let content = toml::to_string_pretty(self)?;
        fs::write(path, content)?;
        Ok(())
    }
}