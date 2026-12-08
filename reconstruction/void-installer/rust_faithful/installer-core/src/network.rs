//! Network configuration for the installer

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use anyhow::{Context, Result};
use tracing::{debug, info, warn};
use serde::{Deserialize, Serialize};

use crate::config::*;
use crate::error::*;

/// Network manager
pub struct NetworkManager {
    dry_run: bool,
}

impl NetworkManager {
    pub fn new(dry_run: bool) -> Self {
        Self { dry_run }
    }

    /// List network interfaces
    pub fn list_interfaces(&self) -> Result<Vec<InterfaceInfo>> {
        let mut interfaces = Vec::new();

        // Use ip command
        let output = self.run_command("ip", &["-j", "link", "show"])?;
        let json: serde_json::Value = serde_json::from_str(&output.stdout)?;

        if let Some(arr) = json.as_array() {
            for iface in arr {
                if let Some(info) = self.parse_interface(iface)? {
                    interfaces.push(info);
                }
            }
        }

        Ok(interfaces)
    }

    fn parse_interface(&self, iface: &serde_json::Value) -> Result<Option<InterfaceInfo>> {
        let name = iface["ifname"].as_str().unwrap_or("").to_string();
        if name.is_empty() || name == "lo" {
            return Ok(None);
        }

        let mac = iface["address"].as_str().unwrap_or("").to_string();
        let state = iface["operstate"].as_str().unwrap_or("unknown").to_string();
        let mtu = iface["mtu"].as_u64().unwrap_or(1500) as u32;
        let kind = iface["link_type"].as_str().unwrap_or("").to_string();
        
        let wireless = kind == "ieee80211" || 
                       Path::new(&format!("/sys/class/net/{}/wireless", name)).exists();

        let mut addresses = Vec::new();
        // Get addresses separately
        if let Ok(addrs) = self.get_interface_addresses(&name) {
            addresses = addrs;
        }

        Ok(Some(InterfaceInfo {
            name,
            mac,
            state,
            mtu,
            wireless,
            addresses,
        }))
    }

    fn get_interface_addresses(&self, name: &str) -> Result<Vec<IpAddress>> {
        let mut addresses = Vec::new();
        
        let output = self.run_command("ip", &["-j", "addr", "show", "dev", name])?;
        let json: serde_json::Value = serde_json::from_str(&output.stdout)?;

        if let Some(arr) = json.as_array() {
            for iface in arr {
                if let Some(addr_info) = iface["addr_info"].as_array() {
                    for addr in addr_info {
                        if let (Some(ip), Some(prefix)) = (addr["local"].as_str(), addr["prefixlen"].as_u64()) {
                            addresses.push(IpAddress {
                                address: ip.to_string(),
                                prefixlen: prefix as u8,
                                scope: addr["scope"].as_str().unwrap_or("global").to_string(),
                            });
                        }
                    }
                }
            }
        }

        Ok(addresses)
    }

    /// Configure DHCP on interface
    pub fn configure_dhcp(&self, interface: &str) -> Result<()> {
        info!("Configuring DHCP on {}", interface);
        
        if self.dry_run {
            return Ok(());
        }

        // Try dhcpcd first (Void default)
        if self.command_exists("dhcpcd") {
            self.run_command("dhcpcd", &["-q", "-w", interface])?;
        } else if self.command_exists("dhclient") {
            self.run_command("dhclient", &["-v", interface])?;
        } else {
            return Err(InstallError::Network(NetworkError::DhcpFailed {
                interface: interface.to_string(),
                reason: "No DHCP client found (dhcpcd or dhclient)".to_string(),
            }).into());
        }

        Ok(())
    }

    /// Configure static IP on interface
    pub fn configure_static(&self, interface: &str, config: &InterfaceConfig) -> Result<()> {
        info!("Configuring static IP on {}", interface);
        
        if self.dry_run {
            return Ok(());
        }

        let address = config.address.as_ref().ok_or_else(|| 
            InstallError::Validation { message: "Static IP requires address".to_string() })?;
        let netmask = config.netmask.as_ref().ok_or_else(|| 
            InstallError::Validation { message: "Static IP requires netmask".to_string() })?;

        // Calculate CIDR from netmask
        let cidr = self.netmask_to_cidr(netmask)?;

        // Add address
        self.run_command("ip", &["addr", "add", &format!("{}/{}", address, cidr), "dev", interface])?;

        // Bring up interface
        self.run_command("ip", &["link", "set", interface, "up"])?;

        // Add gateway if provided
        if let Some(gateway) = &config.gateway {
            self.run_command("ip", &["route", "add", "default", "via", gateway, "dev", interface])?;
        }

        // Configure DNS
        self.configure_dns(&config.dns_servers)?;

        Ok(())
    }

