//! Configuration parser for systemd-networkd compatible files

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::fs;
use crate::{Error, Result};
use crate::config::{NetworkdConfig, LinkConfig, NetdevConfig, NetworkConfig};

/// Configuration parser for .link, .netdev, .network files
pub struct ConfigParser {
    config_dirs: Vec<PathBuf>,
}

impl ConfigParser {
    pub fn new() -> Self {
        Self {
            config_dirs: vec![
                PathBuf::from("/etc/systemd/network"),
                PathBuf::from("/run/systemd/network"),
                PathBuf::from("/usr/lib/systemd/network"),
            ],
        }
    }

    pub fn with_dirs(mut self, dirs: Vec<PathBuf>) -> Self {
        self.config_dirs = dirs;
        self
    }

    /// Parse all configuration files
    pub fn parse_all(&self) -> Result<NetworkdConfig> {
        let mut config = NetworkdConfig::default();

        for dir in &self.config_dirs {
            if !dir.exists() {
                continue;
            }

            self.parse_dir(dir, &mut config)?;
        }

        // Sort by priority (filename)
        self.sort_configs(&mut config);

        Ok(config)
    }

    fn parse_dir(&self, dir: &Path, config: &mut NetworkdConfig) -> Result<()> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();

            if path.is_dir() {
                self.parse_dir(&path, config)?;
            } else if let Some(ext) = path.extension() {
                match ext.to_str() {
                    Some("link") => self.parse_link_file(&path, config)?,
                    Some("netdev") => self.parse_netdev_file(&path, config)?,
                    Some("network") => self.parse_network_file(&path, config)?,
                    _ => {}
                }
            }
        }
        Ok(())
    }

    fn parse_link_file(&self, path: &Path, config: &mut NetworkdConfig) -> Result<()> {
        let content = fs::read_to_string(path)?;
        let link_config: LinkConfig = toml::from_str(&content)
            .map_err(|e| Error::Parser(format!("Failed to parse {}: {}", path.display(), e)))?;

        let name = path.file_stem().unwrap().to_string_lossy().to_string();
        config.links.insert(name, link_config);
        Ok(())
    }

    fn parse_netdev_file(&self, path: &Path, config: &mut NetworkdConfig) -> Result<()> {
        let content = fs::read_to_string(path)?;
        let netdev_config: NetdevConfig = toml::from_str(&content)
            .map_err(|e| Error::Parser(format!("Failed to parse {}: {}", path.display(), e)))?;

        let name = path.file_stem().unwrap().to_string_lossy().to_string();
        config.netdevs.insert(name, netdev_config);
        Ok(())
    }

    fn parse_network_file(&self, path: &Path, config: &mut NetworkdConfig) -> Result<()> {
        let content = fs::read_to_string(path)?;
        let network_config: NetworkConfig = toml::from_str(&content)
            .map_err(|e| Error::Parser(format!("Failed to parse {}: {}", path.display(), e)))?;

        let name = path.file_stem().unwrap().to_string_lossy().to_string();
        config.networks.insert(name, network_config);
        Ok(())
    }

    fn sort_configs(&self, config: &mut NetworkdConfig) {
        // Files are processed in lexical order, later files override earlier
        // systemd-networkd uses lexical ordering of filenames
        // We'll keep the HashMap but note that iteration order matters
    }

    /// Write a link configuration
    pub fn write_link(&self, name: &str, config: &LinkConfig) -> Result<()> {
        let dir = PathBuf::from("/etc/systemd/network");
        fs::create_dir_all(&dir)?;
        let path = dir.join(format!("{}.link", name));
        let content = toml::to_string_pretty(config)?;
        fs::write(path, content)?;
        Ok(())
    }

    /// Write a netdev configuration
    pub fn write_netdev(&self, name: &str, config: &NetdevConfig) -> Result<()> {
        let dir = PathBuf::from("/etc/systemd/network");
        fs::create_dir_all(&dir)?;
        let path = dir.join(format!("{}.netdev", name));
        let content = toml::to_string_pretty(config)?;
        fs::write(path, content)?;
        Ok(())
    }

    /// Write a network configuration
    pub fn write_network(&self, name: &str, config: &NetworkConfig) -> Result<()> {
        let dir = PathBuf::from("/etc/systemd/network");
        fs::create_dir_all(&dir)?;
        let path = dir.join(format!("{}.network", name));
        let content = toml::to_string_pretty(config)?;
        fs::write(path, content)?;
        Ok(())
    }

    /// Remove a configuration file
    pub fn remove_link(&self, name: &str) -> Result<()> {
        for dir in &self.config_dirs {
            let path = dir.join(format!("{}.link", name));
            if path.exists() {
                fs::remove_file(path)?;
            }
        }
        Ok(())
    }

    pub fn remove_netdev(&self, name: &str) -> Result<()> {
        for dir in &self.config_dirs {
            let path = dir.join(format!("{}.netdev", name));
            if path.exists() {
                fs::remove_file(path)?;
            }
        }
        Ok(())
    }

    pub fn remove_network(&self, name: &str) -> Result<()> {
        for dir in &self.config_dirs {
            let path = dir.join(format!("{}.network", name));
            if path.exists() {
                fs::remove_file(path)?;
            }
        }
        Ok(())
    }

    /// Watch for configuration changes
    pub async fn watch(&self, mut callback: impl FnMut() + Send + 'static) -> Result<()> {
        use notify::{Watcher, RecursiveMode, EventKind};

        let (tx, mut rx) = tokio::sync::mpsc::channel(100);

        let mut watcher = notify::recommended_watcher(move |res| {
            if let Ok(event) = res {
                if matches!(event.kind, EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_)) {
                    let _ = tx.blocking_send(());
                }
            }
        })?;

        for dir in &self.config_dirs {
            if dir.exists() {
                watcher.watch(dir, RecursiveMode::Recursive)?;
            }
        }

        tokio::spawn(async move {
            while rx.recv().await.is_some() {
                callback();
            }
        });

        Ok(())
    }
}

impl Default for ConfigParser {
    fn default() -> Self {
        Self::new()
    }
}