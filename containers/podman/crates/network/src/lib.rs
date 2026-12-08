//! Network management for rustos-podman
//! CNI integration, pod networks, port mapping, DNS

use rustos_containerd_cni::{CniService, NetworkConfig, CniResult};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use anyhow::Result;
use tracing::{info, debug};

/// Network manager
pub struct NetworkManager {
    cni: Arc<CniService>,
    networks: Arc<RwLock<HashMap<String, Network>>>,
}

impl NetworkManager {
    pub fn new(cni: Arc<CniService>) -> Self {
        Self {
            cni,
            networks: Arc::new(RwLock::new(HashMap::new())),
        }
    }
    
    /// Create a network
    pub async fn create(&self, spec: &NetworkSpec) -> Result<Network> {
        let network_id = spec.name.clone().unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        
        info!("Creating network: {} with driver {}", network_id, spec.driver);
        
        // Create CNI network config
        let cni_config = self.create_cni_config(&network_id, spec)?;
        
        let network = Network {
            id: network_id.clone(),
            name: spec.name.clone(),
            driver: spec.driver.clone(),
            options: spec.options.clone(),
            ipam: spec.ipam.clone(),
            dns: spec.dns.clone(),
            internal: spec.internal,
            enable_ipv6: spec.enable_ipv6,
            cni_config,
            created_at: chrono::Utc::now(),
        };
        
        self.networks.write().await.insert(network_id.clone(), network.clone());
        
        Ok(network)
    }
    
    /// Remove a network
    pub async fn remove(&self, network_id: &str) -> Result<()> {
        let mut networks = self.networks.write().await;
        let network = networks.remove(network_id)
            .ok_or_else(|| anyhow::anyhow!("Network not found: {}", network_id))?;
        
        // Cleanup CNI network
        // Would need container ID and netns path
        
        info!("Removed network: {}", network_id);
        Ok(())
    }
    
    /// List networks
    pub async fn list(&self) -> Vec<Network> {
        self.networks.read().await.values().cloned().collect()
    }
    
    /// Get network
    pub async fn get(&self, network_id: &str) -> Option<Network> {
        self.networks.read().await.get(network_id).cloned()
    }
    
    /// Connect container to network
    pub async fn connect(&self, network_id: &str, container_id: &str, netns_path: &std::path::Path, opts: &ConnectOptions) -> Result<CniResult> {
        let networks = self.networks.read().await;
        let network = networks.get(network_id)
            .ok_or_else(|| anyhow::anyhow!("Network not found: {}", network_id))?;
        
        let result = self.cni.setup_network(container_id, netns_path, &network.cni_config.name, &[]).await?;
        
        Ok(result)
    }
    
    /// Disconnect container from network
    pub async fn disconnect(&self, network_id: &str, container_id: &str, netns_path: &std::path::Path) -> Result<()> {
        let networks = self.networks.read().await;
        let network = networks.get(network_id)
            .ok_or_else(|| anyhow::anyhow!("Network not found: {}", network_id))?;
        
        self.cni.teardown_network(container_id, netns_path, &network.cni_config.name).await?;
        
        Ok(())
    }
    
    fn create_cni_config(&self, network_id: &str, spec: &NetworkSpec) -> Result<NetworkConfig> {
        let mut config = NetworkConfig {
            name: network_id.to_string(),
            cni_version: "1.0.0".to_string(),
            plugins: vec![],
            ipam: spec.ipam.clone().map(|ipam| rustos_containerd_cni::IpamConfig {
                ipam_type: ipam.driver.unwrap_or_else(|| "host-local".to_string()),
                config: serde_json::to_value(ipam)?,
            }),
            dns: spec.dns.clone().map(|dns| rustos_containerd_cni::DnsConfig {
                nameservers: dns.nameservers,
                domain: dns.domain,
                search: dns.search,
                options: dns.options,
            }),
        };
        
        // Add driver plugin
        config.plugins.push(rustos_containerd_cni::PluginConfig {
            plugin_type: spec.driver.clone(),
            config: serde_json::to_value(&spec.options)?,
        });
        
        // Add portmap if needed
        if !spec.port_mappings.is_empty() {
            config.plugins.push(rustos_containerd_cni::PluginConfig {
                plugin_type: "portmap".to_string(),
                config: serde_json::to_value(&spec.port_mappings)?,
            });
        }
        
        // Add firewall
        if spec.enable_firewall {
            config.plugins.push(rustos_containerd_cni::PluginConfig {
                plugin_type: "firewall".to_string(),
                config: serde_json::json!({}),
            });
        }
        
        // Add tuning
        config.plugins.push(rustos_containerd_cni::PluginConfig {
            plugin_type: "tuning".to_string(),
            config: serde_json::json!({}),
        });
        
        Ok(config)
    }
}

/// Network specification
#[derive(Debug, Clone)]
pub struct NetworkSpec {
    pub name: Option<String>,
    pub driver: String,
    pub options: HashMap<String, String>,
    pub ipam: Option<IpamSpec>,
    pub dns: Option<DnsSpec>,
    pub internal: bool,
    pub enable_ipv6: bool,
    pub enable_firewall: bool,
    pub port_mappings: Vec<PortMapping>,
}

impl Default for NetworkSpec {
    fn default() -> Self {
        Self {
            name: None,
            driver: "bridge".to_string(),
            options: HashMap::new(),
            ipam: None,
            dns: None,
            internal: false,
            enable_ipv6: false,
            enable_firewall: true,
            port_mappings: vec![],
        }
    }
}

/// IPAM specification
#[derive(Debug, Clone)]
pub struct IpamSpec {
    pub driver: Option<String>,
    pub subnet: Option<String>,
    pub gateway: Option<String>,
    pub range: Option<String>,
    pub options: HashMap<String, String>,
}

/// DNS specification
#[derive(Debug, Clone)]
pub struct DnsSpec {
    pub nameservers: Vec<String>,
    pub domain: Option<String>,
    pub search: Vec<String>,
    pub options: Vec<String>,
}

/// Port mapping
#[derive(Debug, Clone)]
pub struct PortMapping {
    pub container_port: u16,
    pub host_port: Option<u16>,
    pub protocol: String,
    pub host_ip: Option<String>,
    pub range: Option<u16>,
}

/// Connect options
#[derive(Debug, Clone, Default)]
pub struct ConnectOptions {
    pub aliases: Vec<String>,
    pub ipv4_address: Option<String>,
    pub ipv6_address: Option<String>,
    pub link_local_ips: Vec<String>,
}

/// Network representation
#[derive(Debug, Clone)]
pub struct Network {
    pub id: String,
    pub name: Option<String>,
    pub driver: String,
    pub options: HashMap<String, String>,
    pub ipam: Option<IpamSpec>,
    pub dns: Option<DnsSpec>,
    pub internal: bool,
    pub enable_ipv6: bool,
    pub cni_config: NetworkConfig,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_network_spec_default() {
        let spec = NetworkSpec::default();
        assert_eq!(spec.driver, "bridge");
        assert!(spec.enable_firewall);
    }
}