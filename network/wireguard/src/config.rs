//! Configuration types for WireGuard

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::path::PathBuf;
use std::time::Duration;
use serde::{Deserialize, Serialize};
use ipnet::IpNet;
use crate::{Error, Result};
use crate::key::{PrivateKey, PublicKey, PresharedKey};

/// WireGuard configuration (compatible with wg-quick format)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WireGuardConfig {
    pub interface: InterfaceConfig,
    pub peers: Vec<ConfigPeerConfig>,
}

/// Interface configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterfaceConfig {
    pub name: String,
    pub private_key: PrivateKey,
    pub listen_port: Option<u16>,
    pub fwmark: Option<u32>,
    pub addresses: Vec<IpNet>,
    pub mtu: Option<u16>,
    pub dns: Vec<IpAddr>,
    pub dns_search: Vec<String>,
    pub table: Option<String>,
    pub pre_up: Vec<String>,
    pub post_up: Vec<String>,
    pub pre_down: Vec<String>,
    pub post_down: Vec<String>,
    pub save_config: bool,
}

impl InterfaceConfig {
    pub fn new(name: String, private_key: PrivateKey) -> Self {
        Self {
            name,
            private_key,
            listen_port: None,
            fwmark: None,
            addresses: Vec::new(),
            mtu: Some(1420),
            dns: Vec::new(),
            dns_search: Vec::new(),
            table: None,
            pre_up: Vec::new(),
            post_up: Vec::new(),
            pre_down: Vec::new(),
            post_down: Vec::new(),
            save_config: false,
        }
    }
}

/// Peer configuration (for config file)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigPeerConfig {
    pub public_key: PublicKey,
    pub preshared_key: Option<PresharedKey>,
    pub endpoint: Option<SocketAddr>,
    pub allowed_ips: Vec<IpNet>,
    pub persistent_keepalive: Option<u16>,
}

impl ConfigPeerConfig {
    pub fn new(public_key: PublicKey) -> Self {
        Self {
            public_key,
            preshared_key: None,
            endpoint: None,
            allowed_ips: Vec::new(),
            persistent_keepalive: None,
        }
    }
}

/// Parse wg-quick configuration file
pub fn parse_wg_quick_config(content: &str) -> Result<WireGuardConfig> {
    let mut interface = None;
    let mut peers = Vec::new();
    let mut current_section = String::new();
    let mut current_peer: Option<ConfigPeerConfig> = None;

    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        if line.starts_with('[') && line.ends_with(']') {
            // Save previous peer if exists
            if let Some(peer) = current_peer.take() {
                peers.push(peer);
            }

            current_section = line[1..line.len()-1].to_string();
            if current_section == "Peer" {
                current_peer = None; // Will be initialized when we see PublicKey
            }
            continue;
        }

        if let Some(eq_pos) = line.find('=') {
            let key = line[..eq_pos].trim();
            let value = line[eq_pos+1..].trim();

            match current_section.as_str() {
                "Interface" => {
                    if interface.is_none() {
                        interface = Some(InterfaceConfig::new(String::new(), PrivateKey::generate()));
                    }
                    if let Some(ref mut iface) = interface {
                        parse_interface_key(iface, key, value)?;
                    }
                }
                "Peer" => {
                    if current_peer.is_none() {
                        // Will be initialized when we see PublicKey
                    }
                    if let Some(ref mut peer) = current_peer {
                        parse_peer_key(peer, key, value)?;
                    }
                }
                _ => {}
            }
        }
    }

    // Save last peer
    if let Some(peer) = current_peer {
        peers.push(peer);
    }

    let interface = interface.ok_or(Error::Config("Missing [Interface] section".into()))?;

    Ok(WireGuardConfig { interface, peers })
}

fn parse_interface_key(iface: &mut InterfaceConfig, key: &str, value: &str) -> Result<()> {
    match key {
        "PrivateKey" => iface.private_key = value.parse()?,
        "ListenPort" => iface.listen_port = Some(value.parse()?),
        "FwMark" => iface.fwmark = Some(value.parse()?),
        "Address" => {
            for addr in value.split(',') {
                iface.addresses.push(addr.trim().parse()?);
            }
        }
        "MTU" => iface.mtu = Some(value.parse()?),
        "DNS" => {
            for dns in value.split(',') {
                iface.dns.push(dns.trim().parse()?);
            }
        }
        "DNS" => {
            iface.dns_search = value.split(',').map(|s| s.trim().to_string()).collect();
        }
        "Table" => iface.table = Some(value.to_string()),
        "PreUp" => iface.pre_up.push(value.to_string()),
        "PostUp" => iface.post_up.push(value.to_string()),
        "PreDown" => iface.pre_down.push(value.to_string()),
        "PostDown" => iface.post_down.push(value.to_string()),
        "SaveConfig" => iface.save_config = value.parse()?,
        _ => {}
    }
    Ok(())
}

