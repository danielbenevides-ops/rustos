//! Connection management for network manager

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use uuid::Uuid;
use ipnet::{IpNet, Ipv4Net, Ipv6Net};
use crate::{Error, Result};
use crate::config::{ConnectionConfig, ConnectionType, ConnectionTypeConfig, IpConfig, IpMethod, IpAddress};

/// Connection state
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConnectionState {
    Unknown,
    Activating,
    Activated,
    Deactivating,
    Disconnected,
    Failed,
}

/// Network connection
#[derive(Debug, Clone)]
pub struct Connection {
    pub config: ConnectionConfig,
    pub state: ConnectionState,
    pub devices: Vec<String>,
    pub master: Option<String>,
    pub slave_connections: Vec<String>,
    pub created: Instant,
    pub last_activated: Option<Instant>,
    pub activation_count: u32,
    pub last_error: Option<String>,
    pub active_path: Option<String>,
    pub ip4_config: Option<IpConfigResult>,
    pub ip6_config: Option<IpConfigResult>,
    pub dhcp4_lease: Option<DhcpLease>,
    pub dhcp6_lease: Option<DhcpLease>,
    pub vpn_state: Option<VpnState>,
}

/// IP configuration result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpConfigResult {
    pub method: IpMethod,
    pub addresses: Vec<IpAddress>,
    pub routes: Vec<RouteResult>,
    pub dns: Vec<IpAddr>,
    pub dns_search: Vec<String>,
    pub dns_options: Vec<String>,
    pub gateway: Option<IpAddr>,
    pub wins_servers: Vec<IpAddr>,
}

/// Route result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteResult {
    pub network: IpNet,
    pub next_hop: Option<IpAddr>,
    pub metric: u32,
    pub table: u32,
}

/// DHCP lease
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DhcpLease {
    pub address: Ipv4Addr,
    pub netmask: Ipv4Addr,
    pub gateway: Option<Ipv4Addr>,
    pub dns_servers: Vec<Ipv4Addr>,
    pub dns_search: Vec<String>,
    pub ntp_servers: Vec<Ipv4Addr>,
    pub server_id: Ipv4Addr,
    pub lease_time: Duration,
    pub renewal_time: Duration,
    pub rebind_time: Duration,
    pub expiry: Instant,
}

/// VPN state
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VpnState {
    pub connected: bool,
    pub server: Option<String>,
    pub protocol: String,
    pub bytes_sent: u64,
    pub bytes_received: u64,
    pub uptime: Duration,
    pub error: Option<String>,
}

/// Connection manager
pub struct ConnectionManager {
    connections: Arc<RwLock<HashMap<String, Connection>>>,
    connections_by_uuid: Arc<RwLock<HashMap<Uuid, String>>>,
}

