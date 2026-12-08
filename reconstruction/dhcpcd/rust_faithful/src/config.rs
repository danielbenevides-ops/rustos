use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::IpAddr;
use std::path::PathBuf;
use std::time::Duration;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum ConfigError {
    #[error("Failed to read config file: {0}")]
    Io(#[from] std::io::Error),
    #[error("Failed to parse config: {0}")]
    Parse(#[from] toml::de::Error),
    #[error("Invalid configuration: {0}")]
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, ConfigError>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// Global options
    #[serde(default)]
    pub global: GlobalConfig,

    /// Per-interface configuration
    #[serde(default)]
    pub interface: HashMap<String, InterfaceConfig>,

    /// Hook configuration
    #[serde(default)]
    pub hooks: HookConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalConfig {
    /// Enable IPv4 DHCP
    #[serde(default = "default_true")]
    pub ipv4: bool,

    /// Enable IPv6 DHCP
    #[serde(default = "default_true")]
    pub ipv6: bool,

    /// Enable IPv4LL (APIPA)
    #[serde(default = "default_true")]
    pub ipv4ll: bool,

    /// Hostname to send to DHCP server
    #[serde(default)]
    pub hostname: Option<String>,

    /// Vendor class identifier
    #[serde(default)]
    pub vendorclassid: Option<String>,

    /// Client ID (for DHCPv4)
    #[serde(default)]
    pub clientid: Option<String>,

    /// DUID (for DHCPv6)
    #[serde(default)]
    pub duid: Option<String>,

    /// Request these options from DHCP server
    #[serde(default)]
    pub request: Vec<u8>,

    /// Require these options from DHCP server
    #[serde(default)]
    pub require: Vec<u8>,

    /// No hook scripts
    #[serde(default)]
    pub nohook: Vec<String>,

    /// Run hooks even if no change
    #[serde(default)]
    pub force_hooks: bool,

    /// Wait for IP before running hooks
    #[serde(default)]
    pub waitip: u8,

    /// Persistent storage directory
    #[serde(default = "default_persist_dir")]
    pub persist: PathBuf,

    /// Interface name pattern to manage
    #[serde(default)]
    pub allowinterfaces: Vec<String>,

    /// Interface name pattern to ignore
    #[serde(default)]
    pub denyinterfaces: Vec<String>,

    /// Metric for routes
    #[serde(default = "default_metric")]
    pub metric: u32,

    /// ARP timeout
    #[serde(default = "default_arp_timeout")]
    pub arp_timeout: Duration,

    /// DHCPv4 timeout
    #[serde(default = "default_dhcp_timeout")]
    pub dhcp_timeout: Duration,

    /// DHCPv6 timeout
    #[serde(default = "default_dhcp6_timeout")]
    pub dhcp6_timeout: Duration,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterfaceConfig {
    /// Override global IPv4 setting
    pub ipv4: Option<bool>,

    /// Override global IPv6 setting
    pub ipv6: Option<bool>,

    /// Override global IPv4LL setting
    pub ipv4ll: Option<bool>,

    /// Static IP address
    pub static_ip: Option<IpAddr>,

    /// Static netmask/prefix
    pub static_netmask: Option<String>,

    /// Static routers
    pub static_routers: Vec<IpAddr>,

    /// Static DNS servers
    pub static_dns: Vec<IpAddr>,

    /// Static domain search
    pub static_domain_search: Vec<String>,

    /// Hostname for this interface
    pub hostname: Option<String>,

    /// Client ID for this interface
    pub clientid: Option<String>,

    /// DUID for this interface
    pub duid: Option<String>,

    /// Vendor class identifier
    pub vendorclassid: Option<String>,

    /// Request options
    pub request: Vec<u8>,

    /// Require options
    pub require: Vec<u8>,

    /// No hook scripts for this interface
    pub nohook: Vec<String>,

    /// Metric for this interface
    pub metric: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HookConfig {
    /// Hook directory
    #[serde(default = "default_hook_dir")]
    pub dir: PathBuf,

    /// Enable/disable specific hooks
    #[serde(default)]
    pub enable: Vec<String>,

    #[serde(default)]
    pub disable: Vec<String>,
}

fn default_true() -> bool {
    true
}

fn default_persist_dir() -> PathBuf {
    PathBuf::from("/var/lib/dhcpcd")
}

fn default_hook_dir() -> PathBuf {
    PathBuf::from("/lib/dhcpcd/dhcpcd-hooks")
}

fn default_metric() -> u32 {
    200
}

fn default_arp_timeout() -> Duration {
    Duration::from_secs(2)
}

fn default_dhcp_timeout() -> Duration {
    Duration::from_secs(10)
}

fn default_dhcp6_timeout() -> Duration {
    Duration::from_secs(10)
}

impl Default for GlobalConfig {
    fn default() -> Self {
        Self {
            ipv4: true,
            ipv6: true,
            ipv4ll: true,
            hostname: None,
            vendorclassid: None,
            clientid: None,
            duid: None,
            request: vec![
                1,   // Subnet mask
                3,   // Router
                6,   // DNS
                12,  // Hostname
                15,  // Domain name
                28,  // Broadcast address
                42,  // NTP servers
                26,  // MTU
            ],
            require: vec![1, 3, 6],
            nohook: Vec::new(),
            force_hooks: false,
            waitip: 0,
            persist: default_persist_dir(),
            allowinterfaces: Vec::new(),
            denyinterfaces: Vec::new(),
            metric: default_metric(),
            arp_timeout: default_arp_timeout(),
            dhcp_timeout: default_dhcp_timeout(),
            dhcp6_timeout: default_dhcp6_timeout(),
        }
    }
}

impl Default for InterfaceConfig {
    fn default() -> Self {
        Self {
            ipv4: None,
            ipv6: None,
            ipv4ll: None,
            static_ip: None,
            static_netmask: None,
            static_routers: Vec::new(),
            static_dns: Vec::new(),
            static_domain_search: Vec::new(),
            hostname: None,
            clientid: None,
            duid: None,
            vendorclassid: None,
            request: Vec::new(),
            require: Vec::new(),
            nohook: Vec::new(),
            metric: None,
        }
    }
}

impl Config {
    pub fn load(path: &str) -> Result<Self> {
        let content = std::fs::read_to_string(path)?;
        let config: Config = toml::from_str(&content)?;
        config.validate()?;
        Ok(config)
    }

    fn validate(&self) -> Result<()> {
        if self.global.persist.as_os_str().is_empty() {
            return Err(ConfigError::Invalid("persist directory cannot be empty".to_string()));
        }
        if self.hooks.dir.as_os_str().is_empty() {
            return Err(ConfigError::Invalid("hook directory cannot be empty".to_string()));
        }
        Ok(())
    }

    pub fn ipv4_enabled(&self) -> bool {
        self.global.ipv4
    }

    pub fn ipv6_enabled(&self) -> bool {
        self.global.ipv6
    }

    pub fn ipv4ll_enabled(&self) -> bool {
        self.global.ipv4ll
    }

    pub fn get_interface_config(&self, iface: &str) -> InterfaceConfig {
        self.interface.get(iface).cloned().unwrap_or_default()
    }

    pub fn should_manage_interface(&self, iface: &str) -> bool {
        // Check deny list first
        for pattern in &self.global.denyinterfaces {
            if Self::match_pattern(iface, pattern) {
                return false;
            }
        }
        // If allow list is empty, allow all (except denied)
        if self.global.allowinterfaces.is_empty() {
            return true;
        }
        // Check allow list
        for pattern in &self.global.allowinterfaces {
            if Self::match_pattern(iface, pattern) {
                return true;
            }
        }
        false
    }

    fn match_pattern(name: &str, pattern: &str) -> bool {
        if pattern == name {
            return true;
        }
        // Simple glob matching: * at end
        if pattern.ends_with('*') {
            let prefix = &pattern[..pattern.len()-1];
            return name.starts_with(prefix);
        }
        false
    }
}