//! VPN management for network manager

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use async_trait::async_trait;
use tokio::process::Command as TokioCommand;
use tokio::sync::mpsc;
use ipnet::{IpNet, Ipv4Net, Ipv6Net};
use crate::{Error, Result};
use crate::config::{VpnConfig, VpnConnectionConfig, VpnType};

/// VPN connection state
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VpnState {
    Disconnected,
    Connecting,
    Connected,
    Disconnecting,
    Failed,
}

/// VPN connection info
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VpnConnection {
    pub name: String,
    pub vpn_type: VpnType,
    pub state: VpnState,
    pub config: VpnConnectionConfig,
    pub local_address: Option<IpAddr>,
    pub remote_address: Option<IpAddr>,
    pub virtual_interface: Option<String>,
    pub bytes_sent: u64,
    pub bytes_received: u64,
    pub start_time: Option<Instant>,
    pub error: Option<String>,
}

/// VPN manager trait
#[async_trait]
pub trait VpnManager: Send + Sync {
    async fn start(&mut self) -> Result<()>;
    async fn stop(&mut self) -> Result<()>;
    async fn connect(&self, name: &str) -> Result<()>;
    async fn disconnect(&self, name: &str) -> Result<()>;
    async fn get_state(&self, name: &str) -> Result<VpnState>;
    async fn get_connection(&self, name: &str) -> Result<VpnConnection>;
    async fn list_connections(&self) -> Result<Vec<VpnConnection>>;
    async fn add_connection(&self, config: VpnConnectionConfig) -> Result<String>;
    async fn remove_connection(&self, name: &str) -> Result<()>;
    fn get_event_receiver(&self) -> Option<mpsc::Receiver<VpnEvent>>;
}

/// VPN event
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum VpnEvent {
    Connecting { name: String },
    Connected { name: String, interface: String, local_addr: IpAddr, remote_addr: IpAddr },
    Disconnected { name: String, reason: String },
    StateChange { name: String, state: VpnState },
    Error { name: String, error: String },
    ConfigAdded { name: String },
    ConfigRemoved { name: String },
}

/// VPN type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VpnType {
    WireGuard,
    OpenVPN,
    OpenConnect,
    Vpnc,
    PPTP,
    L2TP,
    IKEv2,
    SSTP,
}

/// WireGuard VPN manager
pub struct WireGuardManager {
    config: VpnConfig,
    connections: Arc<RwLock<HashMap<String, WireGuardConnection>>>,
    wg_quick_path: PathBuf,
    event_tx: Option<mpsc::Sender<VpnEvent>>,
    event_rx: Option<mpsc::Receiver<VpnEvent>>,
}

#[derive(Debug, Clone)]
struct WireGuardConnection {
    name: String,
    config: VpnConnectionConfig,
    state: VpnState,
    interface: Option<String>,
    process: Option<tokio::process::Child>,
    local_address: Option<IpAddr>,
    remote_address: Option<IpAddr>,
    bytes_sent: u64,
    bytes_received: u64,
    start_time: Option<Instant>,
    error: Option<String>,
}

impl WireGuardManager {
    pub fn new(config: VpnConfig) -> Self {
        let (tx, rx) = mpsc::channel(100);
        Self {
            wg_quick_path: config.wireguard.wg_quick_path.clone(),
            config,
            connections: Arc::new(RwLock::new(HashMap::new())),
            event_tx: Some(tx),
            event_rx: Some(rx),
        }
    }

    pub async fn add_connection(&self, config: VpnConnectionConfig) -> Result<String> {
        if let crate::config::ConnectionTypeConfig::Wireguard(wg_config) = &config.type_config {
            let interface = format!("wg-{}", config.name);

            // Generate wg-quick config
            let wg_config_str = self.generate_wg_config(&interface, wg_config)?;

            // Save config
            let config_path = PathBuf::from("/etc/wireguard").join(format!("{}.conf", interface));
            std::fs::create_dir_all(config_path.parent().unwrap())?;
            std::fs::write(&config_path, wg_config_str)?;

            let conn = WireGuardConnection {
                name: config.name.clone(),
                config,
                state: VpnState::Disconnected,
                interface: Some(interface.clone()),
                process: None,
                local_address: None,
                remote_address: None,
                bytes_sent: 0,
                bytes_received: 0,
                start_time: None,
                error: None,
            };

            let mut connections = self.connections.write().unwrap();
            connections.insert(config.name.clone(), conn);

            if let Some(tx) = &self.event_tx {
                let _ = tx.send(VpnEvent::ConfigAdded { name: config.name.clone() }).await;
            }

            Ok(config.name.clone())
        } else {
            Err(Error::Config("Invalid WireGuard config".into()))
        }
    }

