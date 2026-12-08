//! DHCP client integration for network manager

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use async_trait::async_trait;
use tokio::process::Command as TokioCommand;
use tokio::sync::mpsc;
use crate::{Error, Result};
use crate::config::{DhcpConfig, DhcpClientConfig};

/// DHCP event
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DhcpEvent {
    /// Lease obtained
    Bound {
        interface: String,
        address: Ipv4Addr,
        netmask: Ipv4Addr,
        gateway: Option<Ipv4Addr>,
        dns_servers: Vec<Ipv4Addr>,
        dns_search: Vec<String>,
        ntp_servers: Vec<Ipv4Addr>,
        server_id: Ipv4Addr,
        lease_time: Duration,
        renewal_time: Duration,
        rebind_time: Duration,
    },
    /// Lease renewed
    Renewed {
        interface: String,
        address: Ipv4Addr,
        lease_time: Duration,
    },
    /// Lease expired
    Expired {
        interface: String,
    },
    /// Lease released
    Released {
        interface: String,
    },
    /// DHCP error
    Error {
        interface: String,
        message: String,
    },
    /// DHCP6 event
    Dhcp6(Dhcp6Event),
}

/// DHCPv6 event
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Dhcp6Event {
    Bound {
        interface: String,
        address: Ipv6Addr,
        prefix_len: u8,
        dns_servers: Vec<Ipv6Addr>,
        dns_search: Vec<String>,
        ntp_servers: Vec<Ipv6Addr>,
        lease_time: Duration,
    },
    Renewed {
        interface: String,
        address: Ipv6Addr,
        lease_time: Duration,
    },
    Expired {
        interface: String,
    },
    Released {
        interface: String,
    },
    Error {
        interface: String,
        message: String,
    },
}

/// DHCP client trait
#[async_trait]
pub trait DhcpClient: Send + Sync {
    async fn start(&mut self, interface: &str, config: &DhcpClientConfig) -> Result<()>;
    async fn stop(&mut self, interface: &str) -> Result<()>;
    async fn renew(&mut self, interface: &str) -> Result<()>;
    async fn release(&mut self, interface: &str) -> Result<()>;
    fn get_event_receiver(&self) -> Option<mpsc::Receiver<DhcpEvent>>;
}

/// dhcpcd client implementation
pub struct DhcpcdClient {
    config: DhcpClientConfig,
    processes: Arc<RwLock<HashMap<String, tokio::process::Child>>>,
    event_tx: Option<mpsc::Sender<DhcpEvent>>,
    event_rx: Option<mpsc::Receiver<DhcpEvent>>,
}

impl DhcpcdClient {
    pub fn new(config: DhcpClientConfig) -> Self {
        let (tx, rx) = mpsc::channel(100);
        Self {
            config,
            processes: Arc::new(RwLock::new(HashMap::new())),
            event_tx: Some(tx),
            event_rx: Some(rx),
        }
    }

    /// Start dhcpcd for an interface
    pub async fn start_interface(&self, interface: &str) -> Result<()> {
        let mut cmd = TokioCommand::new("dhcpcd");
        cmd.arg("-n") // Run in foreground
            .arg("-w") // Wait for carrier
            .arg(interface)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .stdin(Stdio::null());

        // Add custom options based on config
        if let Some(hostname) = &self.config.hostname {
            cmd.arg("-h").arg(hostname);
        }
        if let Some(client_id) = &self.config.client_id {
            cmd.arg("-I").arg(client_id);
        }
        if !self.config.send_hostname {
            cmd.arg("-H");
        }
        if let Some(vendor) = &self.config.vendor_class {
            cmd.arg("-V").arg(vendor);
        }
        if self.config.persist {
            cmd.arg("-p");
        }

        let mut child = cmd.spawn()?;

        // Monitor stdout/stderr for events
        let interface = interface.to_string();
        let tx = self.event_tx.clone();
        tokio::spawn(async move {
            // Parse dhcpcd output for events
            // This would parse the dhcpcd script output
        });

        let mut processes = self.processes.write().unwrap();
        processes.insert(interface.to_string(), child);

        Ok(())
    }

    /// Stop dhcpcd for an interface
    pub async fn stop_interface(&self, interface: &str) -> Result<()> {
        let mut processes = self.processes.write().unwrap();
        if let Some(mut child) = processes.remove(interface) {
            // Send SIGTERM
            child.kill().await?;
            child.wait().await?;
        }
        Ok(())
    }