impl ConnectionManager {
    pub fn new() -> Self {
        Self {
            connections: Arc::new(RwLock::new(HashMap::new())),
            connections_by_uuid: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Add a connection
    pub fn add_connection(&self, connection: ConnectionConfig) -> Result<()> {
        let uuid = Uuid::parse_str(&connection.uuid)
            .map_err(|_| Error::Config("Invalid UUID".into()))?;

        let mut conns = self.connections.write().unwrap();
        let mut conns_by_uuid = self.connections_by_uuid.write().unwrap();

        if conns.contains_key(&connection.name) {
            return Err(Error::Config(format!("Connection {} already exists", connection.name)));
        }

        let conn = Connection {
            config: connection.clone(),
            state: ConnectionState::Disconnected,
            devices: Vec::new(),
            master: None,
            slave_connections: Vec::new(),
            created: Instant::now(),
            last_activated: None,
            activation_count: 0,
            last_error: None,
            active_path: None,
            ip4_config: None,
            ip6_config: None,
            dhcp4_lease: None,
            dhcp6_lease: None,
            vpn_state: None,
        };

        conns_by_uuid.insert(uuid, connection.name.clone());
        conns.insert(connection.name, conn);
        Ok(())
    }

    /// Remove a connection
    pub fn remove_connection(&self, name: &str) -> Result<()> {
        let mut conns = self.connections.write().unwrap();
        let mut conns_by_uuid = self.connections_by_uuid.write().unwrap();

        if let Some(conn) = conns.remove(name) {
            conns_by_uuid.remove(&Uuid::parse_str(&conn.config.uuid).unwrap());
            Ok(())
        } else {
            Err(Error::ConnectionNotFound(name.to_string()))
        }
    }

    /// Get a connection by name
    pub fn get_connection(&self, name: &str) -> Result<Connection> {
        let conns = self.connections.read().unwrap();
        conns.get(name).cloned().ok_or_else(|| Error::ConnectionNotFound(name.to_string()))
    }

    /// Get a connection by UUID
    pub fn get_connection_by_uuid(&self, uuid: &Uuid) -> Result<Connection> {
        let conns_by_uuid = self.connections_by_uuid.read().unwrap();
        let name = conns_by_uuid.get(uuid).ok_or_else(|| Error::ConnectionNotFound(uuid.to_string()))?;
        self.get_connection(name)
    }

    /// Get all connections
    pub fn get_all_connections(&self) -> Vec<Connection> {
        let conns = self.connections.read().unwrap();
        conns.values().cloned().collect()
    }

    /// Get connections by type
    pub fn get_connections_by_type(&self, conn_type: ConnectionType) -> Vec<Connection> {
        let conns = self.connections.read().unwrap();
        conns.values()
            .filter(|c| c.config.connection_type == conn_type)
            .cloned()
            .collect()
    }

    /// Get active connections
    pub fn get_active_connections(&self) -> Vec<Connection> {
        let conns = self.connections.read().unwrap();
        conns.values()
            .filter(|c| c.state == ConnectionState::Activated)
            .cloned()
            .collect()
    }

    /// Update connection state
    pub fn set_state(&self, name: &str, state: ConnectionState) -> Result<()> {
        let mut conns = self.connections.write().unwrap();
        if let Some(conn) = conns.get_mut(name) {
            conn.state = state;
            if state == ConnectionState::Activated {
                conn.last_activated = Some(Instant::now());
                conn.activation_count += 1;
            }
            Ok(())
        } else {
            Err(Error::ConnectionNotFound(name.to_string()))
        }
    }

    /// Set connection devices
    pub fn set_devices(&self, name: &str, devices: Vec<String>) -> Result<()> {
        let mut conns = self.connections.write().unwrap();
        if let Some(conn) = conns.get_mut(name) {
            conn.devices = devices;
            Ok(())
        } else {
            Err(Error::ConnectionNotFound(name.to_string()))
        }
    }

    /// Add device to connection
    pub fn add_device(&self, name: &str, device: String) -> Result<()> {
        let mut conns = self.connections.write().unwrap();
        if let Some(conn) = conns.get_mut(name) {
            if !conn.devices.contains(&device) {
                conn.devices.push(device);
            }
            Ok(())
        } else {
            Err(Error::ConnectionNotFound(name.to_string()))
        }
    }

    /// Remove device from connection
    pub fn remove_device(&self, name: &str, device: &str) -> Result<()> {
        let mut conns = self.connections.write().unwrap();
        if let Some(conn) = conns.get_mut(name) {
            conn.devices.retain(|d| d != device);
            Ok(())
        } else {
            Err(Error::ConnectionNotFound(name.to_string()))
        }
    }

    /// Set master connection
    pub fn set_master(&self, name: &str, master: Option<String>) -> Result<()> {
        let mut conns = self.connections.write().unwrap();
        if let Some(conn) = conns.get_mut(name) {
            conn.master = master;
            Ok(())
        } else {
            Err(Error::ConnectionNotFound(name.to_string()))
        }
    }

    /// Add slave connection
    pub fn add_slave(&self, name: &str, slave: String) -> Result<()> {
        let mut conns = self.connections.write().unwrap();
        if let Some(conn) = conns.get_mut(name) {
            if !conn.slave_connections.contains(&slave) {
                conn.slave_connections.push(slave);
            }
            Ok(())
        } else {
            Err(Error::ConnectionNotFound(name.to_string()))
        }
    }

    /// Remove slave connection
    pub fn remove_slave(&self, name: &str, slave: &str) -> Result<()> {
        let mut conns = self.connections.write().unwrap();
        if let Some(conn) = conns.get_mut(name) {
            conn.slave_connections.retain(|s| s != slave);
            Ok(())
        } else {
            Err(Error::ConnectionNotFound(name.to_string()))
        }
    }

    /// Set IP config result
    pub fn set_ip4_config(&self, name: &str, config: IpConfigResult) -> Result<()> {
        let mut conns = self.connections.write().unwrap();
        if let Some(conn) = conns.get_mut(name) {
            conn.ip4_config = Some(config);
            Ok(())
        } else {
            Err(Error::ConnectionNotFound(name.to_string()))
        }
    }

    pub fn set_ip6_config(&self, name: &str, config: IpConfigResult) -> Result<()> {
        let mut conns = self.connections.write().unwrap();
        if let Some(conn) = conns.get_mut(name) {
            conn.ip6_config = Some(config);
            Ok(())
        } else {
            Err(Error::ConnectionNotFound(name.to_string()))
        }
    }

    /// Set DHCP lease
    pub fn set_dhcp4_lease(&self, name: &str, lease: DhcpLease) -> Result<()> {
        let mut conns = self.connections.write().unwrap();
        if let Some(conn) = conns.get_mut(name) {
            conn.dhcp4_lease = Some(lease);
            Ok(())
        } else {
            Err(Error::ConnectionNotFound(name.to_string()))
        }
    }

    pub fn set_dhcp6_lease(&self, name: &str, lease: DhcpLease) -> Result<()> {
        let mut conns = self.connections.write().unwrap();
        if let Some(conn) = conns.get_mut(name) {
            conn.dhcp6_lease = Some(lease);
            Ok(())
        } else {
            Err(Error::ConnectionNotFound(name.to_string()))
        }
    }

    /// Set VPN state
    pub fn set_vpn_state(&self, name: &str, state: VpnState) -> Result<()> {
        let mut conns = self.connections.write().unwrap();
        if let Some(conn) = conns.get_mut(name) {
            conn.vpn_state = Some(state);
            Ok(())
        } else {
            Err(Error::ConnectionNotFound(name.to_string()))
        }
    }

    /// Set active path
    pub fn set_active_path(&self, name: &str, path: Option<String>) -> Result<()> {
        let mut conns = self.connections.write().unwrap();
        if let Some(conn) = conns.get_mut(name) {
            conn.active_path = path;
            Ok(())
        } else {
            Err(Error::ConnectionNotFound(name.to_string()))
        }
    }

    /// Set last error
    pub fn set_error(&self, name: &str, error: Option<String>) -> Result<()> {
        let mut conns = self.connections.write().unwrap();
        if let Some(conn) = conns.get_mut(name) {
            conn.last_error = error;
            if error.is_some() {
                conn.state = ConnectionState::Failed;
            }
            Ok(())
        } else {
            Err(Error::ConnectionNotFound(name.to_string()))
        }
    }

    /// Activate a connection
    pub async fn activate(&self, name: &str, device: Option<String>) -> Result<()> {
        // This would coordinate with DeviceManager and DHCP/WiFi/VPN managers
        // to bring up the connection
        self.set_state(name, ConnectionState::Activating)?;

        // Implementation would:
        // 1. Find suitable device if not specified
        // 2. Configure device (MAC, MTU, etc.)
        // 3. Start DHCP client or apply static config
        // 4. For WiFi: associate with AP
        // 5. For VPN: start VPN tunnel
        // 6. Wait for IP configuration
        // 7. Apply routes, DNS, etc.
        // 8. Set state to Activated

        // For now just mark as activated
        self.set_state(name, ConnectionState::Activated)?;
        Ok(())
    }

    /// Deactivate a connection
    pub async fn deactivate(&self, name: &str) -> Result<()> {
        self.set_state(name, ConnectionState::Deactivating)?;

        // Implementation would:
        // 1. Stop DHCP client
        // 2. Disconnect WiFi
        // 3. Stop VPN
        // 4. Remove IP addresses/routes
        // 5. Set state to Disconnected

        self.set_state(name, ConnectionState::Disconnected)?;
        self.set_devices(name, Vec::new())?;
        Ok(())
    }

    /// Load connections from disk
    pub fn load_from_dir(&self, dir: &PathBuf) -> Result<()> {
        if !dir.exists() {
            return Ok(());
        }

        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("nmconnection") {
                let content = std::fs::read_to_string(&path)?;
                let config: ConnectionConfig = self.parse_connection_file(&content)?;
                self.add_connection(config)?;
            }
        }
        Ok(())
    }

    /// Save connection to disk
    pub fn save_connection(&self, name: &str, dir: &PathBuf) -> Result<()> {
        let conn = self.get_connection(name)?;
        let content = self.generate_connection_file(&conn.config)?;
        let path = dir.join(format!("{}.nmconnection", name));
        std::fs::create_dir_all(dir)?;
        std::fs::write(path, content)?;
        Ok(())
    }

    fn parse_connection_file(&self, content: &str) -> Result<ConnectionConfig> {
        // Parse .nmconnection file format (INI-like)
        // This is a simplified parser
        let mut config = ConnectionConfig::default();
        let mut current_section = String::new();

        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                current_section = line[1..line.len()-1].to_string();
                continue;
            }
            if let Some(eq_pos) = line.find('=') {
                let key = line[..eq_pos].trim();
                let value = line[eq_pos+1..].trim();

                match current_section.as_str() {
                    "connection" => {
                        match key {
                            "id" => config.name = value.to_string(),
                            "uuid" => config.uuid = value.to_string(),
                            "type" => config.connection_type = value.parse().unwrap_or(ConnectionType::Ethernet),
                            "interface-name" => config.interface_name = Some(value.to_string()),
                            "autoconnect" => config.autoconnect = value.parse().unwrap_or(true),
                            "autoconnect-priority" => config.autoconnect_priority = value.parse().unwrap_or(0),
                            "autoconnect-retries" => config.autoconnect_retries = value.parse().unwrap_or(-1),
                            "timestamp" => config.timestamp = Some(value.parse().unwrap_or(0)),
                            "read-only" => config.read_only = value.parse().unwrap_or(false),
                            "permissions" => config.permissions = value.split(',').map(|s| s.trim().to_string()).collect(),
                            _ => {}
                        }
                    }
                    "ipv4" | "ipv6" => {
                        let ip_config = if current_section == "ipv4" { &mut config.ipv4 } else { &mut config.ipv6 };
                        match key {
                            "method" => ip_config.method = value.parse().unwrap_or(IpMethod::Auto),
                            "address1" => {
                                // Parse address1 = ip/prefix,gateway,metric
                                // Simplified
                            }
                            "dns" => ip_config.dns = value.split(',').filter_map(|s| s.trim().parse().ok()).collect(),
                            "dns-search" => ip_config.dns_search = value.split(',').map(|s| s.trim().to_string()).collect(),
                            "ignore-auto-dns" => ip_config.ignore_auto_dns = value.parse().unwrap_or(false),
                            "ignore-auto-routes" => ip_config.ignore_auto_routes = value.parse().unwrap_or(false),
                            "dhcp-client-id" => ip_config.dhcp_client_id = Some(value.to_string()),
                            "dhcp-hostname" => ip_config.dhcp_hostname = Some(value.to_string()),
                            "dhcp-send-hostname" => ip_config.dhcp_send_hostname = value.parse().unwrap_or(true),
                            "may-fail" => ip_config.may_fail = value.parse().unwrap_or(false),
                            _ => {}
                        }
                    }
                    _ => {
                        // Type-specific sections would be parsed here
                    }
                }
            }
        }

