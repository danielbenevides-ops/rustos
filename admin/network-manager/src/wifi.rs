use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::process::Command;
use tokio::process::Command as AsyncCommand;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WifiNetwork {
    pub ssid: String,
    pub bssid: String,
    pub signal: i32,
    pub frequency: u32,
    pub channel: u32,
    pub security: String,
    pub flags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WifiProfile {
    pub ssid: String,
    pub password: Option<String>,
    pub auto_connect: bool,
    pub priority: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WifiStatus {
    pub interface: String,
    pub connected: bool,
    pub ssid: Option<String>,
    pub bssid: Option<String>,
    pub signal: Option<i32>,
    pub frequency: Option<u32>,
    pub ip_address: Option<String>,
}

pub struct WifiManager;

impl WifiManager {
    pub fn new() -> Self {
        Self
    }

    pub async fn scan(&self, interface: &str) -> Result<Vec<WifiNetwork>> {
        let output = AsyncCommand::new("iw")
            .args(["dev", interface, "scan"])
            .output()
            .await
            .context("Failed to run iw scan")?;

        if !output.status.success() {
            anyhow::bail!("iw scan failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut networks = Vec::new();
        let mut current_bss: Option<WifiNetwork> = None;

        for line in stdout.lines() {
            let line = line.trim();
            if line.starts_with("BSS ") {
                if let Some(net) = current_bss.take() {
                    networks.push(net);
                }
                let parts: Vec<&str> = line.split_whitespace().collect();
                let bssid = parts.get(1).map_or("", |v| v).to_string();
                let freq_str = parts.get(2).and_then(|s| s.strip_suffix("MHz")).unwrap_or("");
                let frequency = freq_str.parse().unwrap_or(0);
                let channel = self.freq_to_channel(frequency);
                
                current_bss = Some(WifiNetwork {
                    ssid: String::new(),
                    bssid,
                    signal: 0,
                    frequency,
                    channel,
                    security: String::new(),
                    flags: Vec::new(),
                });
            } else if line.starts_with("SSID: ") {
                if let Some(ref mut net) = current_bss {
                    net.ssid = line[6..].to_string();
                }
            } else if line.starts_with("signal: ") {
                if let Some(ref mut net) = current_bss {
                    let sig_str = line[8..].trim_end_matches(" dBm");
                    net.signal = sig_str.parse().unwrap_or(0);
                }
            } else if line.contains("WPA") || line.contains("WEP") || line.contains("RSN") {
                if let Some(ref mut net) = current_bss {
                    if !net.security.is_empty() {
                        net.security.push_str(", ");
                    }
                    net.security.push_str(line.trim());
                }
            } else if line.starts_with("* ") || line.starts_with("  ") {
                if let Some(ref mut net) = current_bss {
                    let flag = line.trim().trim_start_matches("* ").trim();
                    if !flag.is_empty() {
                        net.flags.push(flag.to_string());
                    }
                }
            }
        }

        if let Some(net) = current_bss {
            networks.push(net);
        }

        // Sort by signal strength (strongest first)
        networks.sort_by(|a, b| b.signal.cmp(&a.signal));
        
        Ok(networks)
    }

    fn freq_to_channel(&self, freq: u32) -> u32 {
        if freq >= 2412 && freq <= 2484 {
            if freq == 2484 { return 14; }
            ((freq - 2412) / 5) + 1
        } else if freq >= 5170 && freq <= 5825 {
            ((freq - 5170) / 5) + 34
        } else {
            0
        }
    }

    pub async fn connect(&self, interface: &str, ssid: &str, password: Option<&str>) -> Result<()> {
        // First, check if we have a saved profile
        let profiles = self.list_profiles().await?;
        let has_profile = profiles.iter().any(|p| p.ssid == ssid);

        if !has_profile {
            // Create a temporary connection using nmcli or wpa_supplicant directly
            self.connect_wpa_supplicant(interface, ssid, password).await?;
        } else {
            // Use existing profile
            let output = AsyncCommand::new("nmcli")
                .args(["device", "wifi", "connect", ssid, "ifname", interface])
                .output()
                .await
                .context("Failed to connect using nmcli")?;

            if !output.status.success() {
                anyhow::bail!("nmcli connect failed: {}", String::from_utf8_lossy(&output.stderr));
            }
        }

        Ok(())
    }

    async fn connect_wpa_supplicant(&self, interface: &str, ssid: &str, password: Option<&str>) -> Result<()> {
        // Generate wpa_supplicant config
        let mut config = format!(
            "network={{\n    ssid=\"{}\"\n",
            ssid.replace('"', "\\\"")
        );

        if let Some(pwd) = password {
            if pwd.len() == 64 && pwd.chars().all(|c| c.is_ascii_hexdigit()) {
                config.push_str(&format!("    psk={}\n", pwd));
            } else {
                config.push_str(&format!("    psk=\"{}\"\n", pwd.replace('"', "\\\"")));
            }
        } else {
            config.push_str("    key_mgmt=NONE\n");
        }

        config.push_str("}\n");

        // Write to temporary file
        let config_path = format!("/tmp/wpa_{}.conf", interface);
        tokio::fs::write(&config_path, config).await?;

        // Run wpa_supplicant
        let output = AsyncCommand::new("wpa_supplicant")
            .args(["-B", "-i", interface, "-c", &config_path])
            .output()
            .await
            .context("Failed to start wpa_supplicant")?;

        if !output.status.success() {
            anyhow::bail!("wpa_supplicant failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        // Request DHCP
        let _ = AsyncCommand::new("dhcpcd")
            .arg(interface)
            .output()
            .await;

        Ok(())
    }

    pub async fn disconnect(&self, interface: &str) -> Result<()> {
        let output = AsyncCommand::new("nmcli")
            .args(["device", "disconnect", interface])
            .output()
            .await
            .context("Failed to disconnect")?;

        if !output.status.success() {
            anyhow::bail!("nmcli disconnect failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub async fn list_profiles(&self) -> Result<Vec<WifiProfile>> {
        let output = AsyncCommand::new("nmcli")
            .args(["-t", "-f", "NAME,TYPE", "connection", "show"])
            .output()
            .await
            .context("Failed to list profiles")?;

        if !output.status.success() {
            anyhow::bail!("nmcli connection show failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut profiles = Vec::new();

        for line in stdout.lines() {
            let parts: Vec<&str> = line.split(':').collect();
            if parts.len() >= 2 && parts[1] == "802-11-wireless" {
                profiles.push(WifiProfile {
                    ssid: parts[0].to_string(),
                    password: None, // Passwords are stored encrypted
                    auto_connect: true,
                    priority: 0,
                });
            }
        }

        Ok(profiles)
    }

    pub async fn status(&self, interface: &str) -> Result<WifiStatus> {
        let output = AsyncCommand::new("iw")
            .args(["dev", interface, "link"])
            .output()
            .await
            .context("Failed to get wifi link status")?;

        let mut status = WifiStatus {
            interface: interface.to_string(),
            connected: false,
            ssid: None,
            bssid: None,
            signal: None,
            frequency: None,
            ip_address: None,
        };

        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            for line in stdout.lines() {
                let line = line.trim();
                if line.starts_with("Connected to ") {
                    status.connected = true;
                    status.bssid = Some(line[13..].to_string());
                } else if line.starts_with("SSID: ") {
                    status.ssid = Some(line[6..].to_string());
                } else if line.starts_with("signal: ") {
                    let sig_str = line[8..].trim_end_matches(" dBm");
                    status.signal = Some(sig_str.parse().unwrap_or(0));
                } else if line.starts_with("rx bitrate: ") || line.starts_with("tx bitrate: ") {
                    // Could parse bitrate
                } else if line.contains("freq:") {
                    let parts: Vec<&str> = line.split_whitespace().collect();
                    for (i, part) in parts.iter().enumerate() {
                        if part == &"freq:" {
                            if let Some(freq_str) = parts.get(i + 1) {
                                status.frequency = freq_str.parse().ok();
                            }
                        }
                    }
                }
            }
        }

        // Get IP address
        let output = AsyncCommand::new("ip")
            .args(["-json", "addr", "show", "dev", interface])
            .output()
            .await;
        
        if let Ok(output) = output {
            if output.status.success() {
                let stdout = String::from_utf8_lossy(&output.stdout);
                if let Ok(addrs) = serde_json::from_str::<Vec<serde_json::Value>>(&stdout) {
                    for addr in addrs {
                        if let Some(local) = addr["local"].as_str() {
                            if let Ok(ip) = local.parse::<std::net::IpAddr>() {
                                if !ip.is_loopback() {
                                    status.ip_address = Some(local.to_string());
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }

        Ok(status)
    }

    pub async fn add_profile(&self, interface: &str, ssid: &str, password: &str) -> Result<()> {
        let output = AsyncCommand::new("nmcli")
            .args(["device", "wifi", "connect", ssid, "password", password, "ifname", interface])
            .output()
            .await
            .context("Failed to add wifi profile")?;

        if !output.status.success() {
            anyhow::bail!("nmcli add profile failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub async fn remove_profile(&self, interface: &str, ssid: &str) -> Result<()> {
        let output = AsyncCommand::new("nmcli")
            .args(["connection", "delete", ssid])
            .output()
            .await
            .context("Failed to remove wifi profile")?;

        if !output.status.success() {
            anyhow::bail!("nmcli delete profile failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }
}

impl fmt::Display for WifiNetwork {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:<32} {:<17} {:>4} dBm  Ch {:>3}  {}", 
            self.ssid, self.bssid, self.signal, self.channel, self.security)
    }
}

impl fmt::Display for WifiProfile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:<32} Auto:{} Priority:{}", self.ssid, self.auto_connect, self.priority)
    }
}

impl fmt::Display for WifiStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.connected {
            write!(f, "Interface: {}\n  Connected: Yes\n  SSID: {}\n  BSSID: {}\n  Signal: {} dBm\n  Frequency: {} MHz\n  IP: {}", 
                self.interface,
                self.ssid.as_deref().unwrap_or("N/A"),
                self.bssid.as_deref().unwrap_or("N/A"),
                self.signal.map(|s| s.to_string()).unwrap_or("N/A"),
                self.frequency.map(|f| f.to_string()).unwrap_or("N/A"),
                self.ip_address.as_deref().unwrap_or("N/A")
            )
        } else {
            write!(f, "Interface: {}\n  Connected: No", self.interface)
        }
    }
}

use std::fmt;