    /// Release lease
    pub async fn release_interface(&self, interface: &str) -> Result<()> {
        let output = TokioCommand::new("dhcpcd")
            .arg("-k") // Release lease
            .arg(interface)
            .output()
            .await?;

        if !output.status.success() {
            return Err(Error::Dhcp(format!("dhcpcd release failed: {}", String::from_utf8_lossy(&output.stderr))));
        }
        Ok(())
    }

    /// Renew lease
    pub async fn renew_interface(&self, interface: &str) -> Result<()> {
        let output = TokioCommand::new("dhcpcd")
            .arg("-n") // Renew
            .arg(interface)
            .output()
            .await?;

        if !output.status.success() {
            return Err(Error::Dhcp(format!("dhcpcd renew failed: {}", String::from_utf8_lossy(&output.stderr))));
        }
        Ok(())
    }
}

#[async_trait]
impl DhcpClient for DhcpcdClient {
    async fn start(&mut self, interface: &str, config: &DhcpClientConfig) -> Result<()> {
        self.config = config.clone();
        self.start_interface(interface).await
    }

    async fn stop(&mut self, interface: &str) -> Result<()> {
        self.stop_interface(interface).await
    }

    async fn renew(&mut self, interface: &str) -> Result<()> {
        self.renew_interface(interface).await
    }

    async fn release(&mut self, interface: &str) -> Result<()> {
        self.release_interface(interface).await
    }

    fn get_event_receiver(&self) -> Option<mpsc::Receiver<DhcpEvent>> {
        self.event_rx.clone()
    }
}

/// Built-in DHCP client (minimal implementation)
pub struct BuiltinDhcpClient {
    config: DhcpClientConfig,
    sockets: Arc<RwLock<HashMap<String, DhcpSocket>>>,
    event_tx: Option<mpsc::Sender<DhcpEvent>>,
    event_rx: Option<mpsc::Receiver<DhcpEvent>>,
}

struct DhcpSocket {
    socket: tokio::net::UdpSocket,
    interface: String,
    xid: u32,
    state: DhcpState,
    lease: Option<DhcpLease>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DhcpState {
    Init,
    Selecting,
    Requesting,
    Bound,
    Renewing,
    Rebinding,
}

#[derive(Debug, Clone)]
struct DhcpLease {
    address: Ipv4Addr,
    netmask: Ipv4Addr,
    gateway: Option<Ipv4Addr>,
    dns_servers: Vec<Ipv4Addr>,
    dns_search: Vec<String>,
    server_id: Ipv4Addr,
    lease_time: Duration,
    renewal_time: Duration,
    rebind_time: Duration,
    expiry: Instant,
}

impl BuiltinDhcpClient {
    pub fn new(config: DhcpClientConfig) -> Self {
        let (tx, rx) = mpsc::channel(100);
        Self {
            config,
            sockets: Arc::new(RwLock::new(HashMap::new())),
            event_tx: Some(tx),
            event_rx: Some(rx),
        }
    }

    pub async fn start_interface(&self, interface: &str) -> Result<()> {
        // Bind to DHCP port
        let socket = tokio::net::UdpSocket::bind("0.0.0.0:68").await?;
        socket.set_broadcast(true)?;

        // Set SO_BINDTODEVICE to bind to interface
        #[cfg(target_os = "linux")]
        {
            use std::os::unix::io::AsRawFd;
            use nix::sys::socket::setsockopt;
            use nix::sys::socket::sockopt::BindToDevice;
            setsockopt(socket.as_raw_fd(), BindToDevice, Some(interface.as_bytes()))?;
        }

        let dhcp_socket = DhcpSocket {
            socket,
            interface: interface.to_string(),
            xid: rand::random(),
            state: DhcpState::Init,
            lease: None,
        };

        let mut sockets = self.sockets.write().unwrap();
        sockets.insert(interface.to_string(), dhcp_socket);

        // Start DHCP discovery
        self.send_discover(interface).await?;

        // Start listener
        self.start_listener(interface).await;

        Ok(())
    }

