//! CNI IPAM plugins - host-local, dhcp, static

use rustos_cni_types::{IpamConfig, IpamRange, IpConfig, Route, IpNet};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::Mutex;
use anyhow::Result;
use tracing::{debug, info};
use ipnet::Ipv4Net;
use std::net::Ipv4Addr;

/// IPAM trait
#[async_trait::async_trait]
pub trait IpamPlugin: Send + Sync {
    async fn allocate(&self, config: &IpamConfig, container_id: &str) -> Result<IpamResult>;
    async fn release(&self, config: &IpamConfig, container_id: &str) -> Result<()>;
}

/// IPAM result
#[derive(Debug, Clone)]
pub struct IpamResult {
    pub ips: Vec<IpConfig>,
    pub routes: Vec<Route>,
    pub subnet: Ipv4Net,
}

/// Host-local IPAM plugin
pub struct HostLocalIpam {
    data_dir: PathBuf,
    allocations: Arc<Mutex<HashMap<String, IpAllocation>>>,
}

#[derive(Debug, Clone)]
struct IpAllocation {
    container_id: String,
    ip: Ipv4Addr,
    subnet: Ipv4Net,
    allocated_at: chrono::DateTime<chrono::Utc>,
}

impl HostLocalIpam {
    pub fn new(data_dir: PathBuf) -> Self {
        Self {
            data_dir,
            allocations: Arc::new(Mutex::new(HashMap::new())),
        }
    }
    
    fn get_subnet(&self, config: &IpamConfig) -> Result<Ipv4Net> {
        if let Some(subnet) = &config.subnet {
            Ok(subnet.parse()?)
        } else if let Some(ranges) = &config.ranges {
            if let Some(first_range) = ranges.first() {
                if let Some(first) = first_range.first() {
                    return Ok(first.subnet.parse()?);
                }
            }
        }
        Err(anyhow::anyhow!("No subnet configured"))
    }
    
    fn get_range(&self, config: &IpamConfig, subnet: Ipv4Net) -> (Ipv4Addr, Ipv4Addr) {
        let range_start = config.range.as_ref()
            .and_then(|r| r.parse().ok())
            .unwrap_or_else(|| subnet.network() + 1);
        
        let range_end = config.range.as_ref()
            .and_then(|r| r.split('-').nth(1))
            .and_then(|r| r.parse().ok())
            .unwrap_or_else(|| subnet.broadcast() - 1);
        
        (range_start, range_end)
    }
}

#[async_trait::async_trait]
impl IpamPlugin for HostLocalIpam {
    async fn allocate(&self, config: &IpamConfig, container_id: &str) -> Result<IpamResult> {
        let subnet = self.get_subnet(config)?;
        let (range_start, range_end) = self.get_range(config, subnet);
        
        let mut allocations = self.allocations.lock().await;
        
        // Check if already allocated
        if let Some(existing) = allocations.get(container_id) {
            if existing.subnet == subnet {
                debug!("Reusing existing allocation for {}", container_id);
                return Ok(IpamResult {
                    ips: vec![IpConfig {
                        version: "4".to_string(),
                        interface: None,
                        address: existing.ip.into(),
                        gateway: config.gateway.as_ref().map(|g| g.parse().unwrap()),
                    }],
                    routes: config.routes.clone().unwrap_or_default(),
                    subnet,
                });
            }
        }
        
        // Find available IP
        let mut current = range_start;
        while current <= range_end {
            let in_use = allocations.values().any(|a| a.ip == current && a.subnet == subnet);
            if !in_use {
                break;
            }
            current = Ipv4Addr::from(u32::from(current) + 1);
        }
        
        if current > range_end {
            return Err(anyhow::anyhow!("No available IPs in range"));
        }
        
        let allocation = IpAllocation {
            container_id: container_id.to_string(),
            ip: current,
            subnet,
            allocated_at: chrono::Utc::now(),
        };
        
        allocations.insert(container_id.to_string(), allocation);
        
        info!("Allocated IP {} to container {}", current, container_id);
        
        let gateway = config.gateway.as_ref()
            .map(|g| g.parse().unwrap())
            .unwrap_or_else(|| subnet.network() + 1);
        
        Ok(IpamResult {
            ips: vec![IpConfig {
                version: "4".to_string(),
                interface: None,
                address: current.into(),
                gateway: Some(gateway.into()),
            }],
            routes: config.routes.clone().unwrap_or_else(|| vec![
                Route {
                    dst: "0.0.0.0/0".parse().unwrap(),
                    gw: Some(gateway.into()),
                }
            ]),
            subnet,
        })
    }
    
