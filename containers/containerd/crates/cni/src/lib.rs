//! CNI (Container Network Interface) integration for rustos-containerd
//! Implements CNI plugin execution and network management

pub mod plugins;
pub mod network;
pub mod ipam;
pub mod types;

use std::path::PathBuf;
use std::process::Command;
use std::collections::HashMap;
use serde::{Deserialize, Serialize};
use tracing::{debug, info, warn, error};
use anyhow::Result;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CniError {
    #[error("Plugin not found: {0}")]
    PluginNotFound(String),
    
    #[error("Plugin execution failed: {0}")]
    ExecutionFailed(String),
    
    #[error("Invalid network config: {0}")]
    InvalidConfig(String),
    
    #[error("IPAM error: {0}")]
    IpamError(String),
    
    #[error("Network not found: {0}")]
    NetworkNotFound(String),
    
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),
}

/// CNI network configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkConfig {
    pub name: String,
    pub cni_version: String,
    pub plugins: Vec<PluginConfig>,
    pub ipam: Option<IpamConfig>,
    pub dns: Option<DnsConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginConfig {
    #[serde(rename = "type")]
    pub plugin_type: String,
    #[serde(flatten)]
    pub config: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpamConfig {
    #[serde(rename = "type")]
    pub ipam_type: String,
    #[serde(flatten)]
    pub config: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsConfig {
    pub nameservers: Vec<String>,
    pub domain: Option<String>,
    pub search: Vec<String>,
    pub options: Vec<String>,
}

/// CNI execution result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CniResult {
    pub ips: Vec<IpConfig>,
    pub routes: Vec<Route>,
    pub dns: Option<DnsConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpConfig {
    pub version: String,
    pub interface: String,
    pub address: String,
    pub gateway: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Route {
    pub dst: String,
    pub gw: Option<String>,
}

/// CNI service for network management
pub struct CniService {
    bin_dir: PathBuf,
    conf_dir: PathBuf,
    networks: HashMap<String, NetworkConfig>,
    cache: HashMap<String, CniResult>,
}

impl Default for CniService {
    fn default() -> Self {
        Self {
            bin_dir: PathBuf::from("/opt/cni/bin"),
            conf_dir: PathBuf::from("/etc/cni/net.d"),
            networks: HashMap::new(),
            cache: HashMap::new(),
        }
    }
}

impl CniService {
    pub async fn new(config: &crate::config::CniConfig) -> Result<Self> {
        let mut service = Self {
            bin_dir: config.bin_dir.clone(),
            conf_dir: config.conf_dir.clone(),
            networks: HashMap::new(),
            cache: HashMap::new(),
        };
        
        service.load_networks().await?;
        Ok(service)
    }
    
    /// Load network configurations from conf_dir
    async fn load_networks(&mut self) -> Result<()> {
        if !self.conf_dir.exists() {
            return Ok(());
        }
        
        let entries = tokio::fs::read_dir(&self.conf_dir).await?;
        let mut entries = entries;
        
        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("conflist") ||
               path.extension().and_then(|s| s.to_str()) == Some("json") {
                let content = tokio::fs::read_to_string(&path).await?;
                let config: NetworkConfig = serde_json::from_str(&content)?;
                self.networks.insert(config.name.clone(), config);
            }
        }
        
        info!("Loaded {} CNI networks", self.networks.len());
        Ok(())
    }
    
    /// Setup network for a container
    pub async fn setup_network(
        &mut self,
        container_id: &str,
        netns_path: &std::path::Path,
        network_name: &str,
        args: &[String],
    ) -> Result<CniResult> {
        let network = self.networks.get(network_name)
            .ok_or_else(|| CniError::NetworkNotFound(network_name.to_string()))?;
        
        let cache_key = format!("{}:{}", container_id, network_name);
        
        // Check cache
        if let Some(cached) = self.cache.get(&cache_key) {
            return Ok(cached.clone());
        }
        
        // Execute CNI plugins in order
        let mut result = CniResult::default();
        let mut prev_result: Option<String> = None;
        
        for plugin in &network.plugins {
            let plugin_result = self.execute_plugin(
                &plugin.plugin_type,
                container_id,
                netns_path,
                &plugin.config,
                prev_result.as_deref(),
                args,
            ).await?;
            
            prev_result = Some(serde_json::to_string(&plugin_result)?);
            
            // Merge results
            result.ips.extend(plugin_result.ips);
            result.routes.extend(plugin_result.routes);
            if result.dns.is_none() {
                result.dns = plugin_result.dns;
            }
        }
        
        // Run IPAM if configured
        if let Some(ipam) = &network.ipam {
            let ipam_result = self.execute_ipam(
                &ipam.ipam_type,
                container_id,
                netns_path,
                &ipam.config,
                &result,
            ).await?;
            
            result.ips.extend(ipam_result.ips);
            result.routes.extend(ipam_result.routes);
        }
        
        // Cache result
        self.cache.insert(cache_key, result.clone());
        
        info!("Network setup complete for container {} network {}", container_id, network_name);
        Ok(result)
    }
    
    /// Teardown network for a container
    pub async fn teardown_network(
        &mut self,
        container_id: &str,
        netns_path: &std::path::Path,
        network_name: &str,
    ) -> Result<()> {
        let network = self.networks.get(network_name)
            .ok_or_else(|| CniError::NetworkNotFound(network_name.to_string()))?;
        
        let cache_key = format!("{}:{}", container_id, network_name);
        let prev_result = self.cache.remove(&cache_key)
            .map(|r| serde_json::to_string(&r).unwrap());
        
        // Execute plugins in reverse order for teardown
        for plugin in network.plugins.iter().rev() {
            self.execute_plugin(
                &plugin.plugin_type,
                container_id,
                netns_path,
                &plugin.config,
                prev_result.as_deref(),
                &["DEL".to_string()],
            ).await?;
        }
        
        info!("Network teardown complete for container {} network {}", container_id, network_name);
        Ok(())
    }
    
    /// Execute a CNI plugin
    async fn execute_plugin(
        &self,
        plugin_type: &str,
        container_id: &str,
        netns_path: &std::path::Path,
        config: &serde_json::Value,
        prev_result: Option<&str>,
        args: &[String],
    ) -> Result<CniResult> {
        let plugin_path = self.bin_dir.join(plugin_type);
        
        if !plugin_path.exists() {
            return Err(CniError::PluginNotFound(plugin_type.to_string()).into());
        }
        
        // Build environment
        let mut env = HashMap::new();
        env.insert("CNI_COMMAND".to_string(), args.first().cloned().unwrap_or_else(|| "ADD".to_string()));
        env.insert("CNI_CONTAINERID".to_string(), container_id.to_string());
        env.insert("CNI_NETNS".to_string(), netns_path.to_string_lossy().to_string());
        env.insert("CNI_IFNAME".to_string(), "eth0".to_string());
        env.insert("CNI_PATH".to_string(), self.bin_dir.to_string_lossy().to_string());
        
        // Add plugin config as stdin
        let stdin = serde_json::to_string(config)?;
        
        debug!("Executing CNI plugin: {}", plugin_type);
        
        let mut cmd = Command::new(&plugin_path);
        cmd.envs(&env)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        
        if let Some(prev) = prev_result {
            // For chained plugins, pass previous result via stdin
            // This is simplified - real implementation uses proper chaining
        }
        
        let mut child = cmd.spawn()?;
        
        // Write config to stdin
        if let Some(mut stdin_handle) = child.stdin.take() {
            use std::io::Write;
            stdin_handle.write_all(stdin.as_bytes())?;
        }
        
        let output = child.wait_with_output()?;
        
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(CniError::ExecutionFailed(stderr.to_string()).into());
        }
        
        let stdout = String::from_utf8_lossy(&output.stdout);
        let result: CniResult = serde_json::from_str(&stdout)
            .map_err(|e| CniError::InvalidConfig(format!("Invalid plugin output: {}", e)))?;
        
        Ok(result)
    }
    
    /// Execute IPAM plugin
    async fn execute_ipam(
        &self,
        ipam_type: &str,
        container_id: &str,
        netns_path: &std::path::Path,
        config: &serde_json::Value,
        prev_result: &CniResult,
    ) -> Result<CniResult> {
        // Similar to execute_plugin but for IPAM
        // Simplified implementation
        Ok(CniResult::default())
    }
    
    /// Get list of available networks
    pub fn networks(&self) -> Vec<&NetworkConfig> {
        self.networks.values().collect()
    }
    
    /// Get cached result for container
    pub fn get_cached(&self, container_id: &str, network_name: &str) -> Option<&CniResult> {
        let key = format!("{}:{}", container_id, network_name);
        self.cache.get(&key)
    }
}

impl Default for CniResult {
    fn default() -> Self {
        Self {
            ips: Vec::new(),
            routes: Vec::new(),
            dns: None,
        }
    }
}

/// Built-in CNI plugin implementations (for when external plugins aren't available)
pub mod builtin {
    use super::*;
    use ipnet::Ipv4Net;
    use std::net::Ipv4Addr;
    
    /// Bridge plugin implementation
    pub struct BridgePlugin {
        pub bridge: String,
        pub is_gateway: bool,
        pub ip_masq: bool,
        pub hairpin_mode: bool,
        pub mtu: u16,
    }
    
    impl BridgePlugin {
        pub fn new(bridge: String) -> Self {
            Self {
                bridge,
                is_gateway: true,
                ip_masq: true,
                hairpin_mode: false,
                mtu: 1500,
            }
        }
        
        pub async fn setup(&self, container_id: &str, netns_path: &std::path::Path) -> Result<CniResult> {
            // This would use netlink to create veth pair, attach to bridge, configure IP
            // For now, return a mock result
            Ok(CniResult {
                ips: vec![IpConfig {
                    version: "4".to_string(),
                    interface: "eth0".to_string(),
                    address: "10.0.0.2/24".to_string(),
                    gateway: Some("10.0.0.1".to_string()),
                }],
                routes: vec![Route {
                    dst: "0.0.0.0/0".to_string(),
                    gw: Some("10.0.0.1".to_string()),
                }],
                dns: Some(DnsConfig {
                    nameservers: vec!["8.8.8.8".to_string(), "8.8.4.4".to_string()],
                    domain: None,
                    search: vec![],
                    options: vec![],
                }),
            })
        }
        
        pub async fn teardown(&self, container_id: &str, netns_path: &std::path::Path) -> Result<()> {
            // Cleanup veth pair, remove from bridge
            Ok(())
        }
    }
    
    /// Host-device plugin implementation
    pub struct HostDevicePlugin {
        pub device: String,
    }
    
    impl HostDevicePlugin {
        pub fn new(device: String) -> Self {
            Self { device }
        }
        
        pub async fn setup(&self, container_id: &str, netns_path: &std::path::Path) -> Result<CniResult> {
            // Move host device into container namespace
            Ok(CniResult::default())
        }
        
        pub async fn teardown(&self, container_id: &str, netns_path: &std::path::Path) -> Result<()> {
            // Move device back to host namespace
            Ok(())
        }
    }
    
    /// IPAM host-local implementation
    pub struct HostLocalIpam {
        pub subnet: Ipv4Net,
        pub range_start: Option<Ipv4Addr>,
        pub range_end: Option<Ipv4Addr>,
        pub gateway: Option<Ipv4Addr>,
        pub routes: Vec<Route>,
    }
    
    impl HostLocalIpam {
        pub fn new(subnet: Ipv4Net) -> Self {
            Self {
                subnet,
                range_start: None,
                range_end: None,
                gateway: Some(subnet.network() + 1),
                routes: vec![],
            }
        }
        
        pub fn allocate(&mut self, container_id: &str) -> Result<IpConfig> {
            // Simple allocation - in reality would use file-based locking
            let ip = self.subnet.network() + 2; // Skip gateway
            Ok(IpConfig {
                version: "4".to_string(),
                interface: "eth0".to_string(),
                address: format!("{}/{}", ip, self.subnet.prefix_len()),
                gateway: self.gateway.map(|g| g.to_string()),
            })
        }
        
        pub fn release(&mut self, container_id: &str) -> Result<()> {
            // Release IP back to pool
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    
    #[tokio::test]
    async fn test_cni_service_creation() {
        let temp_dir = TempDir::new().unwrap();
        let config = crate::config::CniConfig {
            bin_dir: temp_dir.path().join("bin"),
            conf_dir: temp_dir.path().join("conf"),
            conf_template: None,
        };
        
        tokio::fs::create_dir_all(&config.bin_dir).await.unwrap();
        tokio::fs::create_dir_all(&config.conf_dir).await.unwrap();
        
        let service = CniService::new(&config).await.unwrap();
        assert_eq!(service.networks.len(), 0);
    }
}