    fn generate_wg_config(&self, interface: &str, config: &crate::config::WireguardConnectionConfig) -> Result<String> {
        let mut out = String::new();
        out.push_str("[Interface]\n");
        out.push_str(&format!("PrivateKey = {}\n", config.private_key));
        if let Some(port) = config.listen_port {
            out.push_str(&format!("ListenPort = {}\n", port));
        }
        if let Some(fwmark) = config.fwmark {
            out.push_str(&format!("FwMark = {}\n", fwmark));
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
            let allowed_ips: Vec<String> = peer.allowed_ips.iter().map(|ip| {
                if ip.prefix_len == 32 || ip.prefix_len == 128 {
                    ip.address.to_string()
                } else {
                    format!("{}/{}", ip.address, ip.prefix_len)
                }
            }).collect();
            out.push_str(&format!("AllowedIPs = {}\n", allowed_ips.join(", ")));
            if let Some(keepalive) = peer.keepalive {
                out.push_str(&format!("PersistentKeepalive = {}\n", keepalive));
            }
            out.push('\n');
        }

        Ok(out)
    }

    pub async fn start_interface(&self, name: &str) -> Result<()> {
        let mut connections = self.connections.write().unwrap();
        if let Some(conn) = connections.get_mut(name) {
            if conn.state != VpnState::Disconnected {
                return Err(Error::Vpn("Connection already active".into()));
            }

            let interface = conn.interface.as_ref().unwrap();

            // Start wg-quick up
            let mut cmd = TokioCommand::new(&self.wg_quick_path);
            cmd.arg("up").arg(interface)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());

            let output = cmd.output().await?;

            if !output.status.success() {
                conn.error = Some(String::from_utf8_lossy(&output.stderr).to_string());
                conn.state = VpnState::Failed;
                return Err(Error::Vpn(format!("wg-quick up failed: {}", conn.error.as_ref().unwrap())));
            }

            // Get interface info
            let local_addr = self.get_interface_address(interface).await?;
            conn.local_address = local_addr;
            conn.state = VpnState::Connected;
            conn.start_time = Some(Instant::now());
            conn.error = None;

            if let Some(tx) = &self.event_tx {
                let _ = tx.send(VpnEvent::Connected {
                    name: name.to_string(),
                    interface: interface.clone(),
                    local_addr: conn.local_address.unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED)),
                    remote_addr: conn.remote_address.unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED)),
                }).await;
            }

            Ok(())
        } else {
            Err(Error::Vpn(format!("Connection {} not found", name)))
        }
    }

    pub async fn stop_interface(&self, name: &str) -> Result<()> {
        let mut connections = self.connections.write().unwrap();
        if let Some(conn) = connections.get_mut(name) {
            if let Some(interface) = &conn.interface {
                // Stop wg-quick
                let mut cmd = TokioCommand::new(&self.wg_quick_path);
                cmd.arg("down").arg(interface)
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped());

                let _ = cmd.output().await;
            }

            conn.state = VpnState::Disconnected;
            conn.local_address = None;
            conn.remote_address = None;
            conn.start_time = None;
            conn.bytes_sent = 0;
            conn.bytes_received = 0;

            if let Some(tx) = &self.event_tx {
                let _ = tx.send(VpnEvent::Disconnected {
                    name: name.to_string(),
                    reason: "User requested".to_string(),
                }).await;
            }

            Ok(())
        } else {
            Err(Error::Vpn(format!("Connection {} not found", name)))
        }
    }

    async fn get_interface_address(&self, interface: &str) -> Result<Option<IpAddr>> {
        // Use `ip addr show` to get interface address
        let output = TokioCommand::new("ip")
            .arg("addr").arg("show").arg(interface)
            .output()
            .await?;

        let output_str = String::from_utf8_lossy(&output.stdout);
        for line in output_str.lines() {
            if line.trim().starts_with("inet ") {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 2 {
                    if let Ok(addr) = parts[1].split('/').next().unwrap().parse() {
                        return Ok(Some(addr));
                    }
                }
            }
        }
        Ok(None)
    }
}

