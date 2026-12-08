use crate::config::{Config, InterfaceConfig};
use crate::packet::{Dhcpv4Packet, Dhcpv6Packet};
use crate::privsep::Privsep;
use ipnet::{Ipv4Net, Ipv6Net};
use pnet::datalink::{self, Channel, DataLinkReceiver, DataLinkSender, NetworkInterface};
use pnet::packet::ethernet::{EtherType, EtherTypes, EthernetPacket, MutableEthernetPacket};
use pnet_base::MacAddr;
use pnet::packet::ipv4::Ipv4Packet;
use pnet::packet::ipv6::Ipv6Packet;
use pnet::packet::udp::UdpPacket;
use pnet::packet::Packet;
use socket2::{Domain, Protocol, Socket, Type};
use std::collections::HashMap;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, Mutex, RwLock};
use tokio::task::JoinHandle;
use tracing::{debug, error, info, warn};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum InterfaceError {
    #[error("Interface not found: {0}")]
    NotFound(String),
    #[error("Failed to create socket: {0}")]
    Socket(#[from] std::io::Error),
    #[error("Failed to configure interface: {0}")]
    Config(String),
    #[cfg(target_os = "linux")]
    #[error("Netlink error: {0}")]
    Netlink(#[from] rtnetlink::Error),
    #[error("Privilege separation error: {0}")]
    Privsep(#[from] crate::privsep::PrivsepError),
    #[error("Packet error: {0}")]
    Packet(#[from] crate::packet::PacketError),
}

pub type Result<T> = std::result::Result<T, InterfaceError>;

#[derive(Debug, Clone)]
pub struct Interface {
    pub name: String,
    pub index: u32,
    pub mac: [u8; 6],
    pub mtu: u32,
    pub flags: InterfaceFlags,
    pub ipv4_addrs: Vec<Ipv4Net>,
    pub ipv6_addrs: Vec<Ipv6Net>,
    pub dhcpv4_socket: Option<Arc<Socket>>,
    pub dhcpv6_socket: Option<Arc<Socket>>,
}

bitflags::bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct InterfaceFlags: u32 {
        const UP = 0x1;
        const BROADCAST = 0x2;
        const LOOPBACK = 0x4;
        const POINTOPOINT = 0x8;
        const MULTICAST = 0x10;
        const RUNNING = 0x20;
        const LOWER_UP = 0x40;
        const DYNAMIC = 0x80;
    }
}

impl Interface {
    pub fn from_pnet(iface: &NetworkInterface) -> Option<Self> {
        let mac = iface.mac.as_ref()?.octets();
        Some(Self {
            name: iface.name.clone(),
            index: iface.index as u32,
            mac,
            mtu: 1500, // Default MTU (pnet 0.35 doesn't expose MTU)
            flags: Self::parse_flags(iface),
            ipv4_addrs: iface.ips.iter()
                .filter_map(|ip| match ip {
                    ipnetwork::IpNetwork::V4(v4) => Some(ipnet::Ipv4Net::new(v4.ip(), v4.prefix()).ok()?),
                    _ => None,
                })
                .collect(),
            ipv6_addrs: iface.ips.iter()
                .filter_map(|ip| match ip {
                    ipnetwork::IpNetwork::V6(v6) => Some(ipnet::Ipv6Net::new(v6.ip(), v6.prefix()).ok()?),
                    _ => None,
                })
                .collect(),
            dhcpv4_socket: None,
            dhcpv6_socket: None,
        })
    }

    fn parse_flags(iface: &NetworkInterface) -> InterfaceFlags {
        let mut result = InterfaceFlags::empty();
        if iface.is_up() { result |= InterfaceFlags::UP; }
        if iface.is_broadcast() { result |= InterfaceFlags::BROADCAST; }
        if iface.is_loopback() { result |= InterfaceFlags::LOOPBACK; }
        if iface.is_point_to_point() { result |= InterfaceFlags::POINTOPOINT; }
        if iface.is_multicast() { result |= InterfaceFlags::MULTICAST; }
        // is_running() and is_lower_up() are Linux-only
        #[cfg(target_os = "linux")]
        {
            if iface.is_running() { result |= InterfaceFlags::RUNNING; }
            if iface.is_lower_up() { result |= InterfaceFlags::LOWER_UP; }
        }
        // DYNAMIC not available in pnet 0.35
        result
    }

    pub fn is_up(&self) -> bool {
        self.flags.contains(InterfaceFlags::UP) && self.flags.contains(InterfaceFlags::RUNNING)
    }

    pub fn is_loopback(&self) -> bool {
        self.flags.contains(InterfaceFlags::LOOPBACK)
    }

    pub fn supports_broadcast(&self) -> bool {
        self.flags.contains(InterfaceFlags::BROADCAST)
    }

    pub fn supports_multicast(&self) -> bool {
        self.flags.contains(InterfaceFlags::MULTICAST)
    }
}

// Cross-platform interface manager
#[derive(Clone)]
pub struct InterfaceManager {
    pub config: Config,
    pub interfaces: Arc<RwLock<HashMap<String, Interface>>>,
    #[cfg(target_os = "linux")]
    pub rtnetlink: Handle,
    pub privsep: Arc<Privsep>,
    pub dhcpv4_senders: Arc<Mutex<HashMap<String, Box<dyn DataLinkSender>>>>,
    pub dhcpv6_senders: Arc<Mutex<HashMap<String, Box<dyn DataLinkSender>>>>,
    pub dhcpv4_receivers: Arc<Mutex<HashMap<String, Box<dyn DataLinkReceiver>>>>,
    pub dhcpv6_receivers: Arc<Mutex<HashMap<String, Box<dyn DataLinkReceiver>>>>,
}

#[cfg(target_os = "linux")]
use rtnetlink::{new_connection, Handle};

impl InterfaceManager {
    pub async fn new(config: Config) -> Result<Self> {
        #[cfg(target_os = "linux")]
        let (rtnetlink, _connection) = {
            let (connection, handle, _) = new_connection().map_err(InterfaceError::Netlink)?;
            tokio::spawn(connection);
            (handle, connection)
        };
        
        #[cfg(not(target_os = "linux"))]
        let rtnetlink = (); // Dummy for non-Linux
        
        let privsep = Arc::new(Privsep::new()?);
        
        let mgr = Self {
            config,
            interfaces: Arc::new(RwLock::new(HashMap::new())),
            #[cfg(target_os = "linux")]
            rtnetlink,
            privsep,
            dhcpv4_senders: Arc::new(Mutex::new(HashMap::new())),
            dhcpv6_senders: Arc::new(Mutex::new(HashMap::new())),
            dhcpv4_receivers: Arc::new(Mutex::new(HashMap::new())),
            dhcpv6_receivers: Arc::new(Mutex::new(HashMap::new())),
        };

        mgr.discover_interfaces().await?;
        mgr.setup_dhcp_sockets().await?;

        Ok(mgr)
    }

    async fn discover_interfaces(&self) -> Result<()> {
        let interfaces = datalink::interfaces();
        let mut map = self.interfaces.write().await;
        
        for iface in interfaces {
            if iface.is_loopback() || !iface.is_up() {
                continue;
            }
            if !self.config.should_manage_interface(&iface.name) {
                continue;
            }
            if let Some(interface) = Interface::from_pnet(&iface) {
                info!("Found interface: {} ({})", interface.name, interface.index);
                map.insert(interface.name.clone(), interface);
            }
        }
        Ok(())
    }

    async fn setup_dhcp_sockets(&self) -> Result<()> {
        let interfaces = self.interfaces.read().await;
        
        for (name, iface) in interfaces.iter() {
            if !iface.supports_broadcast() {
                warn!("Interface {} does not support broadcast, skipping DHCPv4", name);
                continue;
            }

            // Create DHCPv4 socket (raw socket on port 68)
            let socket_v4 = self.create_dhcpv4_socket(iface).await?;
            
            // Create DHCPv6 socket (raw socket on port 546)
            let socket_v6 = self.create_dhcpv6_socket(iface).await?;

            // Set up datalink channels for sending/receiving
            let (tx_v4, rx_v4) = self.create_datalink_channel(iface, EtherTypes::Ipv4)?;
            let (tx_v6, rx_v6) = self.create_datalink_channel(iface, EtherTypes::Ipv6)?;

            let mut senders_v4 = self.dhcpv4_senders.lock().await;
            senders_v4.insert(name.clone(), tx_v4);
            let mut receivers_v4 = self.dhcpv4_receivers.lock().await;
            receivers_v4.insert(name.clone(), rx_v4);

            let mut senders_v6 = self.dhcpv6_senders.lock().await;
            senders_v6.insert(name.clone(), tx_v6);
            let mut receivers_v6 = self.dhcpv6_receivers.lock().await;
            receivers_v6.insert(name.clone(), rx_v6);

            // Update interface with sockets
            let mut map = self.interfaces.write().await;
            if let Some(iface_mut) = map.get_mut(name) {
                iface_mut.dhcpv4_socket = Some(Arc::new(socket_v4));
                iface_mut.dhcpv6_socket = Some(Arc::new(socket_v6));
            }
        }
        Ok(())
    }

    async fn create_dhcpv4_socket(&self, iface: &Interface) -> Result<Socket> {
        let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
        socket.set_reuse_address(true)?;
        socket.set_broadcast(true)?;
        #[cfg(target_os = "linux")]
        socket.bind_interface(Some(&std::ffi::OsStr::new(&iface.name)))?;
        socket.bind(&SocketAddr::new(Ipv4Addr::UNSPECIFIED.into(), 68).into())?;
        socket.set_nonblocking(true)?;
        Ok(socket)
    }

    async fn create_dhcpv6_socket(&self, iface: &Interface) -> Result<Socket> {
        let socket = Socket::new(Domain::IPV6, Type::DGRAM, Some(Protocol::UDP))?;
        socket.set_reuse_address(true)?;
        socket.set_multicast_loop_v6(true)?;
        socket.set_multicast_hops_v6(1)?;
        #[cfg(target_os = "linux")]
        socket.bind_interface(Some(&std::ffi::OsStr::new(&iface.name)))?;
        socket.bind(&SocketAddr::new(Ipv6Addr::UNSPECIFIED.into(), 546).into())?;
        socket.set_nonblocking(true)?;
        
        // Join DHCPv6 multicast groups
        #[cfg(target_os = "linux")]
        {
            let all_servers = pnet::packet::ipv6::Ipv6Addr::new(0xff02, 0, 0, 0, 0, 0, 0, 0x1234);
            socket.join_multicast_v6(&all_servers.into(), iface.index)?;
        }
        
        Ok(socket)
    }

    fn create_datalink_channel(&self, iface: &Interface, ethertype: EtherType) -> Result<(Box<dyn DataLinkSender + Send>, Box<dyn DataLinkReceiver + Send>)> {
        let (tx, rx) = match datalink::channel(&NetworkInterface {
            name: iface.name.clone(),
            description: String::new(),
            index: iface.index as u32,
            mac: Some(MacAddr::new(iface.mac[0], iface.mac[1], iface.mac[2], iface.mac[3], iface.mac[4], iface.mac[5])),
            ips: vec![],
            flags: 0,
        }, datalink::Config::default()) {
            Ok(Channel::Ethernet(tx, rx)) => (tx, rx),
            Ok(_) => return Err(InterfaceError::Config("Unexpected channel type".to_string())),
            Err(e) => return Err(InterfaceError::Config(e.to_string())),
        };
        Ok((tx, rx))
    }

    pub async fn get_interface(&self, name: &str) -> Option<Interface> {
        self.interfaces.read().await.get(name).cloned()
    }

    pub async fn get_managed_interfaces(&self) -> Vec<Interface> {
        self.interfaces.read().await.values().cloned().collect()
    }

    pub async fn send_dhcpv4(&self, iface: &str, packet: &Dhcpv4Packet) -> Result<()> {
        let mut senders = self.dhcpv4_senders.lock().await;
        if let Some(sender) = senders.get_mut(iface) {
            let buf = packet.build();
            self.send_ethernet_frame(sender.as_mut(), iface, EtherTypes::Ipv4, &buf).await
        } else {
            Err(InterfaceError::NotFound(iface.to_string()))
        }
    }

    pub async fn send_dhcpv6(&self, iface: &str, packet: &Dhcpv6Packet) -> Result<()> {
        let mut senders = self.dhcpv6_senders.lock().await;
        if let Some(sender) = senders.get_mut(iface) {
            let buf = packet.build();
            self.send_ethernet_frame(sender.as_mut(), iface, EtherTypes::Ipv6, &buf).await
        } else {
            Err(InterfaceError::NotFound(iface.to_string()))
        }
    }

    async fn send_ethernet_frame(&self, sender: &mut dyn DataLinkSender, iface_name: &str, ethertype: EtherType, payload: &[u8]) -> Result<()> {
        let iface = self.interfaces.read().await.get(iface_name).cloned()
            .ok_or_else(|| InterfaceError::NotFound(iface_name.to_string()))?;
        
        let mut buf = vec![0u8; 14 + payload.len()];
        {
            let mut eth = MutableEthernetPacket::new(&mut buf).unwrap();
            eth.set_destination(MacAddr::broadcast());
            eth.set_source(MacAddr::new(
                iface.mac[0], iface.mac[1], iface.mac[2],
                iface.mac[3], iface.mac[4], iface.mac[5]
            ));
            eth.set_ethertype(ethertype);
            eth.set_payload(payload);
        }
        
        if let Some(result) = sender.send_to(&buf, None) {
            result.map_err(|e| InterfaceError::Config(e.to_string()))?;
        }
        Ok(())
    }

    pub async fn receive_dhcpv4(&self, iface: &str) -> Result<Option<Dhcpv4Packet>> {
        let mut receivers = self.dhcpv4_receivers.lock().await;
        if let Some(receiver) = receivers.get_mut(iface) {
            match receiver.next() {
                Ok(frame) => {
                    if let Some(packet) = self.parse_dhcpv4_frame(frame).await? {
                        return Ok(Some(packet));
                    }
                }
                Err(e) => {
                    if e.kind() != std::io::ErrorKind::WouldBlock {
                        return Err(InterfaceError::Config(e.to_string()));
                    }
                }
            }
        }
        Ok(None)
    }

    pub async fn receive_dhcpv6(&self, iface: &str) -> Result<Option<Dhcpv6Packet>> {
        let mut receivers = self.dhcpv6_receivers.lock().await;
        if let Some(receiver) = receivers.get_mut(iface) {
            match receiver.next() {
                Ok(frame) => {
                    if let Some(packet) = self.parse_dhcpv6_frame(frame).await? {
                        return Ok(Some(packet));
                    }
                }
                Err(e) => {
                    if e.kind() != std::io::ErrorKind::WouldBlock {
                        return Err(InterfaceError::Config(e.to_string()));
                    }
                }
            }
        }
        Ok(None)
    }

    async fn parse_dhcpv4_frame(&self, frame: &[u8]) -> Result<Option<Dhcpv4Packet>> {
        if frame.len() < 14 + 20 + 8 {
            return Ok(None);
        }
        let eth = EthernetPacket::new(frame).ok_or_else(|| InterfaceError::Config("Invalid Ethernet frame".to_string()))?;
        if eth.get_ethertype() != EtherTypes::Ipv4 {
            return Ok(None);
        }
        let ipv4 = Ipv4Packet::new(eth.payload()).ok_or_else(|| InterfaceError::Config("Invalid IPv4 packet".to_string()))?;
        if ipv4.get_next_level_protocol() != pnet::packet::ip::IpNextHeaderProtocols::Udp {
            return Ok(None);
        }
        let udp = UdpPacket::new(ipv4.payload()).ok_or_else(|| InterfaceError::Config("Invalid UDP packet".to_string()))?;
        if udp.get_destination() != 68 || udp.get_source() != 67 {
            return Ok(None);
        }
        let dhcp = Dhcpv4Packet::parse(udp.payload())?;
        Ok(Some(dhcp))
    }

    async fn parse_dhcpv6_frame(&self, frame: &[u8]) -> Result<Option<Dhcpv6Packet>> {
        if frame.len() < 14 + 40 + 8 {
            return Ok(None);
        }
        let eth = EthernetPacket::new(frame).ok_or_else(|| InterfaceError::Config("Invalid Ethernet frame".to_string()))?;
        if eth.get_ethertype() != EtherTypes::Ipv6 {
            return Ok(None);
        }
        let ipv6 = Ipv6Packet::new(eth.payload()).ok_or_else(|| InterfaceError::Config("Invalid IPv6 packet".to_string()))?;
        if ipv6.get_next_header() != pnet::packet::ip::IpNextHeaderProtocols::Udp {
            return Ok(None);
        }
        let udp = UdpPacket::new(ipv6.payload()).ok_or_else(|| InterfaceError::Config("Invalid UDP packet".to_string()))?;
        if udp.get_destination() != 546 || udp.get_source() != 547 {
            return Ok(None);
        }
        let dhcp = Dhcpv6Packet::parse(udp.payload())?;
        Ok(Some(dhcp))
    }

    #[cfg(target_os = "linux")]
    pub async fn add_ipv4_address(&self, iface: &str, addr: Ipv4Net) -> Result<()> {
        self.rtnetlink.addr().add(iface, addr.addr(), addr.prefix_len()).execute().await.map_err(InterfaceError::Netlink)?;
        Ok(())
    }

    #[cfg(target_os = "linux")]
    pub async fn remove_ipv4_address(&self, iface: &str, addr: Ipv4Net) -> Result<()> {
        self.rtnetlink.addr().del(iface, addr.addr(), addr.prefix_len()).execute().await.map_err(InterfaceError::Netlink)?;
        Ok(())
    }

    #[cfg(target_os = "linux")]
    pub async fn add_ipv6_address(&self, iface: &str, addr: Ipv6Net) -> Result<()> {
        self.rtnetlink.addr().add(iface, addr.addr(), addr.prefix_len()).execute().await.map_err(InterfaceError::Netlink)?;
        Ok(())
    }

    #[cfg(target_os = "linux")]
    pub async fn remove_ipv6_address(&self, iface: &str, addr: Ipv6Net) -> Result<()> {
        self.rtnetlink.addr().del(iface, addr.addr(), addr.prefix_len()).execute().await.map_err(InterfaceError::Netlink)?;
        Ok(())
    }

    #[cfg(target_os = "linux")]
    pub async fn add_ipv4_route(&self, iface: &str, dest: Ipv4Net, gateway: Option<Ipv4Addr>, metric: u32) -> Result<()> {
        let mut req = self.rtnetlink.route().add();
        req = req
            .v4()
            .destination_prefix(dest.prefix_len())
            .destination(dest.network())
            .output_interface(iface)
            .metric(metric);
        if let Some(gw) = gateway {
            req = req.gateway(gw);
        }
        req.execute().await.map_err(InterfaceError::Netlink)?;
        Ok(())
    }

    #[cfg(target_os = "linux")]
    pub async fn remove_ipv4_route(&self, iface: &str, dest: Ipv4Net, gateway: Option<Ipv4Addr>) -> Result<()> {
        let mut req = self.rtnetlink.route().del();
        req = req
            .v4()
            .destination_prefix(dest.prefix_len())
            .destination(dest.network())
            .output_interface(iface);
        if let Some(gw) = gateway {
            req = req.gateway(gw);
        }
        req.execute().await.map_err(InterfaceError::Netlink)?;
        Ok(())
    }

    #[cfg(target_os = "linux")]
    pub async fn add_ipv6_route(&self, iface: &str, dest: Ipv6Net, gateway: Option<Ipv6Addr>, metric: u32) -> Result<()> {
        let mut req = self.rtnetlink.route().add();
        req = req
            .v6()
            .destination_prefix(dest.prefix_len())
            .destination(dest.network())
            .output_interface(iface)
            .metric(metric);
        if let Some(gw) = gateway {
            req = req.gateway(gw);
        }
        req.execute().await.map_err(InterfaceError::Netlink)?;
        Ok(())
    }

    #[cfg(target_os = "linux")]
    pub async fn remove_ipv6_route(&self, iface: &str, dest: Ipv6Net, gateway: Option<Ipv6Addr>) -> Result<()> {
        let mut req = self.rtnetlink.route().del();
        req = req
            .v6()
            .destination_prefix(dest.prefix_len())
            .destination(dest.network())
            .output_interface(iface);
        if let Some(gw) = gateway {
            req = req.gateway(gw);
        }
        req.execute().await.map_err(InterfaceError::Netlink)?;
        Ok(())
    }

    #[cfg(target_os = "linux")]
    pub async fn set_interface_up(&self, iface: &str) -> Result<()> {
        self.rtnetlink.link().set(iface).up().execute().await.map_err(InterfaceError::Netlink)?;
        Ok(())
    }

    #[cfg(target_os = "linux")]
    pub async fn set_interface_mtu(&self, iface: &str, mtu: u32) -> Result<()> {
        self.rtnetlink.link().set(iface).mtu(mtu).execute().await.map_err(InterfaceError::Netlink)?;
        Ok(())
    }

    pub fn config(&self) -> &Config {
        &self.config
    }
}