    /// Configure wireless interface
    pub fn configure_wireless(&self, interface: &str, wireless: &WirelessConfig) -> Result<()> {
        info!("Configuring wireless on {} for SSID {}", interface, wireless.ssid);
        
        if self.dry_run {
            return Ok(());
        }

        // Use wpa_supplicant
        let config_path = format!("/tmp/wpa_supplicant_{}.conf", interface);
        self.write_wpa_config(&config_path, wireless)?;

        // Start wpa_supplicant
        self.run_command("wpa_supplicant", &[
            "-B",
            "-i", interface,
            "-c", &config_path,
            "-D", "nl80211,wext"
        ])?;

        // Wait for connection
        std::thread::sleep(std::time::Duration::from_secs(3));

        // Then configure IP (DHCP or static)
        // This would be handled by the main network configuration

        Ok(())
    }

    fn write_wpa_config(&self, path: &str, wireless: &WirelessConfig) -> Result<()> {
        let mut content = String::new();
        content.push_str("ctrl_interface=/run/wpa_supplicant\n");
        content.push_str("update_config=1\n\n");
        content.push_str("network={\n");
        content.push_str(&format!("    ssid=\"{}\"\n", wireless.ssid));
        
        match wireless.security {
            WirelessSecurity::None => {
                content.push_str("    key_mgmt=NONE\n");
            }
            WirelessSecurity::Wep => {
                content.push_str("    key_mgmt=NONE\n");
                if let Some(pwd) = &wireless.password {
                    content.push_str(&format!("    wep_key0=\"{}\"\n", pwd));
                }
            }
            WirelessSecurity::Wpa | WirelessSecurity::Wpa2 | WirelessSecurity::Wpa3 => {
                content.push_str("    key_mgmt=WPA-PSK\n");
                if let Some(pwd) = &wireless.password {
                    content.push_str(&format!("    psk=\"{}\"\n", pwd));
                }
            }
        }
        
        if wireless.hidden {
            content.push_str("    scan_ssid=1\n");
        }
        
        content.push_str("}\n");

        std::fs::write(path, content)?;
        Ok(())
    }

    /// Configure DNS
    pub fn configure_dns(&self, dns_servers: &[String]) -> Result<()> {
        if self.dry_run {
            return Ok(());
        }

        let mut content = String::new();
        for server in dns_servers {
            content.push_str(&format!("nameserver {}\n", server));
        }

        std::fs::write("/etc/resolv.conf", content)?;
        Ok(())
    }

    /// Test network connectivity
    pub fn test_connectivity(&self) -> Result<bool> {
        if self.dry_run {
            return Ok(true);
        }

        // Try to ping a reliable host
        let result = Command::new("ping")
            .args(["-c", "3", "-W", "5", "1.1.1.1"])
            .output()?;

        Ok(result.status.success())
    }

    /// Configure hostname
    pub fn configure_hostname(&self, hostname: &str) -> Result<()> {
        info!("Setting hostname to {}", hostname);
        
        if self.dry_run {
            return Ok(());
        }

        // Validate hostname
        if !Self::is_valid_hostname(hostname) {
            return Err(InstallError::System(SystemError::Hostname {
                hostname: hostname.to_string(),
                reason: "Invalid hostname format".to_string(),
            }).into());
        }

        // Set runtime hostname
        self.run_command("hostnamectl", &["set-hostname", hostname])?;

        // Write to /etc/hostname
        std::fs::write("/etc/hostname", format!("{}\n", hostname))?;

        // Update /etc/hosts
        self.update_hosts_file(hostname)?;

        Ok(())
    }

