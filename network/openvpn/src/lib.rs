//! RustOS OpenVPN - Pure Rust OpenVPN implementation
//! OpenVPN-compatible with TLS auth, data channel encryption

mod server;
mod client;
mod config;
mod crypto;
mod protocol;
mod transport;
mod management;
mod runit;

pub use server::OpenVpnServer;
pub use client::OpenVpnClient;
pub use config::{OpenVpnConfig, ServerConfig, ClientConfig, CryptoConfig, NetworkConfig};
pub use crypto::{CryptoSuite, Cipher, Digest, KeyDirection, TlsAuth};
pub use protocol::{ControlChannel, DataChannel, PacketType, Opcode};
pub use transport::{Transport, UdpTransport, TcpTransport};
pub use management::{ManagementInterface, ManagementCommand};
pub use error::{OpenVpnError, Result};
pub use runit::{OpenVpnRunitService, create_runit_service};

use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{info, error, warn};

/// Main OpenVPN service manager
pub struct OpenVpnService {
    config: Arc<RwLock<OpenVpnConfig>>,
    server: Option<OpenVpnServer>,
    client: Option<OpenVpnClient>,
    management: Option<ManagementInterface>,
}

impl OpenVpnService {
    pub fn new(config: OpenVpnConfig) -> Result<Self> {
        let server = if config.server.enabled {
            Some(OpenVpnServer::new(config.server.clone())?)
        } else {
            None
        };
        
        let client = if config.client.enabled {
            Some(OpenVpnClient::new(config.client.clone())?)
        } else {
            None
        };

        let management = if config.management.enabled {
            Some(ManagementInterface::new(config.management.clone())?)
        } else {
            None
        };

        Ok(Self {
            config: Arc::new(RwLock::new(config)),
            server,
            client,
            management,
        })
    }

    pub async fn start(&mut self) -> Result<()> {
        info!("Starting OpenVPN service");
        
        if let Some(server) = &mut self.server {
            server.start().await?;
            info!("OpenVPN server started on {}:{}", server.config().local_address, server.config().port);
        }
        
        if let Some(client) = &mut self.client {
            client.start().await?;
            info!("OpenVPN client connecting to {}:{}", client.config().remote_address, client.config().port);
        }

        if let Some(mgmt) = &mut self.management {
            mgmt.start().await?;
            info!("OpenVPN management interface started on {}", mgmt.address());
        }

        Ok(())
    }

    pub async fn stop(&mut self) -> Result<()> {
        info!("Stopping OpenVPN service");
        
        if let Some(server) = &mut self.server {
            server.stop().await?;
        }
        
        if let Some(client) = &mut self.client {
            client.stop().await?;
        }

        if let Some(mgmt) = &mut self.management {
            mgmt.stop().await?;
        }

        Ok(())
    }

    pub async fn reload(&mut self) -> Result<()> {
        info!("Reloading OpenVPN configuration");
        let config = self.config.read().await.clone();
        
        if let Some(server) = &mut self.server {
            server.reload(config.server.clone()).await?;
        }
        
        if let Some(client) = &mut self.client {
            client.reload(config.client.clone()).await?;
        }

        Ok(())
    }

    /// Get connected clients (server mode)
    pub async fn connected_clients(&self) -> Vec<ClientInfo> {
        if let Some(server) = &self.server {
            server.clients().await
        } else {
            Vec::new()
        }
    }

    /// Get connection status (client mode)
    pub async fn connection_status(&self) -> ConnectionStatus {
        if let Some(client) = &self.client {
            client.status().await
        } else {
            ConnectionStatus::Disconnected
        }
    }

    /// Health check for runit supervision
    pub async fn health_check(&self) -> HealthStatus {
        let mut status = HealthStatus::healthy();
        
        if let Some(server) = &self.server {
            if !server.is_running().await {
                status.add_check("server", false, "OpenVPN server not running");
            } else {
                let clients = server.clients().await;
                status.add_check("server", true, &format!("OpenVPN server running, {} clients", clients.len()));
            }
        }
        
        if let Some(client) = &self.client {
            let conn_status = client.status().await;
            match conn_status {
                ConnectionStatus::Connected => {
                    status.add_check("client", true, "OpenVPN client connected");
                }
                ConnectionStatus::Connecting => {
                    status.add_check("client", false, "OpenVPN client connecting");
                }
                ConnectionStatus::Disconnected => {
                    status.add_check("client", false, "OpenVPN client disconnected");
                }
                ConnectionStatus::Reconnecting => {
                    status.add_check("client", false, "OpenVPN client reconnecting");
                }
            }
        }

        if let Some(mgmt) = &self.management {
            if mgmt.is_connected().await {
                status.add_check("management", true, "Management interface connected");
            } else {
                status.add_check("management", false, "Management interface disconnected");
            }
        }

        status
    }
}

/// Client connection info
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ClientInfo {
    pub common_name: String,
    pub virtual_address: std::net::IpAddr,
    pub real_address: std::net::SocketAddr,
    pub connected_since: chrono::DateTime<chrono::Utc>,
    pub bytes_received: u64,
    pub bytes_sent: u64,
}

/// Connection status
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ConnectionStatus {
    Connected,
    Connecting,
    Disconnected,
    Reconnecting,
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