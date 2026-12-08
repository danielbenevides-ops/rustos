//! RustOS tinc - Pure Rust tinc-compatible mesh VPN daemon
//! Full mesh, switch mode, router mode, NAT traversal

mod config;
mod node;
mod connection;
mod packet;
mod crypto;
mod routing;
mod nat;
mod invitation;
mod runit;

pub use config::{TincConfig, NetworkConfig, NodeConfig, ConnectionConfig, CryptoConfig};
pub use node::{Node, NodeInfo, NodeState, NodeAddress, Subnet};
pub use connection::{Connection, ConnectionState, PeerConnection, MetaConnection};
pub use packet::{Packet, PacketType, DataPacket, ControlPacket, MetaPacket};
pub use crypto::{CryptoSuite, SymmetricCipher, Digest, KeyExchange, SessionKeys};
pub use routing::{RoutingTable, Route, SwitchMode, RouterMode, PathMTU};
pub use nat::{NatTraversal, NatType, StunClient, TurnClient, IceCandidate};
pub use invitation::{Invitation, InvitationRequest, InvitationResponse, JoinRequest};
pub use error::{TincError, Result};
pub use runit::{TincRunitService, create_runit_service};

use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{info, error, warn};

/// Main tinc service manager
pub struct TincService {
    config: Arc<RwLock<TincConfig>>,
    node: Arc<Node>,
    connections: Arc<tokio::sync::RwLock<Vec<Connection>>>,
    routing_table: Arc<RoutingTable>,
    nat_traversal: Option<NatTraversal>,
}

impl TincService {
    pub fn new(config: TincConfig) -> Result<Self> {
        let node = Arc::new(Node::new(config.network.clone())?);
        let routing_table = Arc::new(RoutingTable::new(config.network.mode.clone())?);
        
        let nat_traversal = if config.nat.enabled {
            Some(NatTraversal::new(config.nat.clone())?)
        } else {
            None
        };

        Ok(Self {
            config: Arc::new(RwLock::new(config)),
            node,
            connections: Arc::new(tokio::sync::RwLock::new(Vec::new())),
            routing_table,
            nat_traversal,
        })
    }

    pub async fn start(&mut self) -> Result<()> {
        info!("Starting tinc service");
        
        let config = self.config.read().await.clone();
        
        // Start node (bind to port)
        self.node.start(config.network.port).await?;
        info!("tinc node started on port {}", config.network.port);
        
        // Start NAT traversal
        if let Some(nat) = &mut self.nat_traversal {
            nat.start().await?;
            info!("NAT traversal started");
        }
        
        // Connect to configured peers
        for peer_config in &config.connections {
            let connection = Connection::new(peer_config.clone(), self.node.clone(), self.routing_table.clone()).await?;
            connection.connect().await?;
            self.connections.write().await.push(connection);
        }
        
        // Start meta connections for discovery
        self.start_meta_connections().await?;

        info!("tinc service started in {:?} mode", config.network.mode);
        Ok(())
    }

    pub async fn stop(&mut self) -> Result<()> {
        info!("Stopping tinc service");
        
        // Close all connections
        for conn in self.connections.write().await.iter_mut() {
            conn.close().await?;
        }
        
        if let Some(nat) = &mut self.nat_traversal {
            nat.stop().await?;
        }
        
        self.node.stop().await?;

        Ok(())
    }

    pub async fn reload(&mut self) -> Result<()> {
        info!("Reloading tinc configuration");
        
        let config = self.config.read().await.clone();
        
        // Close existing connections
        for conn in self.connections.write().await.iter_mut() {
            conn.close().await?;
        }
        self.connections.write().await.clear();
        
        // Reconnect to peers
        for peer_config in &config.connections {
            let connection = Connection::new(peer_config.clone(), self.node.clone(), self.routing_table.clone()).await?;
            connection.connect().await?;
            self.connections.write().await.push(connection);
        }

        Ok(())
    }

    async fn start_meta_connections(&self) -> Result<()> {
        // Start meta connections for peer discovery
        Ok(())
    }

    /// Get connected peers
    pub async fn peers(&self) -> Vec<NodeInfo> {
        self.routing_table.peers().await
    }

    /// Get routing table
    pub async fn routes(&self) -> Vec<Route> {
        self.routing_table.routes().await
    }

    /// Health check for runit supervision
    pub async fn health_check(&self) -> HealthStatus {
        let mut status = HealthStatus::healthy();
        
        // Check node
        if self.node.is_running().await {
            status.add_check("node", true, &format!("Node running on port {}", self.node.port()));
        } else {
            status.add_check("node", false, "Node not running");
        }
        
        // Check connections
        let connections = self.connections.read().await;
        let mut connected = 0;
        for conn in connections.iter() {
            if conn.state() == ConnectionState::Connected {
                connected += 1;
            }
        }
        if connected == connections.len() && !connections.is_empty() {
            status.add_check("connections", true, &format!("{}/{} peers connected", connected, connections.len()));
        } else if connections.is_empty() {
            status.add_check("connections", false, "No peers configured");
        } else {
            status.add_check("connections", false, &format!("{}/{} peers connected", connected, connections.len()));
        }
        
        // Check NAT
        if let Some(nat) = &self.nat_traversal {
            if nat.is_working().await {
                status.add_check("nat", true, &format!("NAT traversal working ({})", nat.nat_type()));
            } else {
                status.add_check("nat", false, "NAT traversal failed");
            }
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