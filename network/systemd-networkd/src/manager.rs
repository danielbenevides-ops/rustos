//! Main manager for systemd-networkd compatible daemon

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use crate::{Error, Result};
use crate::config::NetworkdConfig;
use crate::parser::ConfigParser;
use crate::link::LinkManager;
use crate::netdev::NetdevManager;
use crate::network::NetworkManager;

/// Main networkd manager
pub struct NetworkdManager {
    config: Arc<RwLock<NetworkdConfig>>,
    parser: ConfigParser,
    link_manager: LinkManager,
    netdev_manager: NetdevManager,
    network_manager: NetworkManager,
    running: bool,
}

impl NetworkdManager {
    pub fn new(config_dirs: Vec<PathBuf>) -> Result<Self> {
        let parser = ConfigParser::new().with_dirs(config_dirs);
        let config = parser.parse_all()?;

        Ok(Self {
            config: Arc::new(RwLock::new(config)),
            parser,
            link_manager: LinkManager::new(),
            netdev_manager: NetdevManager::new(),
            network_manager: NetworkManager::new(),
            running: false,
        })
    }

    /// Initialize and apply all configurations
    pub async fn initialize(&mut self) -> Result<()> {
        let config = self.config.read().unwrap().clone();

        // 1. Apply .link configurations (udev rules)
        self.apply_links().await?;

        // 2. Create virtual devices from .netdev
        self.create_netdevs().await?;

        // 3. Apply .network configurations
        self.apply_networks().await?;

        self.running = true;
        Ok(())
    }

    /// Apply all link configurations
    async fn apply_links(&mut self) -> Result<()> {
        // In real implementation, would hook into udev events
        // For now, apply to existing interfaces
        let config = self.config.read().unwrap().clone();
        
        // Get all interfaces
        let interfaces = self.get_all_interfaces()?;
        
        for interface in interfaces {
            for (_, link_config) in &config.links {
                if self.link_manager.apply_link(&interface, link_config).is_ok() {
                    // Applied successfully
                }
            }
        }
        Ok(())
    }

    /// Create all virtual devices
    async fn create_netdevs(&mut self) -> Result<()> {
        let config = self.config.read().unwrap().clone();
        
        for (_, netdev_config) in &config.netdevs {
            if let Err(e) = self.netdev_manager.create_device(netdev_config) {
                log::warn!("Failed to create netdev: {}", e);
            }
        }
        Ok(())
    }

    /// Apply all network configurations
    async fn apply_networks(&mut self) -> Result<()> {
        let config = self.config.read().unwrap().clone();
        
        let interfaces = self.get_all_interfaces()?;
        
        for interface in interfaces {
            for (_, network_config) in &config.networks {
                if let Err(e) = self.network_manager.apply_network(&interface, network_config).await {
                    log::warn!("Failed to apply network config to {}: {}", interface, e);
                }
            }
        }
        Ok(())
    }

    /// Get all network interfaces
    fn get_all_interfaces(&self) -> Result<Vec<String>> {
        let mut interfaces = Vec::new();
        let sys_net = std::path::Path::new("/sys/class/net");
        
        if let Ok(entries) = std::fs::read_dir(sys_net) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name != "lo" { // Skip loopback for now
                    interfaces.push(name);
                }
            }
        }
        Ok(interfaces)
    }

    /// Reload configuration
    pub async fn reload(&mut self) -> Result<()> {
        // Re-parse config
        let new_config = self.parser.parse_all()?;
        *self.config.write().unwrap() = new_config;
        
        // Re-apply
        self.apply_links().await?;
        self.create_netdevs().await?;
        self.apply_networks().await?;
        
        Ok(())
    }

    /// Handle interface added
    pub async fn handle_interface_added(&mut self, interface: &str) -> Result<()> {
        let config = self.config.read().unwrap().clone();
        
        // Apply link configs
        for (_, link_config) in &config.links {
            let _ = self.link_manager.apply_link(interface, link_config);
        }
        
        // Apply network configs
        for (_, network_config) in &config.networks {
            let _ = self.network_manager.apply_network(interface, network_config).await;
        }
        
        Ok(())
    }

    /// Handle interface removed
    pub async fn handle_interface_removed(&mut self, interface: &str) -> Result<()> {
        self.network_manager.remove_network(interface).await?;
        Ok(())
    }

    /// Get current configuration
    pub fn get_config(&self) -> NetworkdConfig {
        self.config.read().unwrap().clone()
    }

    /// Update configuration
    pub fn update_config(&mut self, config: NetworkdConfig) {
        *self.config.write().unwrap() = config;
    }

    /// Start watching for config changes
    pub async fn watch_config(&mut self) -> Result<()> {
        let manager = self.clone_for_watch();
        self.parser.watch(move || {
            let _ = manager.reload();
        }).await
    }

    fn clone_for_watch(&self) -> NetworkdManager {
        Self {
            config: self.config.clone(),
            parser: ConfigParser::new(),
            link_manager: LinkManager::new(),
            netdev_manager: NetdevManager::new(),
            network_manager: NetworkManager::new(),
            running: self.running,
        }
    }

    pub fn is_running(&self) -> bool {
        self.running
    }
}

impl Clone for NetworkdManager {
    fn clone(&self) -> Self {
        Self {
            config: self.config.clone(),
            parser: ConfigParser::new(),
            link_manager: LinkManager::new(),
            netdev_manager: NetdevManager::new(),
            network_manager: NetworkManager::new(),
            running: self.running,
        }
    }
}