    fn is_valid_hostname(hostname: &str) -> bool {
        if hostname.is_empty() || hostname.len() > 253 {
            return false;
        }
        
        for label in hostname.split('.') {
            if label.is_empty() || label.len() > 63 {
                return false;
            }
            if !label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
                return false;
            }
            if label.starts_with('-') || label.ends_with('-') {
                return false;
            }
        }
        true
    }

    fn update_hosts_file(&self, hostname: &str) -> Result<()> {
        let hosts_path = Path::new("/etc/hosts");
        let mut content = String::new();
        
        if hosts_path.exists() {
            content = std::fs::read_to_string(hosts_path)?;
        }

        // Ensure localhost entries exist
        if !content.contains("127.0.0.1") {
            content.push_str("127.0.0.1\tlocalhost\n");
        }
        if !content.contains("::1") {
            content.push_str("::1\t\tlocalhost ip6-localhost ip6-loopback\n");
        }

        // Add/update hostname entry
        let fqdn = if hostname.contains('.') { hostname } else { &format!("{}.localdomain", hostname) };
        let entry = format!("127.0.1.1\t{} {}\n", fqdn, hostname.split('.').next().unwrap_or(hostname));
        
        // Remove old entry for this hostname
        content = content.lines()
            .filter(|l| !l.contains(hostname))
            .collect::<Vec<_>>()
            .join("\n");
        
        content.push_str(&entry);
        
        std::fs::write(hosts_path, content)?;
        Ok(())
    }

    /// Generate network configuration for installed system
    pub fn generate_network_config(&self, config: &NetworkConfig, root_mount: &Path) -> Result<()> {
        info!("Generating network configuration for installed system");
        
        if self.dry_run {
            return Ok(());
        }

        // Void uses dhcpcd by default, but can also use NetworkManager or systemd-networkd
        let etc_network = root_mount.join("etc");
        std::fs::create_dir_all(&etc_network)?;

        // Write hostname
        std::fs::write(etc_network.join("hostname"), format!("{}\n", config.hostname))?;

        // Write hosts
        self.update_hosts_file_in_root(&config.hostname, root_mount)?;

        // Write resolv.conf
        self.configure_dns_in_root(&config.dns_servers, root_mount)?;

        // Generate interface config based on method
        match config.method {
            NetworkMethod::Dhcp => {
                self.generate_dhcp_config(config, root_mount)?;
            }
            NetworkMethod::Static => {
                self.generate_static_config(config, root_mount)?;
            }
            NetworkMethod::Wireless => {
                self.generate_wireless_config(config, root_mount)?;
            }
            NetworkMethod::None => {}
        }

        Ok(())
    }

    fn update_hosts_file_in_root(&self, hostname: &str, root_mount: &Path) -> Result<()> {
        let hosts_path = root_mount.join("etc/hosts");
        let mut content = String::new();
        
        if hosts_path.exists() {
            content = std::fs::read_to_string(&hosts_path)?;
        }

        content.push_str("127.0.0.1\tlocalhost\n");
        content.push_str("::1\t\tlocalhost ip6-localhost ip6-loopback\n");
        
        let fqdn = if hostname.contains('.') { hostname } else { &format!("{}.localdomain", hostname) };
        content.push_str(&format!("127.0.1.1\t{} {}\n", fqdn, hostname.split('.').next().unwrap_or(hostname)));

        std::fs::write(hosts_path, content)?;
        Ok(())
    }

    fn configure_dns_in_root(&self, dns_servers: &[String], root_mount: &Path) -> Result<()> {
        let mut content = String::new();
        for server in dns_servers {
            content.push_str(&format!("nameserver {}\n", server));
        }
        std::fs::write(root_mount.join("etc/resolv.conf"), content)?;
        Ok(())
    }

    fn generate_dhcp_config(&self, config: &NetworkConfig, root_mount: &Path) -> Result<()> {
        // dhcpcd.conf
        let mut content = String::new();
        content.push_str("# Generated by void-installer\n");
        content.push_str("hostname\n");
        content.push_str("clientid\n");
        content.push_str("persistent\n");
        content.push_str("option rapid_commit\n");
        content.push_str("option domain_name_servers, domain_name, domain_search, host_name\n");
        content.push_str("option classless_static_routes\n");
        content.push_str("option interface_mtu\n");
        content.push_str("require dhcp_server_identifier\n");
        content.push_str("slaac private\n\n");

        for iface in &config.interfaces {
            content.push_str(&format!("interface {}\n", iface.name));
        }

        std::fs::write(root_mount.join("etc/dhcpcd.conf"), content)?;
        Ok(())
    }

    fn generate_static_config(&self, config: &NetworkConfig, root_mount: &Path) -> Result<()> {
        let mut content = String::new();
        content.push_str("# Generated by void-installer\n");

        for iface in &config.interfaces {
            if iface.method == NetworkMethod::Static {
                if let (Some(addr), Some(netmask)) = (&iface.address, &iface.netmask) {
                    let cidr = self.netmask_to_cidr(netmask)?;
                    content.push_str(&format!("interface {}\n", iface.name));
                    content.push_str(&format!("static ip_address={}/{}\n", addr, cidr));
                    
                    if let Some(gw) = &iface.gateway {
                        content.push_str(&format!("static routers={}\n", gw));
                    }
                    
                    if !iface.dns_servers.is_empty() {
                        content.push_str(&format!("static domain_name_servers={}\n", iface.dns_servers.join(" ")));
                    }
                    
                    content.push_str("\n");
                }
            }
        }

        std::fs::write(root_mount.join("etc/dhcpcd.conf"), content)?;
        Ok(())
    }

    fn generate_wireless_config(&self, config: &NetworkConfig, root_mount: &Path) -> Result<()> {
        // Generate wpa_supplicant configs for each wireless interface
        for iface in &config.interfaces {
            if let Some(wireless) = &iface.wireless {
                let config_path = root_mount.join("etc/wpa_supplicant").join(format!("wpa_supplicant-{}.conf", iface.name));
                std::fs::create_dir_all(config_path.parent().unwrap())?;
                self.write_wpa_config(&config_path.to_string_lossy(), wireless)?;
            }
        }

        // Also generate dhcpcd config for wireless interfaces
        self.generate_dhcp_config(config, root_mount)?;
        Ok(())
    }

    fn netmask_to_cidr(&self, netmask: &str) -> Result<u8> {
        let parts: Vec<u8> = netmask.split('.')
            .map(|p| p.parse().unwrap_or(0))
            .collect();
        
        if parts.len() != 4 {
            return Err(InstallError::Validation { message: "Invalid netmask".to_string() }.into());
        }

        let mut cidr = 0;
        for octet in parts {
            cidr += octet.count_ones() as u8;
        }
        Ok(cidr)
    }

    fn command_exists(&self, cmd: &str) -> bool {
        Command::new("which").arg(cmd).output().map(|o| o.status.success()).unwrap_or(false)
    }

    fn run_command(&self, program: &str, args: &[&str]) -> Result<CommandOutput> {
        debug!("Running: {} {}", program, args.join(" "));
        
        if self.dry_run {
            info!("DRY RUN: {} {}", program, args.join(" "));
            return Ok(CommandOutput::default());
        }

        let mut cmd = Command::new(program);
        cmd.args(args);
        
        let output = cmd.output()
            .with_context(|| format!("Failed to execute {}", program))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(InstallError::Exec(ExecError::Failed {
                command: format!("{} {}", program, args.join(" ")),
                code: output.status.code().unwrap_or(-1),
            }).into());
        }

        Ok(CommandOutput {
            stdout: String::from_utf8_lossy(&output.stdout).to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).to_string(),
            status: output.status.code().unwrap_or(0),
        })
    }
}

