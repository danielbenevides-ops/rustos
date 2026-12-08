//! CNI types and protocols for rustos-cni

use serde::{Deserialize, Serialize};
use ipnet::IpNet;
use std::collections::HashMap;

/// CNI version
pub const CNI_VERSION: &str = "1.0.0";

/// CNI command types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum CniCommand {
    Add,
    Del,
    Check,
    Version,
}

/// CNI request (input to plugin)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CniRequest {
    pub cni_version: String,
    pub command: CniCommand,
    pub container_id: String,
    pub netns: String,
    pub if_name: String,
    pub args: String,
    pub path: Option<String>,
    #[serde(flatten)]
    pub plugin_config: serde_json::Value,
}

/// CNI response (output from plugin)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CniResponse {
    pub cni_version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interfaces: Option<Vec<Interface>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ips: Option<Vec<IpConfig>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub routes: Option<Vec<Route>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dns: Option<DnsConfig>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prev_result: Option<serde_json::Value>,
}

/// Network interface
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Interface {
    pub name: String,
    pub mac: Option<String>,
    pub sandbox: Option<String>,
}

/// IP configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpConfig {
    pub version: String,
    pub interface: Option<String>,
    pub address: IpNet,
    pub gateway: Option<IpNet>,
}

/// Route
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Route {
    pub dst: IpNet,
    pub gw: Option<IpNet>,
}

/// DNS configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsConfig {
    pub nameservers: Vec<String>,
    pub domain: Option<String>,
    pub search: Vec<String>,
    pub options: Vec<String>,
}

/// CNI error
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CniError {
    pub code: u32,
    pub msg: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
}

/// Plugin types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PluginType {
    /// Main plugins
    Bridge,
    Ipvlan,
    Macvlan,
    Vlan,
    Ptp,
    HostDevice,
    Loopback,
    
    /// IPAM plugins
    HostLocal,
    Dhcp,
    Static,
    
    /// Meta plugins
    Flannel,
    Tun,
    Vrf,
    
    /// Filtering plugins
    Firewall,
    Bandwidth,
    Portmap,
    Tuning,
    Sbr,
    
    /// DNS
    Dnsname,
}

/// Network config for main plugins
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BridgeConfig {
    pub name: String,
    pub bridge: Option<String>,
    pub is_gateway: Option<bool>,
    pub ip_masq: Option<bool>,
    pub ipam: IpamConfig,
    pub dns: Option<DnsConfig>,
    pub mtu: Option<u32>,
    pub hairpin_mode: Option<bool>,
    pub vlan: Option<u16>,
    pub promisc_mode: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MacvlanConfig {
    pub name: String,
    pub master: String,
    pub mode: Option<String>,
    pub ipam: IpamConfig,
    pub dns: Option<DnsConfig>,
    pub mtu: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpvlanConfig {
    pub name: String,
    pub master: String,
    pub mode: Option<String>,
    pub ipam: IpamConfig,
    pub dns: Option<DnsConfig>,
    pub mtu: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VlanConfig {
    pub name: String,
    pub master: String,
    pub id: u16,
    pub ipam: IpamConfig,
    pub dns: Option<DnsConfig>,
    pub mtu: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostDeviceConfig {
    pub name: String,
    pub device: String,
    pub ipam: IpamConfig,
    pub dns: Option<DnsConfig>,
}

/// IPAM config
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpamConfig {
    #[serde(rename = "type")]
    pub ipam_type: String,
    pub subnet: Option<String>,
    pub range: Option<String>,
    pub gateway: Option<String>,
    pub routes: Option<Vec<Route>>,
    pub data_dir: Option<String>,
    pub ranges: Option<Vec<Vec<IpamRange>>>,
    pub args: Option<HashMap<String, String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpamRange {
    pub subnet: String,
    pub range_start: Option<String>,
    pub range_end: Option<String>,
    pub gateway: Option<String>,
}

/// Filtering plugin configs
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FirewallConfig {
    pub name: String,
    pub backend: Option<String>, // iptables, nftables
    pub rules: Option<Vec<FirewallRule>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FirewallRule {
    pub action: String, // allow, deny
    pub direction: String, // in, out
    pub protocol: Option<String>,
    pub src: Option<String>,
    pub dst: Option<String>,
    pub src_port: Option<String>,
    pub dst_port: Option<String>,
    pub icmp_type: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortmapConfig {
    pub name: String,
    pub capabilities: Option<PortmapCapabilities>,
    pub condition: Option<String>,
    pub external_set_mark: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortmapCapabilities {
    pub portmap: bool,
    pub dns: bool,
    pub host_port: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TuningConfig {
    pub name: String,
    pub sysctl: Option<HashMap<String, String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsnameConfig {
    pub name: String,
    pub domain: Option<String>,
    pub zone: Option<String>,
    pub dns: Option<DnsConfig>,
}

/// Network config list
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkConfigList {
    pub cni_version: String,
    pub name: String,
    pub plugins: Vec<PluginConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginConfig {
    #[serde(rename = "type")]
    pub plugin_type: String,
    #[serde(flatten)]
    pub config: serde_json::Value,
}

/// Runtime configuration
#[derive(Debug, Clone, Default)]
pub struct RuntimeConfig {
    pub cni_version: String,
    pub command: CniCommand,
    pub container_id: String,
    pub netns: String,
    pub if_name: String,
    pub args: String,
    pub path: Option<String>,
}

impl RuntimeConfig {
    pub fn from_env() -> Self {
        Self {
            cni_version: std::env::var("CNI_VERSION").unwrap_or_else(|_| CNI_VERSION.to_string()),
            command: std::env::var("CNI_COMMAND")
                .map(|s| match s.as_str() {
                    "ADD" => CniCommand::Add,
                    "DEL" => CniCommand::Del,
                    "CHECK" => CniCommand::Check,
                    "VERSION" => CniCommand::Version,
                    _ => CniCommand::Add,
                })
                .unwrap_or(CniCommand::Add),
            container_id: std::env::var("CNI_CONTAINERID").unwrap_or_default(),
            netns: std::env::var("CNI_NETNS").unwrap_or_default(),
            if_name: std::env::var("CNI_IFNAME").unwrap_or_else(|_| "eth0".to_string()),
            args: std::env::var("CNI_ARGS").unwrap_or_default(),
            path: std::env::var("CNI_PATH").ok(),
        }
    }
}

/// Plugin result helper
impl CniResponse {
    pub fn success() -> Self {
        Self {
            cni_version: CNI_VERSION.to_string(),
            interfaces: None,
            ips: None,
            routes: None,
            dns: None,
            prev_result: None,
        }
    }
    
    pub fn error(code: u32, msg: String, details: Option<String>) -> CniError {
        CniError { code, msg, details }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_cni_version() {
        assert_eq!(CNI_VERSION, "1.0.0");
    }
    
    #[test]
    fn test_runtime_config_from_env() {
        // Test default values
        let config = RuntimeConfig::from_env();
        assert_eq!(config.cni_version, CNI_VERSION);
    }
}