#[async_trait]
impl VpnManager for WireGuardManager {
    async fn start(&mut self) -> Result<()> {
        // Auto-start configured connections
        if self.config.wireguard.auto_start {
            let connections = self.connections.read().unwrap();
            for name in connections.keys() {
                let _ = self.start_interface(name).await;
            }
        }
        Ok(())
    }

    async fn stop(&mut self) -> Result<()> {
        let connections = self.connections.read().unwrap();
        for name in connections.keys() {
            let _ = self.stop_interface(name).await;
        }
        Ok(())
    }

    async fn connect(&self, name: &str) -> Result<()> {
        self.start_interface(name).await
    }

    async fn disconnect(&self, name: &str) -> Result<()> {
        self.stop_interface(name).await
    }

    async fn get_state(&self, name: &str) -> Result<VpnState> {
        let connections = self.connections.read().unwrap();
        connections.get(name).map(|c| c.state).ok_or_else(|| Error::Vpn(format!("Connection {} not found", name)))
    }

    async fn get_connection(&self, name: &str) -> Result<VpnConnection> {
        let connections = self.connections.read().unwrap();
        connections.get(name).map(|c| VpnConnection {
            name: c.name.clone(),
            vpn_type: VpnType::WireGuard,
            state: c.state,
            config: c.config.clone(),
            local_address: c.local_address,
            remote_address: c.remote_address,
            virtual_interface: c.interface.clone(),
            bytes_sent: c.bytes_sent,
            bytes_received: c.bytes_received,
            start_time: c.start_time,
            error: c.error.clone(),
        }).ok_or_else(|| Error::Vpn(format!("Connection {} not found", name)))
    }

    async fn list_connections(&self) -> Result<Vec<VpnConnection>> {
        let connections = self.connections.read().unwrap();
        Ok(connections.values().map(|c| VpnConnection {
            name: c.name.clone(),
            vpn_type: VpnType::WireGuard,
            state: c.state,
            config: c.config.clone(),
            local_address: c.local_address,
            remote_address: c.remote_address,
            virtual_interface: c.interface.clone(),
            bytes_sent: c.bytes_sent,
            bytes_received: c.bytes_received,
            start_time: c.start_time,
            error: c.error.clone(),
        }).collect())
    }

    async fn add_connection(&self, config: VpnConnectionConfig) -> Result<String> {
        self.add_connection(config).await
    }

    async fn remove_connection(&self, name: &str) -> Result<()> {
        let mut connections = self.connections.write().unwrap();
        if let Some(conn) = connections.remove(name) {
            if conn.state != VpnState::Disconnected {
                let _ = self.stop_interface(name).await;
            }
            // Remove config file
            if let Some(interface) = conn.interface {
                let config_path = PathBuf::from("/etc/wireguard").join(format!("{}.conf", interface));
                let _ = std::fs::remove_file(config_path);
            }

            if let Some(tx) = &self.event_tx {
                let _ = tx.send(VpnEvent::ConfigRemoved { name: name.to_string() }).await;
            }

            Ok(())
        } else {
            Err(Error::Vpn(format!("Connection {} not found", name)))
        }
    }

    fn get_event_receiver(&self) -> Option<mpsc::Receiver<VpnEvent>> {
        self.event_rx.clone()
    }
}

/// OpenVPN manager
pub struct OpenVpnManager {
    config: VpnConfig,
    connections: Arc<RwLock<HashMap<String, OpenVpnConnection>>>,
    openvpn_path: PathBuf,
    event_tx: Option<mpsc::Sender<VpnEvent>>,
    event_rx: Option<mpsc::Receiver<VpnEvent>>,
}

#[derive(Debug, Clone)]
struct OpenVpnConnection {
    name: String,
    config: VpnConnectionConfig,
    state: VpnState,
    process: Option<tokio::process::Child>,
    local_address: Option<IpAddr>,
    remote_address: Option<IpAddr>,
    virtual_interface: Option<String>,
    bytes_sent: u64,
    bytes_received: u64,
    start_time: Option<Instant>,
    error: Option<String>,
}