    async fn release(&self, config: &IpamConfig, container_id: &str) -> Result<()> {
        let subnet = self.get_subnet(config)?;
        let mut allocations = self.allocations.lock().await;
        
        if let Some(allocation) = allocations.remove(container_id) {
            if allocation.subnet == subnet {
                info!("Released IP {} from container {}", allocation.ip, container_id);
            }
        }
        
        Ok(())
    }
}

/// Static IPAM plugin
pub struct StaticIpam;

#[async_trait::async_trait]
impl IpamPlugin for StaticIpam {
    async fn allocate(&self, config: &IpamConfig, container_id: &str) -> Result<IpamResult> {
        // Static IPAM expects IP to be provided in config
        let ip = config.args.as_ref()
            .and_then(|args| args.get("ip"))
            .ok_or_else(|| anyhow::anyhow!("Static IPAM requires 'ip' arg"))?;
        
        let subnet = config.subnet.as_ref()
            .map(|s| s.parse())
            .transpose()?
            .unwrap_or_else(|| "10.0.0.0/24".parse().unwrap());
        
        let gateway = config.gateway.as_ref()
            .map(|g| g.parse())
            .transpose()?
            .unwrap_or_else(|| subnet.network() + 1);
        
        Ok(IpamResult {
            ips: vec![IpConfig {
                version: "4".to_string(),
                interface: None,
                address: ip.parse()?,
                gateway: Some(gateway.into()),
            }],
            routes: config.routes.clone().unwrap_or_default(),
            subnet,
        })
    }
    
    async fn release(&self, _config: &IpamConfig, _container_id: &str) -> Result<()> {
        // Static IPAM doesn't track allocations
        Ok(())
    }
}

/// DHCP IPAM plugin (placeholder)
pub struct DhcpIpam;

#[async_trait::async_trait]
impl IpamPlugin for DhcpIpam {
    async fn allocate(&self, config: &IpamConfig, container_id: &str) -> Result<IpamResult> {
        // Would use dhcp client to get IP
        Err(anyhow::anyhow!("DHCP IPAM not implemented"))
    }
    
    async fn release(&self, _config: &IpamConfig, _container_id: &str) -> Result<()> {
        Ok(())
    }
}

/// Multi-backend IPAM
pub struct MultiIpam {
    backends: HashMap<String, Arc<dyn IpamPlugin>>,
}

impl MultiIpam {
    pub fn new() -> Self {
        let mut backends = HashMap::new();
        backends.insert("host-local".to_string(), Arc::new(HostLocalIpam::new(PathBuf::from("/var/lib/cni/host-local"))));
        backends.insert("static".to_string(), Arc::new(StaticIpam));
        backends.insert("dhcp".to_string(), Arc::new(DhcpIpam));
        
        Self { backends }
    }
    
    pub fn register(&mut self, name: String, backend: Arc<dyn IpamPlugin>) {
        self.backends.insert(name, backend);
    }
}

#[async_trait::async_trait]
impl IpamPlugin for MultiIpam {
    async fn allocate(&self, config: &IpamConfig, container_id: &str) -> Result<IpamResult> {
        let backend = self.backends.get(&config.ipam_type)
            .ok_or_else(|| anyhow::anyhow!("Unknown IPAM type: {}", config.ipam_type))?;
        
        backend.allocate(config, container_id).await
    }
    
    async fn release(&self, config: &IpamConfig, container_id: &str) -> Result<()> {
        if let Some(backend) = self.backends.get(&config.ipam_type) {
            backend.release(config, container_id).await
        } else {
            Ok(())
        }
    }
}

/// Public functions for use by plugins
pub async fn allocate(config: &IpamConfig, container_id: &str) -> Result<IpamResult> {
    let multi = MultiIpam::new();
    multi.allocate(config, container_id).await
}

pub async fn release(config: &IpamConfig, container_id: &str) -> Result<()> {
    let multi = MultiIpam::new();
    multi.release(config, container_id).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    
    #[tokio::test]
    async fn test_host_local_ipam() {
        let temp_dir = TempDir::new().unwrap();
        let ipam = HostLocalIpam::new(temp_dir.path().to_path_buf());
        
        let config = IpamConfig {
            ipam_type: "host-local".to_string(),
            subnet: Some("10.0.0.0/24".to_string()),
            range: None,
            gateway: Some("10.0.0.1".to_string()),
            routes: None,
            data_dir: None,
            ranges: None,
            args: None,
        };
        
        let result = ipam.allocate(&config, "test-container").await.unwrap();
        assert_eq!(result.ips.len(), 1);
        assert_eq!(result.subnet, "10.0.0.0/24".parse().unwrap());
        
        ipam.release(&config, "test-container").await.unwrap();
    }
}