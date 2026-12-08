use crate::interface::InterfaceManager;
use crate::state::{DaemonState, StateEvent, Ipv4llState};
use pnet::packet::arp::{ArpHardwareTypes, ArpOperation, ArpOperations, ArpPacket, MutableArpPacket};
use pnet::packet::ethernet::{EtherTypes, MutableEthernetPacket};
use pnet_base::MacAddr;
use pnet::packet::Packet;
use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::time::{interval, timeout};
use tracing::{debug, info, warn};

enum ProbeAction {
    Announce,
    Probe { ip: Ipv4Addr, mac: [u8; 6], probes_sent: u8 },
}

pub struct Ipv4llClient {
    state: Arc<DaemonState>,
    iface_name: String,
    iface_mgr: Arc<InterfaceManager>,
    shutdown_tx: mpsc::UnboundedSender<()>,
    shutdown_rx: mpsc::UnboundedReceiver<()>,
}

impl Ipv4llClient {
    pub async fn new(state: Arc<DaemonState>, iface_name: String) -> Result<Self, Box<dyn std::error::Error>> {
        let iface_mgr = state.iface_mgr.clone();
        let (shutdown_tx, shutdown_rx) = mpsc::unbounded_channel();
        
        Ok(Self {
            state,
            iface_name,
            iface_mgr,
            shutdown_tx,
            shutdown_rx,
        })
    }

    pub async fn run(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        info!("Starting IPv4LL (APIPA) on {}", self.iface_name);
        
        // Generate initial link-local address
        self.generate_and_probe().await?;
        
        // Main loop
        let mut probe_interval = interval(Duration::from_secs(1));
        let mut announce_interval = interval(Duration::from_secs(2));
        let mut conflict_check_interval = interval(Duration::from_millis(500));
        
        loop {
            tokio::select! {
                _ = self.shutdown_rx.recv() => {
                    info!("IPv4LL client shutdown requested for {}", self.iface_name);
                    self.cleanup().await?;
                    break;
                }
                _ = probe_interval.tick() => {
                    if let Err(e) = self.send_probe().await {
                        warn!("Failed to send ARP probe: {}", e);
                    }
                }
                _ = announce_interval.tick() => {
                    if let Err(e) = self.check_announce().await {
                        warn!("Announce check failed: {}", e);
                    }
                }
                _ = conflict_check_interval.tick() => {
                    if let Err(e) = self.check_conflicts().await {
                        warn!("Conflict check failed: {}", e);
                    }
                }
            }
        }
        
        Ok(())
    }