impl OpenVpnManager {
    pub fn new(config: VpnConfig) -> Self {
        let (tx, rx) = mpsc::channel(100);
        Self {
            openvpn_path: config.openvpn.openvpn_path.clone(),
            config,
            connections: Arc::new(RwLock::new(HashMap::new())),
            event_tx: Some(tx),
            event_rx: Some(rx),
        }
    }

    pub async fn add_connection(&self, config: VpnConnectionConfig) -> Result<String> {
        if let crate::config::ConnectionTypeConfig::Openvpn(ovpn_config) = &config.type_config {
            let conn = OpenVpnConnection {
                name: config.name.clone(),
                config: config.clone(),
                state: VpnState::Disconnected,
                process: None,
                local_address: None,
                remote_address: None,
                virtual_interface: None,
                bytes_sent: 0,
                bytes_received: 0,
                start_time: None,
                error: None,
            };

            let mut connections = self.connections.write().unwrap();
            connections.insert(config.name.clone(), conn);

            if let Some(tx) = &self.event_tx {
                let _ = tx.send(VpnEvent::ConfigAdded { name: config.name.clone() }).await;
            }

            Ok(config.name.clone())
        } else {
            Err(Error::Config("Invalid OpenVPN config".into()))
        }
    }

    pub async fn start_connection(&self, name: &str) -> Result<()> {
        let mut connections = self.connections.write().unwrap();
        if let Some(conn) = connections.get_mut(name) {
            if conn.state != VpnState::Disconnected {
                return Err(Error::Vpn("Connection already active".into()));
            }

            // Build openvpn command
            let mut cmd = TokioCommand::new(&self.openvpn_path);

            if let Some(config_file) = &conn.config.type_config.as_openvpn().and_then(|c| c.config_file.as_ref()) {
                cmd.arg("--config").arg(config_file);
            } else if let Some(config_data) = &conn.config.type_config.as_openvpn().and_then(|c| c.config_data.as_ref()) {
                // Write config to temp file
                let temp_path = format!("/tmp/rustos-openvpn-{}.conf", name);
                std::fs::write(&temp_path, config_data)?;
                cmd.arg("--config").arg(&temp_path);
            }

            // Add common options
            cmd.arg("--daemon")
                .arg("--log-append").arg(format!("/var/log/rustos-openvpn-{}.log", name))
                .arg("--status").arg(format!("/var/run/rustos-openvpn-{}.status", name))
                .arg("--writepid").arg(format!("/var/run/rustos-openvpn-{}.pid", name))
                .arg("--script-security").arg("2")
                .arg("--up").arg("/usr/libexec/rustos-openvpn-up")
                .arg("--down").arg("/usr/libexec/rustos-openvpn-down");

            if let Some(remote) = conn.config.type_config.as_openvpn().and_then(|c| c.remote.first()) {
                cmd.arg("--remote").arg(remote);
            }

            let mut child = cmd.spawn()?;

            conn.process = Some(child);
            conn.state = VpnState::Connecting;
            conn.start_time = Some(Instant::now());
            conn.error = None;

            // Monitor process
            self.monitor_process(name.to_string()).await;

            Ok(())
        } else {
            Err(Error::Vpn(format!("Connection {} not found", name)))
        }
    }

    async fn monitor_process(&self, name: String) {
        let connections = self.connections.clone();
        let tx = self.event_tx.clone();

        tokio::spawn(async move {
            // In real implementation, would monitor the process and parse status file
            tokio::time::sleep(Duration::from_secs(5)).await;

            let mut conns = connections.write().unwrap();
            if let Some(conn) = conns.get_mut(&name) {
                conn.state = VpnState::Connected;
                conn.local_address = Some(IpAddr::V4(Ipv4Addr::new(10, 8, 0, 2)));
                conn.virtual_interface = Some("tun0".to_string());

                if let Some(tx) = &tx {
                    let _ = tx.send(VpnEvent::Connected {
                        name: name.clone(),
                        interface: "tun0".to_string(),
                        local_addr: conn.local_address.unwrap(),
                        remote_addr: conn.remote_address.unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED)),
                    }).await;
                }
            }
        });
    }
}

impl crate::config::ConnectionTypeConfig {
    fn as_openvpn(&self) -> Option<&crate::config::OpenvpnConnectionConfig> {
        match self {
            crate::config::ConnectionTypeConfig::Openvpn(c) => Some(c),
            _ => None,
        }
    }
}

