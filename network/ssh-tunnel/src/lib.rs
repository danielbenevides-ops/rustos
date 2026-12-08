//! RustOS SSH Tunnel - Pure Rust SSH tunneling
//! Local/remote/dynamic port forwarding, SOCKS proxy, VPN tunneling

mod config;
mod client;
mod server;
mod forward;
mod channel;
mod auth;
mod keepalive;
mod runit;

pub use config::{SshTunnelConfig, ClientConfig, ServerConfig, ForwardConfig, AuthConfig};
pub use client::{SshClient, SshSession, SessionConfig};
pub use server::{SshServer, ServerSession, HostKey};
pub use forward::{LocalForward, RemoteForward, DynamicForward, ForwardType};
pub use channel::{Channel, ChannelType, ChannelHandler, DirectTcpIp, X11Forward};
pub use auth::{AuthMethod, PublicKeyAuth, PasswordAuth, KeyboardInteractiveAuth, AgentAuth};
pub use keepalive::{KeepAlive, KeepAliveConfig};
pub use error::{SshTunnelError, Result};
pub use runit::{SshTunnelRunitService, create_runit_service};

use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{info, error, warn};

/// Main SSH tunnel service manager
pub struct SshTunnelService {
    config: Arc<RwLock<SshTunnelConfig>>,
    client: Option<SshClient>,
    server: Option<SshServer>,
    forwards: Arc<tokio::sync::RwLock<Vec<Box<dyn Forward + Send + Sync>>>>,
}

impl SshTunnelService {
    pub fn new(config: SshTunnelConfig) -> Result<Self> {
        let client = if config.client.enabled {
            Some(SshClient::new(config.client.clone())?)
        } else {
            None
        };
        
        let server = if config.server.enabled {
            Some(SshServer::new(config.server.clone())?)
        } else {
            None
        };

        Ok(Self {
            config: Arc::new(RwLock::new(config)),
            client,
            server,
            forwards: Arc::new(tokio::sync::RwLock::new(Vec::new())),
        })
    }

    pub async fn start(&mut self) -> Result<()> {
        info!("Starting SSH tunnel service");
        
        // Start SSH server
        if let Some(server) = &mut self.server {
            server.start().await?;
            info!("SSH server listening on {}", server.address());
        }
        
        // Start SSH client and establish tunnels
        if let Some(client) = &mut self.client {
            client.connect().await?;
            info!("SSH client connected to {}", client.server_address());
            
            // Set up port forwards
            for forward_config in &self.config.read().await.forwards {
                let forward = self.create_forward(forward_config, client.session().await?).await?;
                self.forwards.write().await.push(forward);
            }
        }

        Ok(())
    }

    pub async fn stop(&mut self) -> Result<()> {
        info!("Stopping SSH tunnel service");
        
        // Stop all forwards
        for forward in self.forwards.write().await.iter_mut() {
            forward.stop().await?;
        }
        
        if let Some(client) = &mut self.client {
            client.disconnect().await?;
        }
        
        if let Some(server) = &mut self.server {
            server.stop().await?;
        }

        Ok(())
    }

    pub async fn reload(&mut self) -> Result<()> {
        info!("Reloading SSH tunnel configuration");
        
        // Stop existing forwards
        for forward in self.forwards.write().await.iter_mut() {
            forward.stop().await?;
        }
        self.forwards.write().await.clear();
        
        // Recreate forwards with new config
        if let Some(client) = &self.client {
            if let Some(session) = client.session().await {
                for forward_config in &self.config.read().await.forwards {
                    let forward = self.create_forward(forward_config, session.clone()).await?;
                    self.forwards.write().await.push(forward);
                }
            }
        }

        Ok(())
    }

    async fn create_forward(&self, config: &ForwardConfig, session: Arc<russh::Channel>) -> Result<Box<dyn Forward + Send + Sync>> {
        match config.forward_type {
            ForwardType::Local => Ok(Box::new(LocalForward::new(config.clone(), session).await?)),
            ForwardType::Remote => Ok(Box::new(RemoteForward::new(config.clone(), session).await?)),
            ForwardType::Dynamic => Ok(Box::new(DynamicForward::new(config.clone(), session).await?)),
        }
    }

    /// Health check for runit supervision
    pub async fn health_check(&self) -> HealthStatus {
        let mut status = HealthStatus::healthy();
        
        if let Some(client) = &self.client {
            if client.is_connected().await {
                status.add_check("client", true, &format!("SSH client connected to {}", client.server_address()));
            } else {
                status.add_check("client", false, "SSH client disconnected");
            }
        }
        
        if let Some(server) = &self.server {
            if server.is_running().await {
                status.add_check("server", true, &format!("SSH server running on {}", server.address()));
            } else {
                status.add_check("server", false, "SSH server not running");
            }
        }
        
        // Check forwards
        let forwards = self.forwards.read().await;
        let mut active_forwards = 0;
        for forward in forwards.iter() {
            if forward.is_active().await {
                active_forwards += 1;
            }
        }
        if active_forwards == forwards.len() && !forwards.is_empty() {
            status.add_check("forwards", true, &format!("{}/{} forwards active", active_forwards, forwards.len()));
        } else if forwards.is_empty() {
            status.add_check("forwards", false, "No forwards configured");
        } else {
            status.add_check("forwards", false, &format!("{}/{} forwards active", active_forwards, forwards.len()));
        }

        status
    }
}

/// Trait for port forwards
#[async_trait::async_trait]
pub trait Forward {
    async fn start(&mut self) -> Result<()>;
    async fn stop(&mut self) -> Result<()>;
    async fn is_active(&self) -> bool;
    fn local_address(&self) -> std::net::SocketAddr;
    fn remote_address(&self) -> std::net::SocketAddr;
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