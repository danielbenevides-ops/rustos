//! RustOS ZeroTier - Pure Rust ZeroTier-compatible mesh VPN
//! SD-WAN, VL1/VL2, planet/moon, flow rules

mod config;
mod node;
mod network;
mod peer;
mod planet;
mod moon;
mod flow;
mod crypto;
mod protocol;
mod runit;

pub use config::{ZeroTierConfig, NodeConfig, NetworkConfig, PlanetConfig, MoonConfig};
pub use node::{Node, NodeId, NodeStatus, Interface, VirtualInterface};
pub use network::{Network, NetworkId, NetworkConfig as NetworkConfigInner, Member, MemberConfig};
pub use peer::{Peer, PeerId, PeerState, Path, DirectPath, RelayPath};
pub use planet::{Planet, PlanetConfig as PlanetConfigInner, RootServer, RootServerConfig};
pub use moon::{Moon, MoonConfig as MoonConfigInner, MoonServer, MoonMember};
pub use flow::{FlowRules, FlowRule, FlowAction, FlowMatch, Capability};
pub use crypto::{Identity, Secret, PublicKey, SymmetricKey, SessionKey};
pub use protocol::{Packet, PacketType, VL1Packet, VL2Packet, ControlPacket};
pub use error::{ZeroTierError, Result};
pub use runit::{ZeroTierRunitService, create_runit_service};

use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{info, error, warn};

/// Main ZeroTier service manager
pub struct ZeroTierService {
    config: Arc<RwLock<ZeroTierConfig>>,
    node: Arc<Node>,
    networks: Arc<tokio::sync::RwLock<Vec<Network>>>,
    planet: Option<Planet>,
    moons: Arc<tokio::sync::RwLock<Vec<Moon>>>,
    flow_rules: Arc<FlowRules>,
}

impl ZeroTierService {
    pub fn new(config: ZeroTierConfig) -> Result<Self> {
        let node = Arc::new(Node::new(config.node.clone())?);
        let flow_rules = Arc::new(FlowRules::new(config.flow.clone())?);
        
        let planet = if config.planet.enabled {
            Some(Planet::new(config.planet.clone())?)
        } else {
            None
        };

        Ok(Self {
            config: Arc::new(RwLock::new(config)),
            node,
            networks: Arc::new(tokio::sync::RwLock::new(Vec::new())),
            planet,
            moons: Arc::new(tokio::sync::RwLock::new(Vec::new())),
            flow_rules,
        })
    }

    pub async fn start(&mut self) -> Result<()> {
        info!("Starting ZeroTier service");
        
        let config = self.config.read().await.clone();
        
        // Start node
        self.node.start().await?;
        info!("ZeroTier node started: {}", self.node.id());
        
        // Join networks
        for network_config in &config.networks {
            let network = Network::new(network_config.clone(), self.node.clone(), self.flow_rules.clone()).await?;
            network.join().await?;
            self.networks.write().await.push(network);
            info!("Joined network: {}", network.id());
        }
        
        // Connect to planet
        if let Some(planet) = &mut self.planet {
            planet.connect().await?;
            info!("Connected to planet");
        }
        
        // Connect to moons
        for moon_config in &config.moons {
            let moon = Moon::new(moon_config.clone(), self.node.clone()).await?;
            moon.connect().await?;
            self.moons.write().await.push(moon);
            info!("Connected to moon: {}", moon.id());
        }

        Ok(())
    }

    pub async fn stop(&mut self) -> Result<()> {
        info!("Stopping ZeroTier service");
        
        // Leave networks
        for network in self.networks.write().await.iter_mut() {
            network.leave().await?;
        }
        
        // Disconnect from moons
        for moon in self.moons.write().await.iter_mut() {
            moon.disconnect().await?;
        }
        
        // Disconnect from planet
        if let Some(planet) = &mut self.planet {
            planet.disconnect().await?;
        }
        
        self.node.stop().await?;

        Ok(())
    }

    pub async fn reload(&mut self) -> Result<()> {
        info!("Reloading ZeroTier configuration");
        
        let config = self.config.read().await.clone();
        
        // Reload flow rules
        self.flow_rules.reload(config.flow.clone()).await?;
        
        // Reload networks
        for network in self.networks.write().await.iter_mut() {
            network.reload(config.networks.iter().find(|n| n.id == network.id()).cloned()).await?;
        }

        Ok(())
    }

    /// Get network statuses
    pub async fn network_statuses(&self) -> Vec<NetworkStatus> {
        self.networks.read().await.iter()
            .map(|n| NetworkStatus {
                id: n.id(),
                name: n.name(),
                status: n.status(),
                members: n.member_count(),
                authorized: n.authorized_count(),
            })
            .collect()
    }

    /// Get peer list
    pub async fn peers(&self) -> Vec<PeerInfo> {
        let mut all_peers = Vec::new();
        for network in self.networks.read().await.iter() {
            all_peers.extend(network.peers().await);
        }
        all_peers
    }

    /// Health check for runit supervision
    pub async fn health_check(&self) -> HealthStatus {
        let mut status = HealthStatus::healthy();
        
        // Check node
        if self.node.is_online().await {
            status.add_check("node", true, &format!("Node online: {}", self.node.id()));
        } else {
            status.add_check("node", false, "Node offline");
        }
        
        // Check networks
        let networks = self.networks.read().await;
        let mut healthy_networks = 0;
        for network in networks.iter() {
            if network.status() == NetworkStatusInner::Ok {
                healthy_networks += 1;
            }
        }
        if healthy_networks == networks.len() && !networks.is_empty() {
            status.add_check("networks", true, &format!("{}/{} networks healthy", healthy_networks, networks.len()));
        } else if networks.is_empty() {
            status.add_check("networks", false, "No networks joined");
        } else {
            status.add_check("networks", false, &format!("{}/{} networks healthy", healthy_networks, networks.len()));
        }
        
        // Check planet
        if let Some(planet) = &self.planet {
            if planet.is_connected().await {
                status.add_check("planet", true, "Planet connected");
            } else {
                status.add_check("planet", false, "Planet disconnected");
            }
        }

        status
    }
}

/// Network status summary
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct NetworkStatus {
    pub id: NetworkId,
    pub name: String,
    pub status: NetworkStatusInner,
    pub members: usize,
    pub authorized: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum NetworkStatusInner {
    Ok,
    Degraded,
    Error(String),
}

/// Peer info
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PeerInfo {
    pub node_id: NodeId,
    pub network_id: NetworkId,
    pub address: Vec<std::net::SocketAddr>,
    pub latency: Option<std::time::Duration>,
    pub version: u32,
    pub role: PeerRole,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PeerRole {
    Leaf,
    Bridge,
    Root,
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