#[async_trait]
impl VpnManager for OpenVpnManager {
    async fn start(&mut self) -> Result<()> {
        if self.config.openvpn.auto_start {
            let connections = self.connections.read().unwrap();
            for name in connections.keys() {
                let _ = self.start_connection(name).await;
            }
        }
        Ok(())
    }

    async fn stop(&mut self) -> Result<()> {
        let connections = self.connections.read().unwrap();
        for name in connections.keys() {
            let _ = self.disconnect(name).await;
        }
        Ok(())
    }

    async fn connect(&self, name: &str) -> Result<()> {
        self.start_connection(name).await
    }

    async fn disconnect(&self, name: &str) -> Result<()> {
        let mut connections = self.connections.write().unwrap();
        if let Some(conn) = connections.get_mut(name) {
            if let Some(mut proc) = conn.process.take() {
                proc.kill().await?;
            }
            conn.state = VpnState::Disconnected;
            conn.local_address = None;
            conn.remote_address = None;
            conn.virtual_interface = None;

            if let Some(tx) = &self.event_tx {
                let _ = tx.send(VpnEvent::Disconnected {
                    name: name.to_string(),
                    reason: "User requested".to_string(),
                }).await;
            }
            Ok(())
        } else {
            Err(Error::Vpn(format!("Connection {} not found", name)))
        }
    }

    async fn get_state(&self, name: &str) -> Result<VpnState> {
        let connections = self.connections.read().unwrap();
        connections.get(name).map(|c| c.state).ok_or_else(|| Error::Vpn(format!("Connection {} not found", name)))
    }

    async fn get_connection(&self, name: &str) -> Result<VpnConnection> {
        let connections = self.connections.read().unwrap();
        connections.get(name).map(|c| VpnConnection {
            name: c.name.clone(),
            vpn_type: VpnType::OpenVPN,
            state: c.state,
            config: c.config.clone(),
            local_address: c.local_address,
            remote_address: c.remote_address,
            virtual_interface: c.virtual_interface.clone(),
            bytes_sent: c.bytes_sent,
            bytes_received: c.bytes_received,
            start_time: c.start_time,
            error: c.error.clone(),
        }).ok_or_else(|| Error::Vpn(format!("Connection {} not found", name)))
    }

    async fn list_connections(&self) -> Result<Vec<VpnConnection>> {
        let connections = self.connections.read().unwrap();
        Ok(connections.values().map(|c| VpnConnection {
            name: c.name.clone(),
            vpn_type: VpnType::OpenVPN,
            state: c.state,
            config: c.config.clone(),
            local_address: c.local_address,
            remote_address: c.remote_address,
            virtual_interface: c.virtual_interface.clone(),
            bytes_sent: c.bytes_sent,
            bytes_received: c.bytes_received,
            start_time: c.start_time,
            error: c.error.clone(),
        }).collect())
    }

    async fn add_connection(&self, config: VpnConnectionConfig) -> Result<String> {
        self.add_connection(config).await
    }

    async fn remove_connection(&self, name: &str) -> Result<()> {
        let mut connections = self.connections.write().unwrap();
        if connections.remove(name).is_some() {
            if let Some(tx) = &self.event_tx {
                let _ = tx.send(VpnEvent::ConfigRemoved { name: name.to_string() }).await;
            }
            Ok(())
        } else {
            Err(Error::Vpn(format!("Connection {} not found", name)))
        }
    }

    fn get_event_receiver(&self) -> Option<mpsc::Receiver<VpnEvent>> {
        self.event_rx.clone()
    }
}

/// Combined VPN manager
pub struct CombinedVpnManager {
    wireguard: WireGuardManager,
    openvpn: OpenVpnManager,
    // openconnect: OpenConnectManager,
    // vpnc: VpncManager,
    // pptp: PptpManager,
    // l2tp: L2tpManager,
}

impl CombinedVpnManager {
    pub fn new(config: VpnConfig) -> Self {
        Self {
            wireguard: WireGuardManager::new(config.clone()),
            openvpn: OpenVpnManager::new(config),
        }
    }

    pub fn wireguard(&self) -> &WireGuardManager {
        &self.wireguard
    }

    pub fn openvpn(&self) -> &OpenVpnManager {
        &self.openvpn
    }
}