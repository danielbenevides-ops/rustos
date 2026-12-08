//! RustOS firewalld - Pure Rust dynamic firewall management
//! firewalld-compatible with zones, services, rich rules

mod zones;
mod services;
mod rules;
mod config;
mod runtime;
mod dbus;
mod runit;

pub use zones::{Zone, ZoneConfig, PredefinedZone, ZoneTarget};
pub use services::{Service, ServiceConfig, PredefinedService, PortProtocol};
pub use rules::{RichRule, RuleAction, RuleFamily, RuleElement};
pub use config::{FirewalldConfig, ZoneConfig as ConfigZoneConfig, ServiceConfig as ConfigServiceConfig};
pub use runtime::{FirewallRuntime, RuntimeZone, RuntimeRule};
pub use dbus::{FirewalldDbus, DbusInterface};
pub use error::{FirewalldError, Result};
pub use runit::{FirewalldRunitService, create_runit_service};

use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{info, error, warn};

/// Main firewalld service manager
pub struct FirewalldService {
    config: Arc<RwLock<FirewalldConfig>>,
    runtime: Arc<FirewallRuntime>,
    dbus: Option<FirewalldDbus>,
}

impl FirewalldService {
    pub fn new(config: FirewalldConfig) -> Result<Self> {
        let runtime = Arc::new(FirewallRuntime::new(config.clone())?);
        
        let dbus = if config.dbus_enabled {
            Some(FirewalldDbus::new(runtime.clone())?)
        } else {
            None
        };

        Ok(Self {
            config: Arc::new(RwLock::new(config)),
            runtime,
            dbus,
        })
    }

    pub async fn start(&mut self) -> Result<()> {
        info!("Starting firewalld service");
        
        // Apply initial configuration
        self.runtime.apply_config().await?;
        
        // Start D-Bus interface
        if let Some(dbus) = &mut self.dbus {
            dbus.start().await?;
            info!("firewalld D-Bus interface started");
        }

        info!("firewalld service started with {} zones", self.runtime.zones().len());
        Ok(())
    }

    pub async fn stop(&mut self) -> Result<()> {
        info!("Stopping firewalld service");
        
        if let Some(dbus) = &mut self.dbus {
            dbus.stop().await?;
        }
        
        // Optionally revert to default zone
        if self.config.read().await.revert_on_stop {
            self.runtime.revert_to_default().await?;
        }

        Ok(())
    }

    pub async fn reload(&mut self) -> Result<()> {
        info!("Reloading firewalld configuration");
        let config = self.config.read().await.clone();
        self.runtime.reload(config).await?;
        
        if let Some(dbus) = &self.dbus {
            dbus.reload().await?;
        }

        Ok(())
    }

    /// Get runtime reference for direct manipulation
    pub fn runtime(&self) -> Arc<FirewallRuntime> {
        self.runtime.clone()
    }

    /// Health check for runit supervision
    pub async fn health_check(&self) -> HealthStatus {
        let mut status = HealthStatus::healthy();
        
        // Check nftables backend
        if let Err(e) = self.runtime.health_check().await {
            status.add_check("nftables", false, &format!("nftables error: {}", e));
        } else {
            status.add_check("nftables", true, "nftables backend healthy");
        }
        
        // Check D-Bus
        if let Some(dbus) = &self.dbus {
            if dbus.is_connected().await {
                status.add_check("dbus", true, "D-Bus connected");
            } else {
                status.add_check("dbus", false, "D-Bus disconnected");
            }
        }

        // Check zones loaded
        let zones = self.runtime.zones();
        if zones.is_empty() {
            status.add_check("zones", false, "No zones loaded");
        } else {
            status.add_check("zones", true, &format!("{} zones loaded", zones.len()));
        }

        status
    }
}

/// Health status for runit supervision
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct HealthStatus {
    pub healthy: bool,
    pub checks: Vec<HealthCheck>,
    pub timestamp: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct HealthCheck {
    pub name: String,
    pub healthy: bool,
    pub message: String,
}

impl HealthStatus {
    pub fn healthy() -> Self {
        Self {
            healthy: true,
            checks: Vec::new(),
            timestamp: chrono::Utc::now(),
        }
    }

    pub fn add_check(&mut self, name: &str, healthy: bool, message: &str) {
        self.checks.push(HealthCheck {
            name: name.to_string(),
            healthy,
            message: message.to_string(),
        });
        if !healthy {
            self.healthy = false;
        }
    }
}