    async fn send_discover(&self, interface: &str) -> Result<()> {
        let sockets = self.sockets.read().unwrap();
        if let Some(sock) = sockets.get(interface) {
            let packet = self.build_discover_packet(sock.xid, interface)?;
            sock.socket.send_to(&packet, ("255.255.255.255", 67)).await?;
        }
        Ok(())
    }

    fn build_discover_packet(&self, xid: u32, interface: &str) -> Result<Vec<u8>> {
        // Build DHCP DISCOVER packet
        let mut packet = Vec::with_capacity(548);

        // Boot request (1)
        packet.push(1);
        // Hardware type: Ethernet (1)
        packet.push(1);
        // Hardware address length: 6
        packet.push(6);
        // Hops: 0
        packet.push(0);
        // Transaction ID
        packet.extend_from_slice(&xid.to_be_bytes());
        // Seconds elapsed: 0
        packet.extend_from_slice(&0u16.to_be_bytes());
        // Flags: broadcast
        packet.extend_from_slice(&0x8000u16.to_be_bytes());
        // Client IP: 0.0.0.0
        packet.extend_from_slice(&[0, 0, 0, 0]);
        // Your IP: 0.0.0.0
        packet.extend_from_slice(&[0, 0, 0, 0]);
        // Server IP: 0.0.0.0
        packet.extend_from_slice(&[0, 0, 0, 0]);
        // Gateway IP: 0.0.0.0
        packet.extend_from_slice(&[0, 0, 0, 0]);
        // Client hardware address (16 bytes)
        // Would get MAC from interface
        packet.extend_from_slice(&[0u8; 16]);
        // Server name (64 bytes)
        packet.extend_from_slice(&[0u8; 64]);
        // Boot file (128 bytes)
        packet.extend_from_slice(&[0u8; 128]);
        // Magic cookie
        packet.extend_from_slice(&[99, 130, 83, 99]);

        // Options
        // Message type: DISCOVER (1)
        packet.push(53); packet.push(1); packet.push(1);
        // Client identifier
        if let Some(client_id) = &self.config.client_id {
            packet.push(61);
            packet.push(client_id.len() as u8 + 1);
            packet.push(1); // Hardware type
            packet.extend_from_slice(client_id.as_bytes());
        }
        // Requested options
        packet.push(55);
        packet.push(self.config.request_options.len() as u8);
        packet.extend_from_slice(&self.config.request_options);
        // Hostname
        if self.config.send_hostname {
            if let Some(hostname) = &self.config.hostname {
                packet.push(12);
                packet.push(hostname.len() as u8);
                packet.extend_from_slice(hostname.as_bytes());
            }
        }
        // Vendor class
        if let Some(vendor) = &self.config.vendor_class {
            packet.push(60);
            packet.push(vendor.len() as u8);
            packet.extend_from_slice(vendor.as_bytes());
        }
        // End
        packet.push(255);

        Ok(packet)
    }

    async fn start_listener(&self, interface: &str) {
        let sockets = self.sockets.clone();
        let tx = self.event_tx.clone();
        let interface = interface.to_string();

        tokio::spawn(async move {
            let mut buf = [0u8; 1500];
            loop {
                let sockets = sockets.read().unwrap();
                if let Some(sock) = sockets.get(&interface) {
                    match sock.socket.recv_from(&mut buf).await {
                        Ok((len, _)) => {
                            if let Some(event) = Self::parse_dhcp_packet(&buf[..len], &interface) {
                                if let Some(tx) = &tx {
                                    let _ = tx.send(event).await;
                                }
                            }
                        }
                        Err(e) => {
                            log::error!("DHCP recv error: {}", e);
                            break;
                        }
                    }
                } else {
                    break;
                }
            }
        });
    }