/// Network interface information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterfaceInfo {
    pub name: String,
    pub mac: String,
    pub state: String,
    pub mtu: u32,
    pub wireless: bool,
    pub addresses: Vec<IpAddress>,
}

/// IP address information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpAddress {
    pub address: String,
    pub prefixlen: u8,
    pub scope: String,
}

/// Command output
#[derive(Debug, Default)]
pub struct CommandOutput {
    pub stdout: String,
    pub stderr: String,
    pub status: i32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_netmask_to_cidr() {
        let nm = NetworkManager::new(true);
        assert_eq!(nm.netmask_to_cidr("255.255.255.0").unwrap(), 24);
        assert_eq!(nm.netmask_to_cidr("255.255.0.0").unwrap(), 16);
        assert_eq!(nm.netmask_to_cidr("255.0.0.0").unwrap(), 8);
    }

    #[test]
    fn test_hostname_validation() {
        assert!(NetworkManager::is_valid_hostname("localhost"));
        assert!(NetworkManager::is_valid_hostname("my-host"));
        assert!(NetworkManager::is_valid_hostname("host.example.com"));
        assert!(!NetworkManager::is_valid_hostname(""));
        assert!(!NetworkManager::is_valid_hostname("-invalid"));
        assert!(!NetworkManager::is_valid_hostname("invalid-"));
        assert!(!NetworkManager::is_valid_hostname("in valid"));
    }
}