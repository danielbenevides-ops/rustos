//! dhcpcd - DHCP client daemon in Rust
//! 
//! This is a faithful reimplementation of dhcpcd (DHCP client daemon) in pure Rust.
//! It supports DHCPv4, DHCPv6, IPv4LL (APIPA), NDP, and privilege separation.

pub mod config;
pub mod dhcpv4;
pub mod dhcpv6;
pub mod hook;
pub mod interface;
pub mod ipv4ll;
pub mod ndp;
pub mod packet;
pub mod privsep;
pub mod state;

use config::Config;
use interface::InterfaceManager;
use privsep::Privsep;
use state::DaemonState;

/// Main daemon structure
pub struct DhcpcdDaemon {
    config: Config,
    iface_mgr: InterfaceManager,
    privsep: Privsep,
    state: DaemonState,
}

impl DhcpcdDaemon {
    /// Create a new dhcpcd daemon instance
    pub async fn new(config_path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let config = Config::load(config_path)?;
        let privsep = Privsep::new()?;
        let iface_mgr = InterfaceManager::new(config.clone()).await?;
        let state = DaemonState::new(config.clone(), std::sync::Arc::new(iface_mgr.clone()));
        
        Ok(Self {
            config,
            iface_mgr,
            privsep,
            state,
        })
    }

    /// Run the daemon
    pub async fn run(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        // Drop privileges after socket setup
        self.privsep.drop_privileges()?;
        
        // Main event loop would go here
        // For now, just return success
        Ok(())
    }

    /// Get the daemon state
    pub fn state(&self) -> &DaemonState {
        &self.state
    }

    /// Get the configuration
    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Get the interface manager
    pub fn interface_manager(&self) -> &InterfaceManager {
        &self.iface_mgr
    }
}

/// Version information
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_version() {
        assert!(!VERSION.is_empty());
    }
}