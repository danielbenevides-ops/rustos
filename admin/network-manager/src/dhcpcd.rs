use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DhcpcdStatus {
    pub interface: String,
    pub running: bool,
    pub pid: Option<u32>,
    pub ip_address: Option<String>,
    pub netmask: Option<String>,
    pub gateway: Option<String>,
    pub dns_servers: Vec<String>,
    pub lease_time: Option<u32>,
    pub renew_time: Option<u32>,
    pub rebind_time: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DhcpcdLease {
    pub interface: String,
    pub ip_address: String,
    pub netmask: String,
    pub gateway: Option<String>,
    pub dns_servers: Vec<String>,
    pub server_id: Option<String>,
    pub lease_time: u32,
    pub renewal_time: u32,
    pub rebinding_time: u32,
    pub start_time: u64,
    pub end_time: u64,
}

pub struct DhcpcdManager;

impl DhcpcdManager {
    pub fn new() -> Self {
        Self
    }

    pub fn start(&self, interface: Option<&str>) -> Result<()> {
        let mut cmd = Command::new("dhcpcd");
        if let Some(iface) = interface {
            cmd.args([iface]);
        }
        let output = cmd.output().context("Failed to start dhcpcd")?;
        
        if !output.status.success() {
            anyhow::bail!("dhcpcd start failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn stop(&self, interface: Option<&str>) -> Result<()> {
        let mut cmd = Command::new("dhcpcd");
        cmd.arg("-k");
        if let Some(iface) = interface {
            cmd.arg(iface);
        }
        let output = cmd.output().context("Failed to stop dhcpcd")?;
        
        if !output.status.success() {
            anyhow::bail!("dhcpcd stop failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn restart(&self, interface: Option<&str>) -> Result<()> {
        self.stop(interface)?;
        std::thread::sleep(std::time::Duration::from_millis(500));
        self.start(interface)
    }

    pub fn status(&self) -> Result<String> {
        let output = Command::new("dhcpcd")
            .args(["-U"])
            .output()
            .context("Failed to get dhcpcd status")?;

        if !output.status.success() {
            anyhow::bail!("dhcpcd status failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }

    pub fn leases(&self) -> Result<Vec<DhcpcdLease>> {
        let output = Command::new("dhcpcd")
            .args(["-l"])
            .output()
            .context("Failed to get dhcpcd leases")?;

        if !output.status.success() {
            anyhow::bail!("dhcpcd leases failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut leases = Vec::new();

        for line in stdout.lines() {
            if line.starts_with("interface") {
                continue;
            }
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2 {
                leases.push(DhcpcdLease {
                    interface: parts[0].to_string(),
                    ip_address: parts[1].to_string(),
                    netmask: parts.get(2).unwrap_or(&"").to_string(),
                    gateway: parts.get(3).map(|s| s.to_string()),
                    dns_servers: Vec::new(),
                    server_id: parts.get(4).map(|s| s.to_string()),
                    lease_time: parts.get(5).and_then(|s| s.parse().ok()).unwrap_or(0),
                    renewal_time: parts.get(6).and_then(|s| s.parse().ok()).unwrap_or(0),
                    rebinding_time: parts.get(7).and_then(|s| s.parse().ok()).unwrap_or(0),
                    start_time: parts.get(8).and_then(|s| s.parse().ok()).unwrap_or(0),
                    end_time: parts.get(9).and_then(|s| s.parse().ok()).unwrap_or(0),
                });
            }
        }

        Ok(leases)
    }

    pub fn release(&self, interface: &str) -> Result<()> {
        let output = Command::new("dhcpcd")
            .args(["-x", interface])
            .output()
            .context("Failed to release lease")?;

        if !output.status.success() {
            anyhow::bail!("dhcpcd release failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn renew(&self, interface: &str) -> Result<()> {
        let output = Command::new("dhcpcd")
            .args(["-n", interface])
            .output()
            .context("Failed to renew lease")?;

        if !output.status.success() {
            anyhow::bail!("dhcpcd renew failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn get_interface_status(&self, interface: &str) -> Result<DhcpcdStatus> {
        let leases = self.leases()?;
        if let Some(lease) = leases.iter().find(|l| l.interface == interface) {
            Ok(DhcpcdStatus {
                interface: lease.interface.clone(),
                running: true,
                pid: None,
                ip_address: Some(lease.ip_address.clone()),
                netmask: Some(lease.netmask.clone()),
                gateway: lease.gateway.clone(),
                dns_servers: lease.dns_servers.clone(),
                lease_time: Some(lease.lease_time),
                renew_time: Some(lease.renewal_time),
                rebind_time: Some(lease.rebinding_time),
            })
        } else {
            Ok(DhcpcdStatus {
                interface: interface.to_string(),
                running: false,
                pid: None,
                ip_address: None,
                netmask: None,
                gateway: None,
                dns_servers: Vec::new(),
                lease_time: None,
                renew_time: None,
                rebind_time: None,
            })
        }
    }
}

impl fmt::Display for DhcpcdLease {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:<12} {:<15} {:<15} {:<15} {}", 
            self.interface, self.ip_address, self.netmask, 
            self.gateway.as_deref().unwrap_or("-"), self.lease_time)
    }
}

use std::fmt;