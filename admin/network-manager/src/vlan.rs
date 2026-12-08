use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VlanInterface {
    pub name: String,
    pub parent: String,
    pub vlan_id: u16,
    pub protocol: String,
    pub state: String,
    pub ip_addresses: Vec<String>,
}

pub struct VlanManager;

impl VlanManager {
    pub fn new() -> Self {
        Self
    }

    pub fn list_vlans(&self) -> Result<Vec<VlanInterface>> {
        let output = Command::new("ip")
            .args(["-json", "link", "show", "type", "vlan"])
            .output()
            .context("Failed to run ip link show type vlan")?;

        if !output.status.success() {
            anyhow::bail!("ip link show vlan failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        let links: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout)?;
        let mut vlans = Vec::new();

        for link in links {
            let name = link["ifname"].as_str().unwrap_or("").to_string();
            if name.is_empty() { continue; }

            let vlan_info = link["linkinfo"]["info_data"].as_object();
            let vlan_id = vlan_info.and_then(|o| o["id"].as_u64()).unwrap_or(0) as u16;
            let protocol = vlan_info.and_then(|o| o["protocol"].as_str()).unwrap_or("802.1Q").to_string();
            
            let parent = link["master"].as_str().unwrap_or("").to_string();
            
            let state = match link["operstate"].as_str().unwrap_or("unknown") {
                "UP" => "UP",
                "DOWN" => "DOWN",
                _ => "UNKNOWN",
            }.to_string();

            let ip_addresses = self.get_ip_addresses(&name).unwrap_or_default();

            vlans.push(VlanInterface {
                name,
                parent,
                vlan_id,
                protocol,
                state,
                ip_addresses,
            });
        }

        Ok(vlans)
    }

    fn get_ip_addresses(&self, interface: &str) -> Result<Vec<String>> {
        let output = Command::new("ip")
            .args(["-json", "addr", "show", "dev", interface])
            .output()
            .context("Failed to run ip addr show")?;

        if !output.status.success() {
            return Ok(Vec::new());
        }

        let addrs: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout)?;
        let mut ips = Vec::new();

        for addr in addrs {
            if let Some(local) = addr["local"].as_str() {
                let prefix = addr["prefixlen"].as_u64().unwrap_or(32);
                ips.push(format!("{}/{}", local, prefix));
            }
        }

        Ok(ips)
    }

    pub fn get_vlan(&self, name: &str) -> Result<VlanInterface> {
        let vlans = self.list_vlans()?;
        vlans.into_iter()
            .find(|v| v.name == name)
            .context(format!("VLAN interface '{}' not found", name))
    }

    pub fn create_vlan(&self, parent: &str, vlan_id: u16) -> Result<()> {
        let name = format!("{}.{}", parent, vlan_id);
        
        let output = Command::new("ip")
            .args(["link", "add", "link", parent, "name", &name, "type", "vlan", "id", &vlan_id.to_string()])
            .output()
            .context("Failed to create VLAN interface")?;

        if !output.status.success() {
            anyhow::bail!("ip link add vlan failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        // Bring interface up
        let output = Command::new("ip")
            .args(["link", "set", &name, "up"])
            .output()
            .context("Failed to bring VLAN interface up")?;
        
        if !output.status.success() {
            anyhow::bail!("ip link set vlan up failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(())
    }

    pub fn delete_vlan(&self, name: &str) -> Result<()> {
        let output = Command::new("ip")
            .args(["link", "delete", name])
            .output()
            .context("Failed to delete VLAN interface")?;

        if !output.status.success() {
            anyhow::bail!("ip link delete vlan failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }
}

impl fmt::Display for VlanInterface {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:<12} {:<12} {:<6} {:<10} {:<6} {}", 
            self.name, self.parent, self.vlan_id, self.protocol, self.state, self.ip_addresses.join(", "))
    }
}

impl VlanInterface {
    pub fn detailed(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("VLAN Interface: {}\n", self.name));
        out.push_str(&format!("  Parent:      {}\n", self.parent));
        out.push_str(&format!("  VLAN ID:     {}\n", self.vlan_id));
        out.push_str(&format!("  Protocol:    {}\n", self.protocol));
        out.push_str(&format!("  State:       {}\n", self.state));
        out.push_str("  IP Addresses:\n");
        for ip in &self.ip_addresses {
            out.push_str(&format!("    {}\n", ip));
        }
        out
    }
}

use std::fmt;