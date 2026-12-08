use anyhow::{Context, Result};
use ipnet::IpNet;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::net::IpAddr;
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkInterface {
    pub name: String,
    pub index: u32,
    pub mac: Option<String>,
    pub mtu: u16,
    pub state: InterfaceState,
    pub ip_addresses: Vec<IpAddress>,
    pub flags: Vec<String>,
    pub stats: InterfaceStats,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpAddress {
    pub ip: IpAddr,
    pub prefix: u8,
    pub scope: String,
    pub valid_lft: Option<u64>,
    pub preferred_lft: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum InterfaceState {
    Up,
    Down,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct InterfaceStats {
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub rx_packets: u64,
    pub tx_packets: u64,
    pub rx_errors: u64,
    pub tx_errors: u64,
    pub rx_dropped: u64,
    pub tx_dropped: u64,
}

pub struct InterfaceManager;

impl InterfaceManager {
    pub fn new() -> Self {
        Self
    }

    pub fn list_interfaces(&self) -> Result<Vec<NetworkInterface>> {
        let output = Command::new("ip")
            .args(["-json", "link", "show"])
            .output()
            .context("Failed to run ip link show")?;

        if !output.status.success() {
            anyhow::bail!("ip link show failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        let links: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout)?;
        let mut interfaces = Vec::new();

        for link in links {
            let name = link["ifname"].as_str().unwrap_or("").to_string();
            if name.is_empty() { continue; }

            let index = link["ifindex"].as_u64().unwrap_or(0) as u32;
            let mtu = link["mtu"].as_u64().unwrap_or(1500) as u16;
            let mac = link["address"].as_str().map(|s| s.to_string());
            let state = match link["operstate"].as_str().unwrap_or("unknown") {
                "UP" => InterfaceState::Up,
                "DOWN" => InterfaceState::Down,
                _ => InterfaceState::Unknown,
            };

            let flags = link["flags"].as_array()
                .map(|arr| arr.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect())
                .unwrap_or_default();

            let stats = InterfaceStats {
                rx_bytes: link["stats64"]["rx"]["bytes"].as_u64().unwrap_or(0),
                tx_bytes: link["stats64"]["tx"]["bytes"].as_u64().unwrap_or(0),
                rx_packets: link["stats64"]["rx"]["packets"].as_u64().unwrap_or(0),
                tx_packets: link["stats64"]["tx"]["packets"].as_u64().unwrap_or(0),
                rx_errors: link["stats64"]["rx"]["errors"].as_u64().unwrap_or(0),
                tx_errors: link["stats64"]["tx"]["errors"].as_u64().unwrap_or(0),
                rx_dropped: link["stats64"]["rx"]["dropped"].as_u64().unwrap_or(0),
                tx_dropped: link["stats64"]["tx"]["dropped"].as_u64().unwrap_or(0),
            };

            // Get IP addresses
            let ip_addresses = self.get_ip_addresses(&name).unwrap_or_default();

            interfaces.push(NetworkInterface {
                name,
                index,
                mac,
                mtu,
                state,
                ip_addresses,
                flags,
                stats,
            });
        }

        Ok(interfaces)
    }

    fn get_ip_addresses(&self, interface: &str) -> Result<Vec<IpAddress>> {
        let output = Command::new("ip")
            .args(["-json", "addr", "show", "dev", interface])
            .output()
            .context("Failed to run ip addr show")?;

        if !output.status.success() {
            return Ok(Vec::new());
        }

        let addrs: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout)?;
        let mut ip_addresses = Vec::new();

        for addr in addrs {
            let ip_str = addr["local"].as_str().unwrap_or("");
            if ip_str.is_empty() { continue; }

            let ip: IpAddr = ip_str.parse().unwrap();
            let prefix = addr["prefixlen"].as_u64().unwrap_or(32) as u8;
            let scope = addr["scope"].as_str().unwrap_or("global").to_string();
            let valid_lft = addr["valid_life_time"].as_u64();
            let preferred_lft = addr["preferred_life_time"].as_u64();

            ip_addresses.push(IpAddress {
                ip,
                prefix,
                scope,
                valid_lft,
                preferred_lft,
            });
        }

        Ok(ip_addresses)
    }

    pub fn get_interface(&self, name: &str) -> Result<NetworkInterface> {
        let interfaces = self.list_interfaces()?;
        interfaces.into_iter()
            .find(|i| i.name == name)
            .context(format!("Interface '{}' not found", name))
    }

    pub fn up(&self, interface: &str) -> Result<()> {
        let output = Command::new("ip")
            .args(["link", "set", interface, "up"])
            .output()
            .context("Failed to bring interface up")?;

        if !output.status.success() {
            anyhow::bail!("Failed to bring interface up: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn down(&self, interface: &str) -> Result<()> {
        let output = Command::new("ip")
            .args(["link", "set", interface, "down"])
            .output()
            .context("Failed to bring interface down")?;

        if !output.status.success() {
            anyhow::bail!("Failed to bring interface down: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn set_ip(&self, interface: &str, ip: IpAddr, prefix: u8) -> Result<()> {
        // Flush existing addresses first
        let _ = Command::new("ip")
            .args(["addr", "flush", "dev", interface])
            .output();

        self.add_ip(interface, ip, prefix)
    }

    pub fn add_ip(&self, interface: &str, ip: IpAddr, prefix: u8) -> Result<()> {
        let addr = format!("{}/{}", ip, prefix);
        let output = Command::new("ip")
            .args(["addr", "add", &addr, "dev", interface])
            .output()
            .context("Failed to add IP address")?;

        if !output.status.success() {
            anyhow::bail!("Failed to add IP address: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn del_ip(&self, interface: &str, ip: IpAddr) -> Result<()> {
        let addr = format!("{}", ip);
        let output = Command::new("ip")
            .args(["addr", "del", &addr, "dev", interface])
            .output()
            .context("Failed to delete IP address")?;

        if !output.status.success() {
            anyhow::bail!("Failed to delete IP address: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn set_mtu(&self, interface: &str, mtu: u16) -> Result<()> {
        let output = Command::new("ip")
            .args(["link", "set", interface, "mtu", &mtu.to_string()])
            .output()
            .context("Failed to set MTU")?;

        if !output.status.success() {
            anyhow::bail!("Failed to set MTU: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn set_mac(&self, interface: &str, mac: &str) -> Result<()> {
        let output = Command::new("ip")
            .args(["link", "set", interface, "address", mac])
            .output()
            .context("Failed to set MAC address")?;

        if !output.status.success() {
            anyhow::bail!("Failed to set MAC address: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }
}

impl fmt::Display for NetworkInterface {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:<12} {:<8} {:<18} {:<6} ", 
            self.name, 
            match self.state {
                InterfaceState::Up => "UP",
                InterfaceState::Down => "DOWN",
                InterfaceState::Unknown => "UNKNOWN",
            },
            self.mac.as_deref().unwrap_or("-"),
            self.mtu
        )?;
        
        for addr in &self.ip_addresses {
            write!(f, " {}/{}", addr.ip, addr.prefix)?;
        }
        
        Ok(())
    }
}

impl NetworkInterface {
    pub fn detailed(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("Interface: {}\n", self.name));
        out.push_str(&format!("  Index:    {}\n", self.index));
        out.push_str(&format!("  State:    {:?}\n", self.state));
        out.push_str(&format!("  MAC:      {}\n", self.mac.as_deref().unwrap_or("-")));
        out.push_str(&format!("  MTU:      {}\n", self.mtu));
        out.push_str(&format!("  Flags:    {}\n", self.flags.join(", ")));
        
        out.push_str("  IP Addresses:\n");
        for addr in &self.ip_addresses {
            out.push_str(&format!("    {}/{} ({})\n", addr.ip, addr.prefix, addr.scope));
        }
        
        out.push_str("  Statistics:\n");
        out.push_str(&format!("    RX: {} bytes, {} packets, {} errors, {} dropped\n",
            self.stats.rx_bytes, self.stats.rx_packets, self.stats.rx_errors, self.stats.rx_dropped));
        out.push_str(&format!("    TX: {} bytes, {} packets, {} errors, {} dropped\n",
            self.stats.tx_bytes, self.stats.tx_packets, self.stats.tx_errors, self.stats.tx_dropped));
        
        out
    }

    pub fn summary(&self) -> String {
        let ips = self.ip_addresses.iter()
            .map(|a| format!("{}/{}", a.ip, a.prefix))
            .collect::<Vec<_>>()
            .join(", ");
        
        format!("{:<12} {:<8} {:<18} {}", 
            self.name, 
            match self.state {
                InterfaceState::Up => "UP",
                InterfaceState::Down => "DOWN",
                InterfaceState::Unknown => "UNKNOWN",
            },
            self.mac.as_deref().unwrap_or("-"),
            ips
        )
    }
}