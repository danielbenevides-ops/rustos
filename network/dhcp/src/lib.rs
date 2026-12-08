//! RustOS DHCP Service - Pure Rust DHCP server/client implementation
//! Supports ISC DHCP, Kea, and dnsmasq-compatible configurations

mod server;
mod client;
mod config;
mod lease;
mod options;
mod error;
mod runit;

pub use server::DhcpServer;
pub use client::DhcpClient;
pub use config::{DhcpConfig, ServerConfig, ClientConfig, SubnetConfig, PoolConfig, HostConfig};
pub use lease::{Lease, LeaseState, LeaseDatabase};
pub use options::{DhcpOption, OptionCode, OptionDefinition};
pub use error::{DhcpError, Result};
pub use runit::{DhcpRunitService, create_runit_service};

use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{info, error, warn};

/// Main DHCP service manager
pub struct DhcpService {
    config: Arc<RwLock<DhcpConfig>>,
    server: Option<DhcpServer>,
    client: Option<DhcpClient>,
    lease_db: Arc<LeaseDatabase>,
}

impl DhcpService {
    pub fn new(config: DhcpConfig) -> Result<Self> {
        let lease_db = Arc::new(LeaseDatabase::new(&config.database_path)?);
        
        let server = if config.server.enabled {
            Some(DhcpServer::new(config.server.clone(), lease_db.clone())?)
        } else {
            None
        };
        
        let client = if config.client.enabled {
            Some(DhcpClient::new(config.client.clone())?)
        } else {
            None
        };

        Ok(Self {
            config: Arc::new(RwLock::new(config)),
            server,
            client,
            lease_db,
        })
    }

    pub async fn start(&mut self) -> Result<()> {
        info!("Starting DHCP service");
        
        if let Some(server) = &mut self.server {
            server.start().await?;
            info!("DHCP server started on {}", server.bind_address());
        }
        
        if let Some(client) = &mut self.client {
            client.start().await?;
            info!("DHCP client started on {}", client.interface());
        }

        Ok(())
    }

    pub async fn stop(&mut self) -> Result<()> {
        info!("Stopping DHCP service");
        
        if let Some(server) = &mut self.server {
            server.stop().await?;
        }
        
        if let Some(client) = &mut self.client {
            client.stop().await?;
        }

        Ok(())
    }

    pub async fn reload(&mut self) -> Result<()> {
        info!("Reloading DHCP configuration");
        let config = self.config.read().await.clone();
        
        if let Some(server) = &mut self.server {
            server.reload(config.server.clone()).await?;
        }
        
        if let Some(client) = &mut self.client {
            client.reload(config.client.clone()).await?;
        }

        Ok(())
    }

    pub fn lease_database(&self) -> Arc<LeaseDatabase> {
        self.lease_db.clone()
    }

    /// Health check for runit supervision
    pub async fn health_check(&self) -> HealthStatus {
        let mut status = HealthStatus::healthy();
        
        if let Some(server) = &self.server {
            if !server.is_running().await {
                status.add_check("server", false, "DHCP server not running");
            } else {
                status.add_check("server", true, "DHCP server running");
            }
        }
        
        if let Some(client) = &self.client {
            if !client.is_running().await {
                status.add_check("client", false, "DHCP client not running");
            } else {
                status.add_check("client", true, "DHCP client running");
            }
        }

        // Check lease database
        if let Err(e) = self.lease_db.health_check().await {
            status.add_check("lease_db", false, &format!("Lease DB error: {}", e));
        } else {
            status.add_check("lease_db", true, "Lease database healthy");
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