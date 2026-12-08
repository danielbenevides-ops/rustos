//! RustOS Tailscale - Pure Rust Tailscale implementation
//! WireGuard-based mesh VPN with coordination server

mod client;
mod config;
mod control;
mod derp;
mod dns;
mod policy;
mod runit;

pub use client::TailscaleClient;
pub use config::{TailscaleConfig, ClientConfig, NetworkConfig, ExitNodeConfig};
pub use control::{ControlClient, ControlMessage, NodeKey, MachineKey};
pub use derp::{DerpClient, DerpRegion, DerpHome};
pub use dns::{MagicDns, DnsConfig, DnsRecord};
pub use policy::{AccessPolicy, Acl, Group, Tag};
pub use error::{TailscaleError, Result};
pub use runit::{TailscaleRunitService, create_runit_service};

use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{info, error, warn};

/// Main Tailscale service manager
pub struct TailscaleService {
    config: Arc<RwLock<TailscaleConfig>>,
    client: Option<TailscaleClient>,
    control: Option<ControlClient>,
    derp: Option<DerpClient>,
    dns: Option<MagicDns>,
}

impl TailscaleService {
    pub fn new(config: TailscaleConfig) -> Result<Self> {
        let client = TailscaleClient::new(config.client.clone())?;
        let control = ControlClient::new(config.control.clone())?;
        let derp = DerpClient::new(config.derp.clone())?;
        let dns = if config.dns.enabled {
            Some(MagicDns::new(config.dns.clone())?)
        } else {
            None
        };

        Ok(Self {
            config: Arc::new(RwLock::new(config)),
            client: Some(client),
            control: Some(control),
            derp: Some(derp),
            dns,
        })
    }

    pub async fn start(&mut self) -> Result<()> {
        info!("Starting Tailscale service");
        
        // Start control connection
        if let Some(control) = &mut self.control {
            control.connect().await?;
            info!("Tailscale control connection established");
        }
        
        // Start DERP client
        if let Some(derp) = &mut self.derp {
            derp.connect().await?;
            info!("Tailscale DERP connection established");
        }

        // Start local client
        if let Some(client) = &mut self.client {
            client.start().await?;
            info!("Tailscale local client started");
        }

        // Start MagicDNS
        if let Some(dns) = &mut self.dns {
            dns.start().await?;
            info!("MagicDNS started");
        }

        Ok(())
    }

    pub async fn stop(&mut self) -> Result<()> {
        info!("Stopping Tailscale service");
        
        if let Some(client) = &mut self.client {
            client.stop().await?;
        }
        
        if let Some(control) = &mut self.control {
            control.disconnect().await?;
        }
        
        if let Some(derp) = &mut self.derp {
            derp.disconnect().await?;
        }

        if let Some(dns) = &mut self.dns {
            dns.stop().await?;
        }

        Ok(())
    }

    pub async fn reload(&mut self) -> Result<()> {
        info!("Reloading Tailscale configuration");
        let config = self.config.read().await.clone();
        
        if let Some(client) = &mut self.client {
            client.reload(config.client.clone()).await?;
        }

        Ok(())
    }

    /// Get current node status
    pub async fn status(&self) -> NodeStatus {
        if let Some(client) = &self.client {
            client.status().await
        } else {
            NodeStatus::Stopped
        }
    }

    /// Get peer list
    pub async fn peers(&self) -> Vec<PeerInfo> {
        if let Some(client) = &self.client {
            client.peers().await
        } else {
            Vec::new()
        }
    }

    /// Health check for runit supervision
    pub async fn health_check(&self) -> HealthStatus {
        let mut status = HealthStatus::healthy();
        
        if let Some(client) = &self.client {
            let node_status = client.status().await;
            match node_status {
                NodeStatus::Running => {
                    status.add_check("client", true, "Tailscale client running");
                }
                NodeStatus::Starting => {
                    status.add_check("client", false, "Tailscale client starting");
                }
                NodeStatus::Stopped => {
                    status.add_check("client", false, "Tailscale client stopped");
                }
                NodeStatus::Error(e) => {
                    status.add_check("client", false, &format!("Tailscale client error: {}", e));
                }
            }
        }
        
        if let Some(control) = &self.control {
            if control.is_connected().await {
                status.add_check("control", true, "Control plane connected");
            } else {
                status.add_check("control", false, "Control plane disconnected");
            }
        }

        if let Some(derp) = &self.derp {
            if derp.is_connected().await {
                status.add_check("derp", true, "DERP connected");
            } else {
                status.add_check("derp", false, "DERP disconnected");
            }
        }

        status
    }
}

/// Node status
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum NodeStatus {
    Running,
    Starting,
    Stopped,
    Error(String),
}

/// Peer information
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PeerInfo {
    pub node_key: String,
    pub name: String,
    pub addresses: Vec<std::net::IpAddr>,
    pub allowed_ips: Vec<ipnet::IpNet>,
    pub online: bool,
    pub last_seen: Option<chrono::DateTime<chrono::Utc>>,
    pub endpoint: Option<std::net::SocketAddr>,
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