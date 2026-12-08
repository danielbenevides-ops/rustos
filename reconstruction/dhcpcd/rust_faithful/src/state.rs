use crate::config::{Config, InterfaceConfig};
use crate::interface::InterfaceManager;
use crate::packet::{Dhcpv4Packet, Dhcpv6Packet};
use std::collections::HashMap;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, Mutex, RwLock};
use tokio::time::interval;
use tracing::{debug, info, warn};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub enum StateEvent {
    Dhcpv4Packet(String, Dhcpv4Packet),
    Dhcpv6Packet(String, Dhcpv6Packet),
    InterfaceUp(String),
    InterfaceDown(String),
    InterfaceAdded(String),
    InterfaceRemoved(String),
    LeaseExpired(String),
    LeaseRenew(String),
    LeaseRebind(String),
    ConfigReload(Config),
    Shutdown,
    HookComplete(String, HookResult),
    Ipv4llProbe(String),
    Ipv4llAnnounce(String),
    Ipv4llConflict(String, Ipv4Addr),
}

#[derive(Debug, Clone)]
pub enum HookResult {
    Success,
    Failure(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dhcpv4State {
    Init,
    Selecting,
    Requesting,
    Bound,
    Renewing,
    Rebinding,
    InitReboot,
    Rebooting,
    Release,
    Stopped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dhcpv6State {
    Init,
    Solicit,
    Request,
    Confirm,
    Renew,
    Rebind,
    Release,
    Bound,
    Stopped,
}

#[derive(Debug, Clone)]
pub struct Dhcpv4Lease {
    pub interface: String,
    pub ip: Ipv4Addr,
    pub subnet_mask: Ipv4Addr,
    pub routers: Vec<Ipv4Addr>,
    pub dns_servers: Vec<Ipv4Addr>,
    pub domain_name: Option<String>,
    pub hostname: Option<String>,
    pub server_id: Ipv4Addr,
    pub lease_time: u32,
    pub renewal_time: u32,
    pub rebind_time: u32,
    pub acquired: Instant,
    pub xid: u32,
}

#[derive(Debug, Clone)]
pub struct Dhcpv6Lease {
    pub interface: String,
    pub iaid: u32,
    pub addresses: Vec<Ipv6LeaseAddress>,
    pub prefixes: Vec<Ipv6LeasePrefix>,
    pub dns_servers: Vec<Ipv6Addr>,
    pub domain_search: Vec<String>,
    pub server_duid: Vec<u8>,
    pub preferred_lifetime: u32,
    pub valid_lifetime: u32,
    pub acquired: Instant,
    pub transaction_id: [u8; 3],
}

#[derive(Debug, Clone)]
pub struct Ipv6LeaseAddress {
    pub addr: Ipv6Addr,
    pub prefix_len: u8,
    pub preferred_lifetime: u32,
    pub valid_lifetime: u32,
}

#[derive(Debug, Clone)]
pub struct Ipv6LeasePrefix {
    pub prefix: Ipv6Addr,
    pub prefix_len: u8,
    pub preferred_lifetime: u32,
    pub valid_lifetime: u32,
}

#[derive(Debug, Clone)]
pub struct Ipv4llState {
    pub interface: String,
    pub ip: Ipv4Addr,
    pub probing: bool,
    pub probes_sent: u8,
    pub announced: bool,
}

pub struct DaemonState {
    pub config: Arc<RwLock<Config>>,
    pub iface_mgr: Arc<InterfaceManager>,
    pub event_tx: mpsc::UnboundedSender<StateEvent>,
    pub event_rx: Mutex<mpsc::UnboundedReceiver<StateEvent>>,
    pub dhcpv4_leases: Arc<RwLock<HashMap<String, Dhcpv4Lease>>>,
    pub dhcpv6_leases: Arc<RwLock<HashMap<String, Dhcpv6Lease>>>,
    pub ipv4ll_states: Arc<RwLock<HashMap<String, Ipv4llState>>>,
    pub dhcpv4_states: Arc<RwLock<HashMap<String, Dhcpv4State>>>,
    pub dhcpv6_states: Arc<RwLock<HashMap<String, Dhcpv6State>>>,
    pub running: Arc<RwLock<bool>>,
}

impl DaemonState {
    pub fn new(config: Config, iface_mgr: Arc<InterfaceManager>) -> Self {
        let (tx, rx) = mpsc::unbounded_channel();
        Self {
            config: Arc::new(RwLock::new(config)),
            iface_mgr,
            event_tx: tx,
            event_rx: Mutex::new(rx),
            dhcpv4_leases: Arc::new(RwLock::new(HashMap::new())),
            dhcpv6_leases: Arc::new(RwLock::new(HashMap::new())),
            ipv4ll_states: Arc::new(RwLock::new(HashMap::new())),
            dhcpv4_states: Arc::new(RwLock::new(HashMap::new())),
            dhcpv6_states: Arc::new(RwLock::new(HashMap::new())),
            running: Arc::new(RwLock::new(true)),
        }
    }

    pub fn sender(&self) -> mpsc::UnboundedSender<StateEvent> {
        self.event_tx.clone()
    }

    pub async fn next_event(&self) -> Option<StateEvent> {
        self.event_rx.lock().await.recv().await
    }

    pub async fn config(&self) -> Config {
        self.config.read().await.clone()
    }

    pub async fn iface_mgr(&self) -> Arc<InterfaceManager> {
        self.iface_mgr.clone()
    }

    pub async fn get_dhcpv4_lease(&self, iface: &str) -> Option<Dhcpv4Lease> {
        self.dhcpv4_leases.read().await.get(iface).cloned()
    }

    pub async fn set_dhcpv4_lease(&self, lease: Dhcpv4Lease) {
        self.dhcpv4_leases.write().await.insert(lease.interface.clone(), lease);
    }

    pub async fn remove_dhcpv4_lease(&self, iface: &str) {
        self.dhcpv4_leases.write().await.remove(iface);
    }

    pub async fn get_dhcpv6_lease(&self, iface: &str) -> Option<Dhcpv6Lease> {
        self.dhcpv6_leases.read().await.get(iface).cloned()
    }

    pub async fn set_dhcpv6_lease(&self, lease: Dhcpv6Lease) {
        self.dhcpv6_leases.write().await.insert(lease.interface.clone(), lease);
    }

    pub async fn remove_dhcpv6_lease(&self, iface: &str) {
        self.dhcpv6_leases.write().await.remove(iface);
    }

    pub async fn get_ipv4ll_state(&self, iface: &str) -> Option<Ipv4llState> {
        self.ipv4ll_states.read().await.get(iface).cloned()
    }

    pub async fn set_ipv4ll_state(&self, state: Ipv4llState) {
        self.ipv4ll_states.write().await.insert(state.interface.clone(), state);
    }

    pub async fn remove_ipv4ll_state(&self, iface: &str) {
        self.ipv4ll_states.write().await.remove(iface);
    }

    pub async fn get_dhcpv4_state(&self, iface: &str) -> Dhcpv4State {
        self.dhcpv4_states.read().await.get(iface).cloned().unwrap_or(Dhcpv4State::Init)
    }

    pub async fn set_dhcpv4_state(&self, iface: &str, state: Dhcpv4State) {
        self.dhcpv4_states.write().await.insert(iface.to_string(), state);
    }

    pub async fn get_dhcpv6_state(&self, iface: &str) -> Dhcpv6State {
        self.dhcpv6_states.read().await.get(iface).cloned().unwrap_or(Dhcpv6State::Init)
    }

    pub async fn set_dhcpv6_state(&self, iface: &str, state: Dhcpv6State) {
        self.dhcpv6_states.write().await.insert(iface.to_string(), state);
    }

    pub async fn handle_event(&self, event: StateEvent) -> Result<(), Box<dyn std::error::Error>> {
        match event {
            StateEvent::Dhcpv4Packet(iface, packet) => self.handle_dhcpv4_packet(iface, packet).await?,
            StateEvent::Dhcpv6Packet(iface, packet) => self.handle_dhcpv6_packet(iface, packet).await?,
            StateEvent::InterfaceUp(iface) => self.handle_interface_up(iface).await?,
            StateEvent::InterfaceDown(iface) => self.handle_interface_down(iface).await?,
            StateEvent::InterfaceAdded(iface) => self.handle_interface_added(iface).await?,
            StateEvent::InterfaceRemoved(iface) => self.handle_interface_removed(iface).await?,
            StateEvent::LeaseExpired(iface) => self.handle_lease_expired(iface).await?,
            StateEvent::LeaseRenew(iface) => self.handle_lease_renew(iface).await?,
            StateEvent::LeaseRebind(iface) => self.handle_lease_rebind(iface).await?,
            StateEvent::ConfigReload(config) => self.handle_config_reload(config).await?,
            StateEvent::Shutdown => self.handle_shutdown().await?,
            StateEvent::HookComplete(iface, result) => self.handle_hook_complete(iface, result).await?,
            StateEvent::Ipv4llProbe(iface) => self.handle_ipv4ll_probe(iface).await?,
            StateEvent::Ipv4llAnnounce(iface) => self.handle_ipv4ll_announce(iface).await?,
            StateEvent::Ipv4llConflict(iface, ip) => self.handle_ipv4ll_conflict(iface, ip).await?,
        }
        Ok(())
    }

    async fn handle_dhcpv4_packet(&self, iface: String, packet: Dhcpv4Packet) -> Result<(), Box<dyn std::error::Error>> {
        let state = self.get_dhcpv4_state(&iface).await;
        let msg_type = packet.get_message_type();
        
        debug!("DHCPv4 packet on {}: state={:?}, type={:?}", iface, state, msg_type);

        match (state.clone(), msg_type) {
            (Dhcpv4State::Selecting, Some(Dhcpv4MessageType::Offer)) => {
                self.handle_dhcpv4_offer(iface, packet).await?;
            }
            (Dhcpv4State::Requesting, Some(Dhcpv4MessageType::Ack)) => {
                self.handle_dhcpv4_ack(iface, packet).await?;
            }
            (Dhcpv4State::Requesting, Some(Dhcpv4MessageType::Nak)) => {
                self.handle_dhcpv4_nak(iface, packet).await?;
            }
            (Dhcpv4State::Bound, Some(Dhcpv4MessageType::Ack)) => {
                // Renewal ACK
                self.handle_dhcpv4_ack(iface, packet).await?;
            }
            (Dhcpv4State::Renewing, Some(Dhcpv4MessageType::Ack)) => {
                self.handle_dhcpv4_ack(iface, packet).await?;
            }
            (Dhcpv4State::Renewing, Some(Dhcpv4MessageType::Nak)) => {
                self.handle_dhcpv4_nak(iface, packet).await?;
            }
            (Dhcpv4State::Rebinding, Some(Dhcpv4MessageType::Ack)) => {
                self.handle_dhcpv4_ack(iface, packet).await?;
            }
            (Dhcpv4State::Rebinding, Some(Dhcpv4MessageType::Nak)) => {
                self.handle_dhcpv4_nak(iface, packet).await?;
            }
            (Dhcpv4State::InitReboot, Some(Dhcpv4MessageType::Ack)) => {
                self.handle_dhcpv4_ack(iface, packet).await?;
            }
            (Dhcpv4State::InitReboot, Some(Dhcpv4MessageType::Nak)) => {
                self.handle_dhcpv4_nak(iface, packet).await?;
            }
            _ => {
                debug!("Ignoring DHCPv4 packet in state {:?}", state);
            }
        }
        Ok(())
    }

    async fn handle_dhcpv4_offer(&self, iface: String, packet: Dhcpv4Packet) -> Result<(), Box<dyn std::error::Error>> {
        let config = self.config.read().await;
        let iface_config = config.get_interface_config(&iface);
        
        // Validate offer
        let server_id = packet.get_server_id().ok_or("No server ID in offer")?;
        let ip = packet.yiaddr;
        let subnet_mask = packet.get_subnet_mask().ok_or("No subnet mask in offer")?;
        let lease_time = packet.get_lease_time().unwrap_or(3600);
        let routers = packet.get_routers();
        let dns_servers = packet.get_dns_servers();
        let domain_name = packet.get_domain_name();
        let hostname = packet.get_hostname();

        // Check required options
        for req in &config.global.require {
            if packet.get_option(*req).is_none() {
                warn!("Offer missing required option {}", req);
                return Ok(());
            }
        }

        // Send REQUEST
        let mut request = Dhcpv4Packet::new_request(
            self.iface_mgr.get_interface(&iface).await.unwrap().mac,
            packet.xid
        );
        request.set_message_type(Dhcpv4MessageType::Request);
        request.ciaddr = Ipv4Addr::UNSPECIFIED;
        request.add_option(50, ip.octets().to_vec()); // Requested IP
        request.add_option(54, server_id.octets().to_vec()); // Server ID
        
        // Add requested options
        for opt in &config.global.request {
            request.add_option(*opt, vec![]);
        }
        for opt in &iface_config.request {
            request.add_option(*opt, vec![]);
        }

        // Add client ID
        if let Some(client_id) = iface_config.clientid.as_ref().or(config.global.clientid.as_ref()) {
            request.add_client_id(client_id.as_bytes());
        }

        self.iface_mgr.send_dhcpv4(&iface, &request).await?;
        self.set_dhcpv4_state(&iface, Dhcpv4State::Requesting).await;
        
        info!("Sent DHCPv4 REQUEST for {} on {}", ip, iface);
        Ok(())
    }

    async fn handle_dhcpv4_ack(&self, iface: String, packet: Dhcpv4Packet) -> Result<(), Box<dyn std::error::Error>> {
        let ip = packet.yiaddr;
        let subnet_mask = packet.get_subnet_mask().ok_or("No subnet mask in ACK")?;
        let lease_time = packet.get_lease_time().unwrap_or(3600);
        let renewal_time = packet.get_option(58).and_then(|o| {
            let data = o.get_data();
            if data.len() == 4 { Some(u32::from_be_bytes([data[0], data[1], data[2], data[3]])) } else { None }
        }).unwrap_or(lease_time / 2);
        let rebind_time = packet.get_option(59).and_then(|o| {
            let data = o.get_data();
            if data.len() == 4 { Some(u32::from_be_bytes([data[0], data[1], data[2], data[3]])) } else { None }
        }).unwrap_or(lease_time * 7 / 8);
        let routers = packet.get_routers();
        let dns_servers = packet.get_dns_servers();
        let domain_name = packet.get_domain_name();
        let hostname = packet.get_hostname();
        let server_id = packet.get_server_id().ok_or("No server ID in ACK")?;

        let lease = Dhcpv4Lease {
            interface: iface.clone(),
            ip,
            subnet_mask,
            routers,
            dns_servers,
            domain_name,
            hostname,
            server_id,
            lease_time,
            renewal_time,
            rebind_time,
            acquired: std::time::Instant::now(),
            xid: packet.xid,
        };

        // Configure interface - Linux only
        #[cfg(target_os = "linux")]
        {
            let prefix_len = subnet_mask.octets().iter().map(|b| b.count_ones()).sum::<u32>() as u8;
            let net = ipnet::Ipv4Net::new(ip, prefix_len)?;
            self.iface_mgr.add_ipv4_address(&iface, net).await?;

            // Add routes
            for router in &lease.routers {
                self.iface_mgr.add_ipv4_route(&iface, ipnet::Ipv4Net::new(Ipv4Addr::UNSPECIFIED, 0)?, Some(*router), 
                    self.config.read().await.global.metric).await?;
            }
        }

        // Store lease
        self.set_dhcpv4_lease(lease).await;
        self.set_dhcpv4_state(&iface, Dhcpv4State::Bound).await;

        // Schedule renewal
        self.schedule_renewal(iface.clone(), renewal_time);
        
        // Run hooks
        self.run_hooks(&iface, "bound").await?;

        info!("DHCPv4 lease acquired: {} on {}", ip, iface);
        Ok(())
    }

    async fn handle_dhcpv4_nak(&self, iface: String, _packet: Dhcpv4Packet) -> Result<(), Box<dyn std::error::Error>> {
        warn!("DHCPv4 NAK received on {}", iface);
        self.set_dhcpv4_state(&iface, Dhcpv4State::Init).await;
        // Restart DHCP process
        self.start_dhcpv4(iface).await?;
        Ok(())
    }

    async fn handle_dhcpv6_packet(&self, iface: String, packet: Dhcpv6Packet) -> Result<(), Box<dyn std::error::Error>> {
        let state = self.get_dhcpv6_state(&iface).await;
        
        debug!("DHCPv6 packet on {}: state={:?}, type={:?}", iface, state, packet.msg_type);

        match (state.clone(), packet.msg_type) {
            (Dhcpv6State::Solicit, Dhcpv6MessageType::Advertise) => {
                self.handle_dhcpv6_advertise(iface, packet).await?;
            }
            (Dhcpv6State::Request, Dhcpv6MessageType::Reply) => {
                self.handle_dhcpv6_reply(iface, packet).await?;
            }
            (Dhcpv6State::Renew, Dhcpv6MessageType::Reply) => {
                self.handle_dhcpv6_reply(iface, packet).await?;
            }
            (Dhcpv6State::Rebind, Dhcpv6MessageType::Reply) => {
                self.handle_dhcpv6_reply(iface, packet).await?;
            }
            _ => {
                debug!("Ignoring DHCPv6 packet in state {:?}", state);
            }
        }
        Ok(())
    }

    async fn handle_dhcpv6_advertise(&self, iface: String, packet: Dhcpv6Packet) -> Result<(), Box<dyn std::error::Error>> {
        // Select best advertise (prefer higher preference)
        let preference = packet.get_preference().unwrap_or(0);
        
        // Send REQUEST
        let mut request = Dhcpv6Packet::new(Dhcpv6MessageType::Request, packet.transaction_id);
        request.add_client_id(&self.generate_duid().await?);
        if let Some(server_id) = packet.get_server_id() {
            request.add_server_id(&server_id);
        }
        if let Some(ia_na) = packet.get_ia_na() {
            request.add_option(3, ia_na.get_data().to_vec());
        }

        self.iface_mgr.send_dhcpv6(&iface, &request).await?;
        self.set_dhcpv6_state(&iface, Dhcpv6State::Request).await;
        
        info!("Sent DHCPv6 REQUEST on {}", iface);
        Ok(())
    }

    async fn handle_dhcpv6_reply(&self, iface: String, packet: Dhcpv6Packet) -> Result<(), Box<dyn std::error::Error>> {
        let status = packet.get_status_code();
        if status == Some(1) { // NoAddrsAvail
            warn!("DHCPv6: No addresses available on {}", iface);
            return Ok(());
        }

        // Parse IA_NA for addresses
        let mut addresses = Vec::new();
        if let Some(ia_na) = packet.get_ia_na() {
            // Parse sub-options
            let data = ia_na.get_data();
            if data.len() >= 12 {
                // IAID, T1, T2
                let iaid = u32::from_be_bytes([data[0], data[1], data[2], data[3]]);
                let t1 = u32::from_be_bytes([data[4], data[5], data[6], data[7]]);
                let t2 = u32::from_be_bytes([data[8], data[9], data[10], data[11]]);
                
                // Parse sub-options
                let mut pos = 12;
                while pos + 4 <= data.len() {
                    let opt_code = u16::from_be_bytes([data[pos], data[pos+1]]);
                    let opt_len = u16::from_be_bytes([data[pos+2], data[pos+3]]) as usize;
                    pos += 4;
                    if pos + opt_len <= data.len() {
                        if opt_code == 5 { // IAADDR
                            let addr_data = &data[pos..pos+opt_len];
                            if addr_data.len() >= 24 {
                                let addr = Ipv6Addr::from(<[u8; 16]>::try_from(&addr_data[0..16]).unwrap());
                                let preferred = u32::from_be_bytes([
                                    addr_data[16], addr_data[17], addr_data[18], addr_data[19]
                                ]);
                                let valid = u32::from_be_bytes([
                                    addr_data[20], addr_data[21], addr_data[22], addr_data[23]
                                ]);
                                addresses.push(Ipv6LeaseAddress {
                                    addr,
                                    prefix_len: 64, // Default
                                    preferred_lifetime: preferred,
                                    valid_lifetime: valid,
                                });
                            }
                        }
                        pos += opt_len;
                    }
                }
            }
        }

        let dns_servers = packet.get_dns_servers();
        let domain_search = packet.get_domain_search();
        let server_duid = packet.get_server_id().unwrap_or_default();

        let lease = Dhcpv6Lease {
            interface: iface.clone(),
            iaid: 0, // Would extract from IA_NA
            addresses,
            prefixes: Vec::new(),
            dns_servers,
            domain_search,
            server_duid,
            preferred_lifetime: 3600,
            valid_lifetime: 7200,
            acquired: std::time::Instant::now(),
            transaction_id: packet.transaction_id,
        };

        // Configure interface - Linux only
        #[cfg(target_os = "linux")]
        {
            for addr in &lease.addresses {
                let net = ipnet::Ipv6Net::new(addr.addr, addr.prefix_len)?;
                self.iface_mgr.add_ipv6_address(&iface, net).await?;
            }
        }

        // Add routes
        for addr in &lease.addresses {
            // Add default route via router (would need router from RA)
        }

        self.set_dhcpv6_lease(lease).await;
        self.set_dhcpv6_state(&iface, Dhcpv6State::Bound).await;

        // Schedule renewal
        self.schedule_dhcpv6_renewal(iface.clone());
        
        // Run hooks
        self.run_hooks(&iface, "bound6").await?;

        info!("DHCPv6 lease acquired on {}", iface);
        Ok(())
    }

    async fn handle_interface_up(&self, iface: String) -> Result<(), Box<dyn std::error::Error>> {
        info!("Interface {} up", iface);
        let config = self.config.read().await;
        if config.ipv4_enabled() {
            self.start_dhcpv4(iface.clone()).await?;
        }
        if config.ipv6_enabled() {
            self.start_dhcpv6(iface.clone()).await?;
        }
        if config.ipv4ll_enabled() {
            self.start_ipv4ll(iface).await?;
        }
        Ok(())
    }

    async fn handle_interface_down(&self, iface: String) -> Result<(), Box<dyn std::error::Error>> {
        info!("Interface {} down", iface);
        self.release_dhcpv4(&iface).await?;
        self.release_dhcpv6(&iface).await?;
        self.stop_ipv4ll(&iface).await?;
        Ok(())
    }

    async fn handle_interface_added(&self, iface: String) -> Result<(), Box<dyn std::error::Error>> {
        info!("Interface {} added", iface);
        self.handle_interface_up(iface).await
    }

    async fn handle_interface_removed(&self, iface: String) -> Result<(), Box<dyn std::error::Error>> {
        info!("Interface {} removed", iface);
        self.handle_interface_down(iface).await
    }

    async fn handle_lease_expired(&self, iface: String) -> Result<(), Box<dyn std::error::Error>> {
        warn!("DHCPv4 lease expired on {}", iface);
        self.release_dhcpv4(&iface).await?;
        self.start_dhcpv4(iface).await?;
        Ok(())
    }

    async fn handle_lease_renew(&self, iface: String) -> Result<(), Box<dyn std::error::Error>> {
        info!("DHCPv4 lease renewal on {}", iface);
        self.set_dhcpv4_state(&iface, Dhcpv4State::Renewing).await;
        self.send_dhcpv4_renew(iface).await?;
        Ok(())
    }

    async fn handle_lease_rebind(&self, iface: String) -> Result<(), Box<dyn std::error::Error>> {
        info!("DHCPv4 lease rebind on {}", iface);
        self.set_dhcpv4_state(&iface, Dhcpv4State::Rebinding).await;
        self.send_dhcpv4_rebind(iface).await?;
        Ok(())
    }

    async fn handle_config_reload(&self, config: Config) -> Result<(), Box<dyn std::error::Error>> {
        info!("Reloading configuration");
        *self.config.write().await = config;
        // Re-evaluate interfaces
        Ok(())
    }

    async fn handle_shutdown(&self) -> Result<(), Box<dyn std::error::Error>> {
        info!("Shutting down");
        *self.running.write().await = false;
        
        let interfaces: Vec<String> = self.dhcpv4_leases.read().await.keys().cloned().collect();
        for iface in interfaces {
            self.release_dhcpv4(&iface).await?;
            self.release_dhcpv6(&iface).await?;
        }
        Ok(())
    }

    async fn handle_hook_complete(&self, _iface: String, _result: HookResult) -> Result<(), Box<dyn std::error::Error>> {
        Ok(())
    }

    async fn handle_ipv4ll_probe(&self, iface: String) -> Result<(), Box<dyn std::error::Error>> {
        // Handled by IPv4LL module
        Ok(())
    }

    async fn handle_ipv4ll_announce(&self, iface: String) -> Result<(), Box<dyn std::error::Error>> {
        // Handled by IPv4LL module
        Ok(())
    }

    async fn handle_ipv4ll_conflict(&self, iface: String, ip: Ipv4Addr) -> Result<(), Box<dyn std::error::Error>> {
        warn!("IPv4LL conflict on {}: {}", iface, ip);
        self.stop_ipv4ll(&iface).await?;
        // Try new address
        self.start_ipv4ll(iface).await?;
        Ok(())
    }

    async fn start_dhcpv4(&self, iface: String) -> Result<(), Box<dyn std::error::Error>> {
        self.set_dhcpv4_state(&iface, Dhcpv4State::Selecting).await;
        
        let mac = self.iface_mgr.get_interface(&iface).await.unwrap().mac;
        let xid = rand::random::<u32>();
        
        let mut discover = Dhcpv4Packet::new_request(mac, xid);
        discover.set_message_type(Dhcpv4MessageType::Discover);
        
        let config = self.config.read().await;
        for opt in &config.global.request {
            discover.add_option(*opt, vec![]);
        }
        let iface_config = config.get_interface_config(&iface);
        for opt in &iface_config.request {
            discover.add_option(*opt, vec![]);
        }
        
        if let Some(client_id) = iface_config.clientid.as_ref().or(config.global.clientid.as_ref()) {
            discover.add_client_id(client_id.as_bytes());
        }

        self.iface_mgr.send_dhcpv4(&iface, &discover).await?;
        info!("Sent DHCPv4 DISCOVER on {}", iface);
        Ok(())
    }

    async fn send_dhcpv4_renew(&self, iface: String) -> Result<(), Box<dyn std::error::Error>> {
        let lease = self.get_dhcpv4_lease(&iface).await.ok_or("No lease to renew")?;
        let mac = self.iface_mgr.get_interface(&iface).await.unwrap().mac;
        
        let mut renew = Dhcpv4Packet::new_request(mac, lease.xid);
        renew.set_message_type(Dhcpv4MessageType::Request);
        renew.ciaddr = lease.ip;
        renew.add_option(50, lease.ip.octets().to_vec());
        renew.add_option(54, lease.server_id.octets().to_vec());
        
        let config = self.config.read().await;
        for opt in &config.global.request {
            renew.add_option(*opt, vec![]);
        }
        let iface_config = config.get_interface_config(&iface);
        for opt in &iface_config.request {
            renew.add_option(*opt, vec![]);
        }
        
        if let Some(client_id) = iface_config.clientid.as_ref().or(config.global.clientid.as_ref()) {
            renew.add_client_id(client_id.as_bytes());
        }

        self.iface_mgr.send_dhcpv4(&iface, &renew).await?;
        Ok(())
    }

    async fn send_dhcpv4_rebind(&self, iface: String) -> Result<(), Box<dyn std::error::Error>> {
        let lease = self.get_dhcpv4_lease(&iface).await.ok_or("No lease to rebind")?;
        let mac = self.iface_mgr.get_interface(&iface).await.unwrap().mac;
        
        let mut rebind = Dhcpv4Packet::new_request(mac, lease.xid);
        rebind.set_message_type(Dhcpv4MessageType::Request);
        rebind.ciaddr = lease.ip;
        rebind.add_option(50, lease.ip.octets().to_vec());
        rebind.add_option(54, lease.server_id.octets().to_vec());
        
        let config = self.config.read().await;
        for opt in &config.global.request {
            rebind.add_option(*opt, vec![]);
        }
        let iface_config = config.get_interface_config(&iface);
        for opt in &iface_config.request {
            rebind.add_option(*opt, vec![]);
        }
        
        if let Some(client_id) = iface_config.clientid.as_ref().or(config.global.clientid.as_ref()) {
            rebind.add_client_id(client_id.as_bytes());
        }

        self.iface_mgr.send_dhcpv4(&iface, &rebind).await?;
        Ok(())
    }

    async fn release_dhcpv4(&self, iface: &str) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(lease) = self.get_dhcpv4_lease(iface).await {
            let mac = self.iface_mgr.get_interface(iface).await.unwrap().mac;
            
            let mut release = Dhcpv4Packet::new_request(mac, lease.xid);
            release.set_message_type(Dhcpv4MessageType::Release);
            release.ciaddr = lease.ip;
            release.add_option(54, lease.server_id.octets().to_vec());
            
            self.iface_mgr.send_dhcpv4(iface, &release).await?;
            
            // Remove address and routes - Linux only
            #[cfg(target_os = "linux")]
            {
                let prefix_len = lease.subnet_mask.octets().iter().map(|b| b.count_ones()).sum::<u32>() as u8;
                let net = ipnet::Ipv4Net::new(lease.ip, prefix_len)?;
                self.iface_mgr.remove_ipv4_address(iface, net).await?;
                for router in &lease.routers {
                    self.iface_mgr.remove_ipv4_route(iface, ipnet::Ipv4Net::new(Ipv4Addr::UNSPECIFIED, 0)?, Some(*router)).await?;
                }
            }
            
            self.remove_dhcpv4_lease(iface).await;
            self.set_dhcpv4_state(iface, Dhcpv4State::Release).await;
        }
        Ok(())
    }

    async fn start_dhcpv6(&self, iface: String) -> Result<(), Box<dyn std::error::Error>> {
        self.set_dhcpv6_state(&iface, Dhcpv6State::Solicit).await;
        
        let transaction_id = [rand::random::<u8>(), rand::random::<u8>(), rand::random::<u8>()];
        let mut solicit = Dhcpv6Packet::new(Dhcpv6MessageType::Solicit, transaction_id);
        solicit.add_client_id(&self.generate_duid().await?);
        solicit.add_elapsed_time(0);
        solicit.add_option_request(&[23, 24, 15, 31]); // DNS, Domain search, SIP servers, NTP
        
        self.iface_mgr.send_dhcpv6(&iface, &solicit).await?;
        info!("Sent DHCPv6 SOLICIT on {}", iface);
        Ok(())
    }

    async fn release_dhcpv6(&self, iface: &str) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(lease) = self.get_dhcpv6_lease(iface).await {
            let mut release = Dhcpv6Packet::new(Dhcpv6MessageType::Release, lease.transaction_id);
            release.add_client_id(&self.generate_duid().await?);
            release.add_server_id(&lease.server_duid);
            release.add_ia_na(lease.iaid, 0, 0);
            
            self.iface_mgr.send_dhcpv6(iface, &release).await?;
            
            // Remove addresses - Linux only
            #[cfg(target_os = "linux")]
            {
                for addr in &lease.addresses {
                    let net = ipnet::Ipv6Net::new(addr.addr, addr.prefix_len)?;
                    self.iface_mgr.remove_ipv6_address(iface, net).await?;
                }
            }
            
            self.remove_dhcpv6_lease(iface).await;
            self.set_dhcpv6_state(iface, Dhcpv6State::Release).await;
        }
        Ok(())
    }

    async fn start_ipv4ll(&self, iface: String) -> Result<(), Box<dyn std::error::Error>> {
        // Generate link-local address (169.254.x.x)
        let ip = Self::generate_link_local_ip();
        
        let state = Ipv4llState {
            interface: iface.clone(),
            ip,
            probing: true,
            probes_sent: 0,
            announced: false,
        };
        
        self.set_ipv4ll_state(state).await;
        
        // Send ARP probes
        self.send_arp_probe(&iface, ip).await?;
        
        // Schedule probe timer
        self.schedule_ipv4ll_probe(iface);
        Ok(())
    }

    async fn stop_ipv4ll(&self, iface: &str) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(state) = self.get_ipv4ll_state(iface).await {
            if state.announced {
                // Send ARP announce to remove
                self.send_arp_announce(iface, state.ip, false).await?;
            }
            self.remove_ipv4ll_state(iface).await;
            
            // Remove address - Linux only
            #[cfg(target_os = "linux")]
            {
                let net = ipnet::Ipv4Net::new(state.ip, 16)?;
                self.iface_mgr.remove_ipv4_address(iface, net).await?;
            }
        }
        Ok(())
    }