    fn parse_dhcp_packet(data: &[u8], interface: &str) -> Option<DhcpEvent> {
        if data.len() < 240 {
            return None;
        }

        // Check magic cookie
        if &data[236..240] != &[99, 130, 83, 99] {
            return None;
        }

        // Parse options
        let mut i = 240;
        let mut msg_type = 0u8;
        let mut server_id = None;
        let mut lease_time = 0u32;
        let mut renewal_time = 0u32;
        let mut rebind_time = 0u32;
        let mut subnet_mask = None;
        let mut router = None;
        let mut dns_servers = Vec::new();
        let mut domain_search = Vec::new();

        while i < data.len() {
            let opt = data[i];
            if opt == 255 { break; }
            if opt == 0 { i += 1; continue; }
            if i + 1 >= data.len() { break; }
            let len = data[i + 1] as usize;
            if i + 2 + len > data.len() { break; }

            match opt {
                1 => subnet_mask = Some(Ipv4Addr::from(<[u8; 4]>::try_from(&data[i+2..i+2+len]).ok()?)),
                3 => router = Some(Ipv4Addr::from(<[u8; 4]>::try_from(&data[i+2..i+2+len]).ok()?)),
                6 => {
                    for j in (0..len).step_by(4) {
                        if j + 4 <= len {
                            if let Ok(ip) = Ipv4Addr::from(<[u8; 4]>::try_from(&data[i+2+j..i+2+j+4]).ok()?) {
                                dns_servers.push(ip);
                            }
                        }
                    }
                }
                15 => {
                    domain_search = String::from_utf8_lossy(&data[i+2..i+2+len]).split(',').map(|s| s.to_string()).collect();
                }
                51 => lease_time = u32::from_be_bytes(<[u8; 4]>::try_from(&data[i+2..i+6]).ok()?),
                53 => msg_type = data[i+2],
                54 => server_id = Some(Ipv4Addr::from(<[u8; 4]>::try_from(&data[i+2..i+6]).ok()?)),
                58 => renewal_time = u32::from_be_bytes(<[u8; 4]>::try_from(&data[i+2..i+6]).ok()?),
                59 => rebind_time = u32::from_be_bytes(<[u8; 4]>::try_from(&data[i+2..i+6]).ok()?),
                _ => {}
            }

            i += 2 + len;
        }

        let your_ip = Ipv4Addr::from(<[u8; 4]>::try_from(&data[16..20]).ok()?);

        match msg_type {
            2 => Some(DhcpEvent::Bound { // DHCPOFFER
                interface: interface.to_string(),
                address: your_ip,
                netmask: subnet_mask.unwrap_or(Ipv4Addr::new(255, 255, 255, 0)),
                gateway: router,
                dns_servers,
                dns_search: domain_search,
                ntp_servers: Vec::new(),
                server_id: server_id.unwrap_or(Ipv4Addr::UNSPECIFIED),
                lease_time: Duration::from_secs(lease_time as u64),
                renewal_time: Duration::from_secs(renewal_time as u64),
                rebind_time: Duration::from_secs(rebind_time as u64),
            }),
            5 => Some(DhcpEvent::Bound { // DHCPACK
                interface: interface.to_string(),
                address: your_ip,
                netmask: subnet_mask.unwrap_or(Ipv4Addr::new(255, 255, 255, 0)),
                gateway: router,
                dns_servers,
                dns_search: domain_search,
                ntp_servers: Vec::new(),
                server_id: server_id.unwrap_or(Ipv4Addr::UNSPECIFIED),
                lease_time: Duration::from_secs(lease_time as u64),
                renewal_time: Duration::from_secs(renewal_time as u64),
                rebind_time: Duration::from_secs(rebind_time as u64),
            }),
            _ => None,
        }
    }
}

#[async_trait]
impl DhcpClient for BuiltinDhcpClient {
    async fn start(&mut self, interface: &str, config: &DhcpClientConfig) -> Result<()> {
        self.config = config.clone();
        self.start_interface(interface).await
    }

    async fn stop(&mut self, interface: &str) -> Result<()> {
        let mut sockets = self.sockets.write().unwrap();
        sockets.remove(interface);
        Ok(())
    }

    async fn renew(&mut self, interface: &str) -> Result<()> {
        // Send DHCPREQUEST for renewal
        Ok(())
    }

    async fn release(&mut self, interface: &str) -> Result<()> {
        // Send DHCPRELEASE
        Ok(())
    }

    fn get_event_receiver(&self) -> Option<mpsc::Receiver<DhcpEvent>> {
        self.event_rx.clone()
    }
}

/// DHCP client manager
pub struct DhcpManager {
    client: Box<dyn DhcpClient>,
    active_interfaces: Arc<RwLock<HashMap<String, DhcpInterfaceState>>>,
}

#[derive(Debug, Clone)]
pub struct DhcpInterfaceState {
    pub interface: String,
    pub state: DhcpInterfaceStateType,
    pub lease: Option<DhcpLease>,
    pub started: Instant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DhcpInterfaceStateType {
    Stopped,
    Starting,
    Running,
    Bound,
    Renewing,
    Releasing,
    Failed,
}

impl DhcpManager {
    pub fn new(config: &DhcpConfig) -> Result<Self> {
        // Use dhcpcd if available, otherwise built-in
        let client: Box<dyn DhcpClient> = if Self::dhcpcd_available() {
            Box::new(DhcpcdClient::new(config.client.clone()))
        } else {
            Box::new(BuiltinDhcpClient::new(config.client.clone()))
        };

        Ok(Self {
            client,
            active_interfaces: Arc::new(RwLock::new(HashMap::new())),
        })
    }