        Ok(config)
    }

    fn generate_connection_file(&self, config: &ConnectionConfig) -> Result<String> {
        let mut out = String::new();

        // [connection] section
        out.push_str("[connection]\n");
        out.push_str(&format!("id={}\n", config.name));
        out.push_str(&format!("uuid={}\n", config.uuid));
        out.push_str(&format!("type={}\n", config.connection_type));
        if let Some(iface) = &config.interface_name {
            out.push_str(&format!("interface-name={}\n", iface));
        }
        out.push_str(&format!("autoconnect={}\n", config.autoconnect));
        out.push_str(&format!("autoconnect-priority={}\n", config.autoconnect_priority));
        out.push_str(&format!("autoconnect-retries={}\n", config.autoconnect_retries));
        if let Some(ts) = config.timestamp {
            out.push_str(&format!("timestamp={}\n", ts));
        }
        out.push_str(&format!("read-only={}\n", config.read_only));
        if !config.permissions.is_empty() {
            out.push_str(&format!("permissions={}\n", config.permissions.join(",")));
        }
        out.push('\n');

        // [ipv4] section
        out.push_str("[ipv4]\n");
        out.push_str(&format!("method={}\n", config.ipv4.method));
        if !config.ipv4.dns.is_empty() {
            out.push_str(&format!("dns={}\n", config.ipv4.dns.iter().map(|ip| ip.to_string()).collect::<Vec<_>>().join(",")));
        }
        if !config.ipv4.dns_search.is_empty() {
            out.push_str(&format!("dns-search={}\n", config.ipv4.dns_search.join(",")));
        }
        out.push_str(&format!("ignore-auto-dns={}\n", config.ipv4.ignore_auto_dns));
        out.push_str(&format!("ignore-auto-routes={}\n", config.ipv4.ignore_auto_routes));
        if let Some(id) = &config.ipv4.dhcp_client_id {
            out.push_str(&format!("dhcp-client-id={}\n", id));
        }
        if let Some(hostname) = &config.ipv4.dhcp_hostname {
            out.push_str(&format!("dhcp-hostname={}\n", hostname));
        }
        out.push_str(&format!("dhcp-send-hostname={}\n", config.ipv4.dhcp_send_hostname));
        out.push_str(&format!("may-fail={}\n", config.ipv4.may_fail));
        out.push('\n');

        // [ipv6] section
        out.push_str("[ipv6]\n");
        out.push_str(&format!("method={}\n", config.ipv6.method));
        if !config.ipv6.dns.is_empty() {
            out.push_str(&format!("dns={}\n", config.ipv6.dns.iter().map(|ip| ip.to_string()).collect::<Vec<_>>().join(",")));
        }
        if !config.ipv6.dns_search.is_empty() {
            out.push_str(&format!("dns-search={}\n", config.ipv6.dns_search.join(",")));
        }
        out.push_str(&format!("ignore-auto-dns={}\n", config.ipv6.ignore_auto_dns));
        out.push_str(&format!("ignore-auto-routes={}\n", config.ipv6.ignore_auto_routes));
        out.push_str(&format!("may-fail={}\n", config.ipv6.may_fail));
        out.push('\n');

        // Type-specific section
        match &config.type_config {
            crate::config::ConnectionTypeConfig::Ethernet(eth) => {
                out.push_str("[ethernet]\n");
                if let Some(mac) = &eth.mac_address {
                    out.push_str(&format!("mac-address={}\n", mac));
                }
                if let Some(mac) = &eth.cloned_mac_address {
                    out.push_str(&format!("cloned-mac-address={}\n", mac));
                }
                if let Some(mtu) = eth.mtu {
                    out.push_str(&format!("mtu={}\n", mtu));
                }
                out.push_str(&format!("auto-negotiate={}\n", eth.auto_negotiate));
                out.push('\n');
            }
            crate::config::ConnectionTypeConfig::Wifi(wifi) => {
                out.push_str("[wifi]\n");
                out.push_str(&format!("ssid={}\n", wifi.ssid));
                out.push_str(&format!("mode={}\n", wifi.mode));
                out.push_str(&format!("band={}\n", wifi.band));
                if let Some(ch) = wifi.channel {
                    out.push_str(&format!("channel={}\n", ch));
                }
                if let Some(bssid) = &wifi.bssid {
                    out.push_str(&format!("bssid={}\n", bssid));
                }
                out.push_str(&format!("hidden={}\n", wifi.hidden));
                out.push_str(&format!("mac-address-randomization={}\n", wifi.mac_address_randomization));
                // Security would be in [wifi-security] section
                out.push('\n');
            }
            crate::config::ConnectionTypeConfig::Wireguard(wg) => {
                out.push_str("[wireguard]\n");
                out.push_str(&format!("private-key={}\n", wg.private_key));
                if let Some(port) = wg.listen_port {
                    out.push_str(&format!("listen-port={}\n", port));
                }
                if let Some(fwmark) = wg.fwmark {
                    out.push_str(&format!("fwmark={}\n", fwmark));
                }
                for peer in &wg.peers {
                    out.push_str(&format!("peer.{}.public-key={}\n", peer.public_key, peer.public_key));
                    if let Some(psk) = &peer.preshared_key {
                        out.push_str(&format!("peer.{}.preshared-key={}\n", peer.public_key, psk));
                    }
                    if let Some(endpoint) = &peer.endpoint {
                        out.push_str(&format!("peer.{}.endpoint={}\n", peer.public_key, endpoint));
                    }
                    for allowed in &peer.allowed_ips {
                        out.push_str(&format!("peer.{}.allowed-ips={}\n", peer.public_key, allowed.address));
                    }
                    if let Some(ka) = peer.keepalive {
                        out.push_str(&format!("peer.{}.keepalive={}\n", peer.public_key, ka));
                    }
                }
                out.push('\n');
            }
            _ => {}
        }

        Ok(out)
    }
}

impl Default for ConnectionManager {
    fn default() -> Self {
        Self::new()
    }
}

impl Default for ConnectionConfig {
    fn default() -> Self {
        Self {
            name: String::new(),
            uuid: Uuid::new_v4().to_string(),
            connection_type: ConnectionType::Ethernet,
            interface_name: None,
            autoconnect: true,
            autoconnect_priority: 0,
            autoconnect_retries: -1,
            timestamp: None,
            read_only: false,
            permissions: Vec::new(),
            ipv4: IpConfig::default(),
            ipv6: IpConfig::default(),
            proxy: crate::config::ProxyConfig::default(),
            meter: crate::config::MeterConfig::default(),
            type_config: crate::config::ConnectionTypeConfig::Ethernet(crate::config::EthernetConfig::default()),
        }
    }
}