    async fn generate_and_probe(&self) -> Result<(), Box<dyn std::error::Error>> {
        let ip = Self::generate_link_local_ip();
        
        let state = Ipv4llState {
            interface: self.iface_name.clone(),
            ip,
            probing: true,
            probes_sent: 0,
            announced: false,
        };
        
        self.state.ipv4ll_states.write().await.insert(self.iface_name.clone(), state);
        
        // Add address to interface (tentative) - Linux only
        #[cfg(target_os = "linux")]
        {
            let net = ipnet::Ipv4Net::new(ip, 16)?;
            self.iface_mgr.add_ipv4_address(&self.iface_name, net).await?;
        }
        
        // Send initial probes
        for _ in 0..3 {
            self.send_probe().await?;
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        
        Ok(())
    }

    async fn send_probe(&self) -> Result<(), Box<dyn std::error::Error>> {
        // Get state without holding lock across await
        let action = {
            let mut state_guard = self.state.ipv4ll_states.write().await;
            if let Some(state) = state_guard.get_mut(&self.iface_name) {
                if !state.probing {
                    return Ok(());
                }
                
                if state.probes_sent >= 3 {
                    state.probing = false;
                    state.announced = true;
                    ProbeAction::Announce
                } else {
                    let ip = state.ip;
                    let mac = self.iface_mgr.get_interface(&self.iface_name).await.unwrap().mac;
                    let probes_sent = state.probes_sent;
                    state.probes_sent += 1;
                    ProbeAction::Probe { ip, mac, probes_sent }
                }
            } else {
                return Ok(());
            }
        };
        
        match action {
            ProbeAction::Announce => {
                self.send_announce().await?;
            }
            ProbeAction::Probe { ip, mac, probes_sent } => {
                // Send ARP probe (RFC 5227)
                // Sender IP = 0.0.0.0, Target IP = probe IP
                self.send_arp_packet(ip, Ipv4Addr::UNSPECIFIED, ArpOperations::Request, &mac).await?;
                
                debug!("Sent ARP probe {} for {} on {}", probes_sent + 1, ip, self.iface_name);
            }
        }
        Ok(())
    }

    async fn check_announce(&self) -> Result<(), Box<dyn std::error::Error>> {
        let state = self.state.ipv4ll_states.read().await.get(&self.iface_name).cloned();
        if let Some(state) = state {
            if state.announced {
                // Send gratuitous ARP announce
                self.send_announce().await?;
            }
        }
        Ok(())
    }

    async fn send_announce(&self) -> Result<(), Box<dyn std::error::Error>> {
        let state = self.state.ipv4ll_states.read().await.get(&self.iface_name).cloned();
        if let Some(state) = state {
            let ip = state.ip;
            let mac = self.iface_mgr.get_interface(&self.iface_name).await.unwrap().mac;
            
            // Send gratuitous ARP (Sender IP = Target IP = our IP)
            self.send_arp_packet(ip, ip, ArpOperations::Reply, &mac).await?;
            
            info!("Announced IPv4LL address {} on {}", ip, self.iface_name);
            
            // Run hooks
            let sender = self.state.event_tx.clone();
            let _ = sender.send(StateEvent::HookComplete(self.iface_name.clone(), crate::state::HookResult::Success));
        }
        Ok(())
    }

    async fn check_conflicts(&self) -> Result<(), Box<dyn std::error::Error>> {
        // Check for ARP replies to our probes
        // In a real implementation, this would listen for ARP responses
        Ok(())
    }

    async fn send_arp_packet(&self, target_ip: Ipv4Addr, sender_ip: Ipv4Addr, operation: ArpOperation, sender_mac: &[u8; 6]) -> Result<(), Box<dyn std::error::Error>> {
        let iface = self.iface_mgr.get_interface(&self.iface_name).await.unwrap();
        
        // Build ARP packet
        let mut arp_buf = vec![0u8; 28];
        {
            let mut arp = MutableArpPacket::new(&mut arp_buf).unwrap();
            arp.set_hardware_type(ArpHardwareTypes::Ethernet);
            arp.set_protocol_type(EtherTypes::Ipv4);
            arp.set_hw_addr_len(6);
            arp.set_proto_addr_len(4);
            arp.set_operation(operation);
            arp.set_sender_hw_addr(MacAddr::new(
                sender_mac[0], sender_mac[1], sender_mac[2],
                sender_mac[3], sender_mac[4], sender_mac[5]
            ));
            arp.set_sender_proto_addr(sender_ip);
            arp.set_target_hw_addr(MacAddr::new(0, 0, 0, 0, 0, 0));
            arp.set_target_proto_addr(target_ip);
        }
        
        // Build Ethernet frame
        let mut eth_buf = vec![0u8; 14 + arp_buf.len()];
        {
            let mut eth = MutableEthernetPacket::new(&mut eth_buf).unwrap();
            eth.set_destination(MacAddr::broadcast());
            eth.set_source(MacAddr::new(
                iface.mac[0], iface.mac[1], iface.mac[2],
                iface.mac[3], iface.mac[4], iface.mac[5]
            ));
            eth.set_ethertype(EtherTypes::Arp);
            eth.set_payload(&arp_buf);
        }
        
        // Send via interface manager
        let mut senders = self.iface_mgr.dhcpv4_senders.lock().await;
        if let Some(sender) = senders.get_mut(&self.iface_name) {
            if let Some(result) = sender.send_to(&eth_buf, None) {
                result.map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;
            }
        }
        
        Ok(())
    }

    async fn cleanup(&self) -> Result<(), Box<dyn std::error::Error>> {
        if let Some(state) = self.state.ipv4ll_states.read().await.get(&self.iface_name).cloned() {
            if state.announced {
                // Send final ARP announce to release
                let mac = self.iface_mgr.get_interface(&self.iface_name).await.unwrap().mac;
                self.send_arp_packet(state.ip, state.ip, ArpOperations::Reply, &mac).await?;
            }
            
            // Remove address - Linux only
            #[cfg(target_os = "linux")]
            {
                let net = ipnet::Ipv4Net::new(state.ip, 16)?;
                self.iface_mgr.remove_ipv4_address(&self.iface_name, net).await?;
            }
        }
        
        self.state.ipv4ll_states.write().await.remove(&self.iface_name);
        Ok(())
    }

    fn generate_link_local_ip() -> Ipv4Addr {
        // 169.254.0.0/16 - RFC 3927
        // Use random in range 169.254.1.0 - 169.254.254.255
        let c = rand::random::<u8>();
        let d = rand::random::<u8>();
        let c = if c == 0 { 1 } else if c == 255 { 254 } else { c };
        let d = if d == 0 { 1 } else if d == 255 { 254 } else { d };
        Ipv4Addr::new(169, 254, c, d)
    }

    pub fn shutdown(&self) {
        let _ = self.shutdown_tx.send(());
    }
}

/// Handle incoming ARP packets for conflict detection
pub async fn handle_arp_packet(
    state: Arc<DaemonState>,
    iface_name: String,
    arp: &ArpPacket<'_>,
) -> Result<(), Box<dyn std::error::Error>> {
    let sender_ip = arp.get_sender_proto_addr();
    let target_ip = arp.get_target_proto_addr();
    let operation = arp.get_operation();
    
    if let Some(ipv4ll_state) = state.ipv4ll_states.read().await.get(&iface_name).cloned() {
        // Check for conflict
        if sender_ip == ipv4ll_state.ip && operation == ArpOperations::Request {
            // Someone else is probing for our address - conflict!
            if ipv4ll_state.probing {
                // During probing, we lose
                let sender = state.event_tx.clone();
                let _ = sender.send(StateEvent::Ipv4llConflict(iface_name.clone(), sender_ip));
            } else if ipv4ll_state.announced {
                // We already announced, defend our address
                // Send gratuitous ARP
                debug!("Defending IPv4LL address {} on {}", sender_ip, iface_name);
            }
        }
        
        // Check for duplicate address announcement
        if target_ip == ipv4ll_state.ip && operation == ArpOperations::Reply {
            if ipv4ll_state.probing {
                // Conflict during probing
                let sender = state.event_tx.clone();
                let _ = sender.send(StateEvent::Ipv4llConflict(iface_name.clone(), sender_ip));
            }
        }
    }
    
    Ok(())
}