    fn dhcpcd_available() -> bool {
        Command::new("which").arg("dhcpcd").output().map(|o| o.status.success()).unwrap_or(false)
    }

    pub async fn start(&mut self, interface: &str) -> Result<()> {
        let mut interfaces = self.active_interfaces.write().unwrap();
        interfaces.insert(interface.to_string(), DhcpInterfaceState {
            interface: interface.to_string(),
            state: DhcpInterfaceStateType::Starting,
            lease: None,
            started: Instant::now(),
        });

        self.client.start(interface, &DhcpClientConfig::default()).await?;

        interfaces.get_mut(interface).map(|s| s.state = DhcpInterfaceStateType::Running);
        Ok(())
    }

    pub async fn stop(&mut self, interface: &str) -> Result<()> {
        self.client.stop(interface).await?;
        let mut interfaces = self.active_interfaces.write().unwrap();
        interfaces.remove(interface);
        Ok(())
    }

    pub async fn renew(&mut self, interface: &str) -> Result<()> {
        self.client.renew(interface).await
    }

    pub async fn release(&mut self, interface: &str) -> Result<()> {
        self.client.release(interface).await
    }

    pub fn get_state(&self, interface: &str) -> Option<DhcpInterfaceState> {
        let interfaces = self.active_interfaces.read().unwrap();
        interfaces.get(interface).cloned()
    }

    pub fn get_event_receiver(&self) -> Option<mpsc::Receiver<DhcpEvent>> {
        self.client.get_event_receiver()
    }

    pub async fn process_events(&mut self) -> Result<()> {
        if let Some(mut rx) = self.get_event_receiver() {
            while let Some(event) = rx.recv().await {
                self.handle_event(event).await?;
            }
        }
        Ok(())
    }

    async fn handle_event(&mut self, event: DhcpEvent) -> Result<()> {
        match event {
            DhcpEvent::Bound { interface, address, netmask, gateway, dns_servers, dns_search, ntp_servers, server_id, lease_time, renewal_time, rebind_time, .. } => {
                let mut interfaces = self.active_interfaces.write().unwrap();
                if let Some(state) = interfaces.get_mut(&interface) {
                    state.state = DhcpInterfaceStateType::Bound;
                    state.lease = Some(DhcpLease {
                        address,
                        netmask,
                        gateway,
                        dns_servers,
                        dns_search,
                        ntp_servers,
                        server_id,
                        lease_time,
                        renewal_time,
                        rebind_time,
                        expiry: Instant::now() + lease_time,
                    });
                }
            }
            DhcpEvent::Renewed { interface, .. } => {
                let mut interfaces = self.active_interfaces.write().unwrap();
                if let Some(state) = interfaces.get_mut(&interface) {
                    state.state = DhcpInterfaceStateType::Bound;
                }
            }
            DhcpEvent::Expired { interface } => {
                let mut interfaces = self.active_interfaces.write().unwrap();
                if let Some(state) = interfaces.get_mut(&interface) {
                    state.state = DhcpInterfaceStateType::Failed;
                    state.lease = None;
                }
            }
            DhcpEvent::Released { interface } => {
                let mut interfaces = self.active_interfaces.write().unwrap();
                if let Some(state) = interfaces.get_mut(&interface) {
                    state.state = DhcpInterfaceStateType::Stopped;
                    state.lease = None;
                }
            }
            DhcpEvent::Error { interface, message } => {
                let mut interfaces = self.active_interfaces.write().unwrap();
                if let Some(state) = interfaces.get_mut(&interface) {
                    state.state = DhcpInterfaceStateType::Failed;
                }
                log::error!("DHCP error on {}: {}", interface, message);
            }
            _ => {}
        }
        Ok(())
    }
}