    fn generate_link_local_ip() -> Ipv4Addr {
        // 169.254.0.0/16 - pick random in range 169.254.1.0 - 169.254.254.255
        let a = 169;
        let b = 254;
        let c = rand::random::<u8>() as u8;
        let d = rand::random::<u8>() as u8;
        // Ensure not network/broadcast
        let c = if c == 0 { 1 } else if c == 255 { 254 } else { c };
        let d = if d == 0 { 1 } else if d == 255 { 254 } else { d };
        Ipv4Addr::new(a, b, c, d)
    }

    async fn send_arp_probe(&self, iface: &str, ip: Ipv4Addr) -> Result<(), Box<dyn std::error::Error>> {
        // Send ARP probe (sender IP = 0.0.0.0, target IP = probe IP)
        // This would use raw sockets or the interface manager
        Ok(())
    }

    async fn send_arp_announce(&self, iface: &str, ip: Ipv4Addr, gratuitous: bool) -> Result<(), Box<dyn std::error::Error>> {
        // Send ARP announce
        Ok(())
    }

    fn schedule_renewal(&self, iface: String, renewal_time: u32) {
        let sender = self.event_tx.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(renewal_time as u64)).await;
            let _ = sender.send(StateEvent::LeaseRenew(iface));
        });
    }

    fn schedule_dhcpv6_renewal(&self, iface: String) {
        let sender = self.event_tx.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(3600)).await; // Default
            let _ = sender.send(StateEvent::LeaseRenew(iface));
        });
    }

    fn schedule_ipv4ll_probe(&self, iface: String) {
        let sender = self.event_tx.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(1)).await;
            let _ = sender.send(StateEvent::Ipv4llProbe(iface));
        });
    }

    async fn generate_duid(&self) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        // Generate DUID-LL (Link Layer)
        let config = self.config.read().await;
        if let Some(duid_str) = &config.global.duid {
            // Parse existing DUID
            return Ok(hex::decode(duid_str)?);
        }
        
        // Generate new DUID-LL
        let interfaces = self.iface_mgr.get_managed_interfaces().await;
        if let Some(iface) = interfaces.first() {
            let mut duid = vec![0, 3]; // DUID-LL type
            duid.extend_from_slice(&1u16.to_be_bytes()); // Hardware type: Ethernet
            duid.extend_from_slice(&iface.mac);
            return Ok(duid);
        }
        
        // Fallback: DUID-EN (Enterprise)
        let mut duid = vec![0, 2]; // DUID-EN
        duid.extend_from_slice(&32473u32.to_be_bytes()); // IANA enterprise number
        duid.extend_from_slice(&rand::random::<u64>().to_be_bytes());
        Ok(duid)
    }

    async fn run_hooks(&self, iface: &str, reason: &str) -> Result<(), Box<dyn std::error::Error>> {
        // Hook execution would be implemented in hook.rs
        Ok(())
    }

    pub async fn release_all_leases(&self) -> Result<(), Box<dyn std::error::Error>> {
        let interfaces: Vec<String> = self.dhcpv4_leases.read().await.keys().cloned().collect();
        for iface in interfaces {
            self.release_dhcpv4(&iface).await?;
            self.release_dhcpv6(&iface).await?;
            self.stop_ipv4ll(&iface).await?;
        }
        Ok(())
    }

    pub async fn reload_config(&self, config: Config) {
        let _ = self.sender().send(StateEvent::ConfigReload(config));
    }
}

use crate::packet::Dhcpv4MessageType;
use crate::packet::Dhcpv6MessageType;