fn parse_peer_key(peer: &mut ConfigPeerConfig, key: &str, value: &str) -> Result<()> {
    match key {
        "PublicKey" => {
            if peer.public_key.to_string().is_empty() {
                peer.public_key = value.parse()?;
            }
        }
        "PresharedKey" => peer.preshared_key = Some(value.parse()?),
        "Endpoint" => peer.endpoint = Some(value.parse()?),
        "AllowedIPs" => {
            for ip in value.split(',') {
                peer.allowed_ips.push(ip.trim().parse()?);
            }
        }
        "PersistentKeepalive" => peer.persistent_keepalive = Some(value.parse()?),
        _ => {}
    }
    Ok(())
}

/// Generate wg-quick configuration
pub fn generate_wg_quick_config(config: &WireGuardConfig) -> String {
    let mut out = String::new();

    out.push_str("[Interface]\n");
    out.push_str(&format!("PrivateKey = {}\n", config.interface.private_key));
    if let Some(port) = config.interface.listen_port {
        out.push_str(&format!("ListenPort = {}\n", port));
    }
    if let Some(fwmark) = config.interface.fwmark {
        out.push_str(&format!("FwMark = {}\n", fwmark));
    }
    if !config.interface.addresses.is_empty() {
        out.push_str(&format!("Address = {}\n", config.interface.addresses.iter().map(|a| a.to_string()).collect::<Vec<_>>().join(", ")));
    }
    if let Some(mtu) = config.interface.mtu {
        out.push_str(&format!("MTU = {}\n", mtu));
    }
    if !config.interface.dns.is_empty() {
        out.push_str(&format!("DNS = {}\n", config.interface.dns.iter().map(|a| a.to_string()).collect::<Vec<_>>().join(", ")));
    }
    if !config.interface.dns_search.is_empty() {
        out.push_str(&format!("DNS = {}\n", config.interface.dns_search.join(", ")));
    }
    if let Some(table) = &config.interface.table {
        out.push_str(&format!("Table = {}\n", table));
    }
    for cmd in &config.interface.pre_up {
        out.push_str(&format!("PreUp = {}\n", cmd));
    }
    for cmd in &config.interface.post_up {
        out.push_str(&format!("PostUp = {}\n", cmd));
    }
    for cmd in &config.interface.pre_down {
        out.push_str(&format!("PreDown = {}\n", cmd));
    }
    for cmd in &config.interface.post_down {
        out.push_str(&format!("PostDown = {}\n", cmd));
    }
    if config.interface.save_config {
        out.push_str("SaveConfig = true\n");
    }
    out.push('\n');

    for peer in &config.peers {
        out.push_str("[Peer]\n");
        out.push_str(&format!("PublicKey = {}\n", peer.public_key));
        if let Some(psk) = &peer.preshared_key {
            out.push_str(&format!("PresharedKey = {}\n", psk));
        }
        if let Some(endpoint) = &peer.endpoint {
            out.push_str(&format!("Endpoint = {}\n", endpoint));
        }
        if !peer.allowed_ips.is_empty() {
            out.push_str(&format!("AllowedIPs = {}\n", peer.allowed_ips.iter().map(|a| a.to_string()).collect::<Vec<_>>().join(", ")));
        }
        if let Some(ka) = peer.persistent_keepalive {
            out.push_str(&format!("PersistentKeepalive = {}\n", ka));
        }
        out.push('\n');
    }

    out
}

/// Load configuration from file
pub fn load_config(path: &PathBuf) -> Result<WireGuardConfig> {
    let content = std::fs::read_to_string(path)?;
    parse_wg_quick_config(&content)
}

/// Save configuration to file
pub fn save_config(path: &PathBuf, config: &WireGuardConfig) -> Result<()> {
    let content = generate_wg_quick_config(config);
    std::fs::write(path, content)?;
    Ok(())
}

/// Network configuration for WireGuard device
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkConfig {
    pub device: String,
    pub address: IpNet,
    pub peers: Vec<PeerNetworkConfig>,
    pub routes: Vec<RouteConfig>,
    pub dns: Vec<IpAddr>,
    pub mtu: Option<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeerNetworkConfig {
    pub public_key: PublicKey,
    pub allowed_ips: Vec<IpNet>,
    pub endpoint: Option<SocketAddr>,
    pub persistent_keepalive: Option<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteConfig {
    pub network: IpNet,
    pub gateway: Option<IpAddr>,
    pub metric: Option<u32>,
}