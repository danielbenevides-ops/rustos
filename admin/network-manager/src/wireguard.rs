use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WireGuardInterface {
    pub name: String,
    pub private_key: Option<String>,
    pub public_key: String,
    pub listen_port: Option<u16>,
    pub fwmark: Option<u32>,
    pub peers: Vec<WireGuardPeer>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WireGuardPeer {
    pub public_key: String,
    pub preshared_key: Option<String>,
    pub endpoint: Option<String>,
    pub allowed_ips: Vec<String>,
    pub latest_handshake: Option<u64>,
    pub transfer_rx: u64,
    pub transfer_tx: u64,
    pub persistent_keepalive: Option<u16>,
}

pub struct WireGuardManager;

impl WireGuardManager {
    pub fn new() -> Self {
        Self
    }

    pub fn list_interfaces(&self) -> Result<Vec<WireGuardInterface>> {
        let output = Command::new("wg")
            .args(["show", "all", "dump"])
            .output()
            .context("Failed to run wg show")?;

        if !output.status.success() {
            anyhow::bail!("wg show failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut interfaces = Vec::new();
        let mut current_iface: Option<WireGuardInterface> = None;

        for line in stdout.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.is_empty() { continue; }

            match parts[0] {
                "iface" => {
                    if let Some(iface) = current_iface.take() {
                        interfaces.push(iface);
                    }
                    current_iface = Some(WireGuardInterface {
                        name: parts[1].to_string(),
                        private_key: if parts[2] != "(none)" { Some(parts[2].to_string()) } else { None },
                        public_key: parts[3].to_string(),
                        listen_port: parts[4].parse().ok(),
                        fwmark: parts[5].parse().ok(),
                        peers: Vec::new(),
                    });
                }
                "peer" => {
                    if let Some(ref mut iface) = current_iface {
                        iface.peers.push(WireGuardPeer {
                            public_key: parts[1].to_string(),
                            preshared_key: if parts[2] != "(none)" { Some(parts[2].to_string()) } else { None },
                            endpoint: if parts[3] != "(none)" { Some(parts[3].to_string()) } else { None },
                            allowed_ips: parts[4].split(',').map(|s| s.to_string()).collect(),
                            latest_handshake: parts[5].parse().ok(),
                            transfer_rx: parts[6].parse().unwrap_or(0),
                            transfer_tx: parts[7].parse().unwrap_or(0),
                            persistent_keepalive: parts[8].parse().ok(),
                        });
                    }
                }
                _ => {}
            }
        }

        if let Some(iface) = current_iface {
            interfaces.push(iface);
        }

        Ok(interfaces)
    }

    pub fn get_interface(&self, name: &str) -> Result<WireGuardInterface> {
        let interfaces = self.list_interfaces()?;
        interfaces.into_iter()
            .find(|i| i.name == name)
            .context(format!("WireGuard interface '{}' not found", name))
    }

    pub fn create_interface(&self, name: &str, private_key: &str, listen_port: Option<u16>) -> Result<()> {
        // Create the interface
        let output = Command::new("ip")
            .args(["link", "add", name, "type", "wireguard"])
            .output()
            .context("Failed to create WireGuard interface")?;

        if !output.status.success() {
            anyhow::bail!("ip link add failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        // Set private key
        let output = Command::new("wg")
            .args(["set", name, "private-key", "/dev/stdin"])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .context("Failed to run wg set")?;

        if let Some(mut stdin) = output.stdin {
            use std::io::Write;
            stdin.write_all(private_key.as_bytes())?;
        }
        let output = output.wait_with_output()?;
        if !output.status.success() {
            anyhow::bail!("wg set private-key failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        // Set listen port if provided
        if let Some(port) = listen_port {
            let output = Command::new("wg")
                .args(["set", name, "listen-port", &port.to_string()])
                .output()
                .context("Failed to set listen port")?;
            if !output.status.success() {
                anyhow::bail!("wg set listen-port failed: {}", String::from_utf8_lossy(&output.stderr));
            }
        }

        // Bring interface up
        let output = Command::new("ip")
            .args(["link", "set", name, "up"])
            .output()
            .context("Failed to bring interface up")?;
        if !output.status.success() {
            anyhow::bail!("ip link set up failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(())
    }

    pub fn delete_interface(&self, name: &str) -> Result<()> {
        let output = Command::new("ip")
            .args(["link", "delete", name])
            .output()
            .context("Failed to delete WireGuard interface")?;

        if !output.status.success() {
            anyhow::bail!("ip link delete failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn add_peer(&self, interface: &str, public_key: &str, endpoint: Option<&str>, 
                    allowed_ips: &[String], persistent_keepalive: Option<u16>) -> Result<()> {
        let mut args = vec!["set", interface, "peer", public_key];
        
        if let Some(ep) = endpoint {
            args.extend(["endpoint", ep]);
        }
        
        if !allowed_ips.is_empty() {
            args.extend(["allowed-ips", &allowed_ips.join(",")]);
        }
        
        if let Some(ka) = persistent_keepalive {
            args.extend(["persistent-keepalive", &ka.to_string()]);
        }

        let output = Command::new("wg")
            .args(&args)
            .output()
            .context("Failed to add WireGuard peer")?;

        if !output.status.success() {
            anyhow::bail!("wg set peer failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn remove_peer(&self, interface: &str, public_key: &str) -> Result<()> {
        let output = Command::new("wg")
            .args(["set", interface, "peer", public_key, "remove"])
            .output()
            .context("Failed to remove WireGuard peer")?;

        if !output.status.success() {
            anyhow::bail!("wg set peer remove failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn set_endpoint(&self, interface: &str, public_key: &str, endpoint: &str) -> Result<()> {
        let output = Command::new("wg")
            .args(["set", interface, "peer", public_key, "endpoint", endpoint])
            .output()
            .context("Failed to set WireGuard peer endpoint")?;

        if !output.status.success() {
            anyhow::bail!("wg set endpoint failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn set_allowed_ips(&self, interface: &str, public_key: &str, allowed_ips: &[String]) -> Result<()> {
        let output = Command::new("wg")
            .args(["set", interface, "peer", public_key, "allowed-ips", &allowed_ips.join(",")])
            .output()
            .context("Failed to set WireGuard peer allowed IPs")?;

        if !output.status.success() {
            anyhow::bail!("wg set allowed-ips failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn generate_keys(&self) -> Result<(String, String)> {
        // Generate private key
        let output = Command::new("wg")
            .args(["genkey"])
            .output()
            .context("Failed to generate private key")?;

        if !output.status.success() {
            anyhow::bail!("wg genkey failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        let private_key = String::from_utf8_lossy(&output.stdout).trim().to_string();

        // Generate public key from private key
        let output = Command::new("wg")
            .args(["pubkey"])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .context("Failed to run wg pubkey")?;

        if let Some(mut stdin) = output.stdin {
            use std::io::Write;
            stdin.write_all(private_key.as_bytes())?;
        }
        let output = output.wait_with_output()?;
        if !output.status.success() {
            anyhow::bail!("wg pubkey failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        let public_key = String::from_utf8_lossy(&output.stdout).trim().to_string();

        Ok((private_key, public_key))
    }

    pub fn private_to_public(&self, private_key: &str) -> Result<String> {
        let output = Command::new("wg")
            .args(["pubkey"])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .context("Failed to run wg pubkey")?;

        if let Some(mut stdin) = output.stdin {
            use std::io::Write;
            stdin.write_all(private_key.as_bytes())?;
        }
        let output = output.wait_with_output()?;
        if !output.status.success() {
            anyhow::bail!("wg pubkey failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        let public_key = String::from_utf8_lossy(&output.stdout).trim().to_string();

        Ok(public_key)
    }
}

impl fmt::Display for WireGuardInterface {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:<15} {:<44} {:<6} {} peers", 
            self.name, self.public_key, 
            self.listen_port.map(|p| p.to_string()).unwrap_or("-".to_string()),
            self.peers.len())
    }
}

impl fmt::Display for WireGuardPeer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "  Peer: {:<44} Endpoint: {:<21} Allowed: {} Rx: {} Tx: {}", 
            self.public_key, 
            self.endpoint.as_deref().unwrap_or("-"),
            self.allowed_ips.join(","),
            self.transfer_rx,
            self.transfer_tx)
    }
}

impl WireGuardInterface {
    pub fn detailed(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("Interface: {}\n", self.name));
        out.push_str(&format!("  Public Key:  {}\n", self.public_key));
        if let Some(pk) = &self.private_key {
            out.push_str(&format!("  Private Key: {}\n", pk));
        }
        if let Some(port) = self.listen_port {
            out.push_str(&format!("  Listen Port: {}\n", port));
        }
        if let Some(fwmark) = self.fwmark {
            out.push_str(&format!("  Fwmark:      {}\n", fwmark));
        }
        out.push_str(&format!("  Peers:       {}\n", self.peers.len()));
        
        for peer in &self.peers {
            out.push_str(&format!("\n  Peer: {}\n", peer.public_key));
            if let Some(psk) = &peer.preshared_key {
                out.push_str(&format!("    Preshared Key: {}\n", psk));
            }
            if let Some(ep) = &peer.endpoint {
                out.push_str(&format!("    Endpoint:      {}\n", ep));
            }
            out.push_str(&format!("    Allowed IPs:   {}\n", peer.allowed_ips.join(", ")));
            if let Some(hs) = peer.latest_handshake {
                out.push_str(&format!("    Latest Handshake: {}\n", hs));
            }
            out.push_str(&format!("    Transfer:      Rx {} bytes, Tx {} bytes\n", peer.transfer_rx, peer.transfer_tx));
            if let Some(ka) = peer.persistent_keepalive {
                out.push_str(&format!("    Keepalive:     {}s\n", ka));
            }
        }
        
        out
    }
}

use std::fmt;