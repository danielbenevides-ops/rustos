#[cfg(target_os = "linux")]
mod linux_ndp {
    use crate::interface::InterfaceManager;
    use crate::state::DaemonState;
    use pnet::packet::icmpv6::{Icmpv6Code, Icmpv6Type, Icmpv6Packet, MutableIcmpv6Packet};
    use pnet::packet::icmpv6::ndp::{
        NeighborAdvert, NeighborSolicit, RouterAdvert, RouterSolicit,
        NdpOption, NdpOptionCode, PrefixInformation, RouteInformation,
    };
    use pnet::packet::ipv6::Ipv6Packet;
    use pnet::packet::Packet;
    use pnet::packet::ethernet::{EtherTypes, MutableEthernetPacket};
    use std::net::{Ipv6Addr, SocketAddr};
    use std::sync::Arc;
    use std::time::Duration;
    use tokio::sync::mpsc;
    use tokio::time::interval;
    use tracing::{debug, info, warn};

    pub struct NdpClient {
        state: Arc<DaemonState>,
        iface_name: String,
        iface_mgr: Arc<InterfaceManager>,
        shutdown_tx: mpsc::UnboundedSender<()>,
        shutdown_rx: mpsc::UnboundedReceiver<()>,
        router_solicit_interval: Duration,
        max_router_solicits: u8,
        router_solicits_sent: u8,
    }

    impl NdpClient {
        pub async fn new(state: Arc<DaemonState>, iface_name: String) -> Result<Self, Box<dyn std::error::Error>> {
            let iface_mgr = state.iface_mgr().await;
            let (shutdown_tx, shutdown_rx) = mpsc::unbounded_channel();
            
            Ok(Self {
                state,
                iface_name,
                iface_mgr,
                shutdown_tx,
                shutdown_rx,
                router_solicit_interval: Duration::from_secs(4),
                max_router_solicits: 3,
                router_solicits_sent: 0,
            })
        }

        pub async fn run(&mut self) -> Result<(), Box<dyn std::error::Error>> {
            info!("Starting NDP client on {}", self.iface_name);
            
            // Send initial router solicitations
            self.send_router_solicit().await?;
            
            // Main loop
            let mut rs_interval = interval(self.router_solicit_interval);
            let mut ra_check_interval = interval(Duration::from_secs(1));
            
            loop {
                tokio::select! {
                    _ = self.shutdown_rx.recv() => {
                        info!("NDP client shutdown requested for {}", self.iface_name);
                        break;
                    }
                    _ = rs_interval.tick() => {
                        if self.router_solicits_sent < self.max_router_solicits {
                            if let Err(e) = self.send_router_solicit().await {
                                warn!("Failed to send router solicitation: {}", e);
                            }
                        } else {
                            rs_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
                        }
                    }
                    _ = ra_check_interval.tick() => {
                        // Check for router advertisements
                        self.check_router_advertisements().await;
                    }
                }
            }
            
            Ok(())
        }

        async fn send_router_solicit(&self) -> Result<(), Box<dyn std::error::Error>> {
            let iface = self.iface_mgr.get_interface(&self.iface_name).await.unwrap();
            
            // Build Router Solicitation (ICMPv6 type 133)
            let mut buf = vec![0u8; 8 + 8]; // ICMPv6 header + NDP options
            {
                let mut rs = MutableIcmpv6Packet::new(&mut buf).unwrap();
                rs.set_icmpv6_type(Icmpv6Type::RouterSolicitation);
                rs.set_icmpv6_code(Icmpv6Code(0));
                rs.set_checksum(0);
                
                // Add source link-layer address option
                let mut opt_data = vec![0u8; 8];
                opt_data[0] = NdpOptionCode::SourceLinkLayerAddress as u8;
                opt_data[1] = 1; // Length in units of 8 bytes
                opt_data[2..8].copy_from_slice(&iface.mac);
                
                // Calculate checksum
                let pseudo_header = self.build_ipv6_pseudo_header(&iface.mac, 8 + opt_data.len() as u16);
                let checksum = self.compute_checksum(&pseudo_header, &buf[..8], &opt_data);
                rs.set_checksum(checksum);
            }
            
            // Send via raw socket or interface manager
            self.send_icmpv6_packet(&buf).await?;
            
            self.router_solicits_sent += 1;
            debug!("Sent router solicitation {} on {}", self.router_solicits_sent, self.iface_name);
            
            // Exponential backoff
            self.router_solicit_interval = Duration::from_secs(4 * (1 << self.router_solicits_sent.min(4)));
            
            Ok(())
        }

        async fn send_icmpv6_packet(&self, payload: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
            // In a real implementation, this would use a raw IPv6 socket
            // For now, we'll use the interface manager's sender
            let mut senders = self.iface_mgr.dhcpv6_senders.lock().await;
            if let Some(sender) = senders.get_mut(&self.iface_name) {
                // Build Ethernet + IPv6 + ICMPv6
                let iface = self.iface_mgr.get_interface(&self.iface_name).await.unwrap();
                
                let mut packet = vec![0u8; 14 + 40 + payload.len()];
                {
                    // Ethernet header
                    let mut eth = MutableEthernetPacket::new(&mut packet[..14]).unwrap();
                    eth.set_destination(pnet::packet::ethernet::MacAddr::new(0x33, 0x33, 0, 0, 0, 1)); // All routers multicast
                    eth.set_source(pnet::packet::ethernet::MacAddr::new(
                        iface.mac[0], iface.mac[1], iface.mac[2],
                        iface.mac[3], iface.mac[4], iface.mac[5]
                    ));
                    eth.set_ethertype(EtherTypes::Ipv6);
                }
                
                // IPv6 header (simplified)
                let ipv6_start = 14;
                let ipv6_end = ipv6_start + 40;
                packet[ipv6_start] = 0x60; // Version 6, Traffic class 0, Flow label 0
                packet[ipv6_start + 1] = 0;
                packet[ipv6_start + 2] = 0;
                packet[ipv6_start + 3] = 0;
                // Payload length
                let payload_len = payload.len() as u16;
                packet[ipv6_start + 4] = (payload_len >> 8) as u8;
                packet[ipv6_start + 5] = (payload_len & 0xff) as u8;
                packet[ipv6_start + 6] = 58; // Next header: ICMPv6
                packet[ipv6_start + 7] = 255; // Hop limit
                
                // Source address (link-local)
                // Destination address (all routers multicast: ff02::2)
                // ... simplified
                
                // ICMPv6 payload
                packet[ipv6_end..].copy_from_slice(payload);
                
                sender.send_to(&packet, None).map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;
            }
            Ok(())
        }

        fn build_ipv6_pseudo_header(&self, src_mac: &[u8; 6], payload_len: u16) -> Vec<u8> {
            // Simplified pseudo header for checksum calculation
            let mut buf = vec![0u8; 40];
            // Source address (link-local from MAC)
            // fe80::/64 + MAC-based IID
            buf[0] = 0xfe;
            buf[1] = 0x80;
            // ... rest zeros for link-local prefix
            // IID from MAC (EUI-64)
            buf[8] = src_mac[0] ^ 0x02;
            buf[9] = src_mac[1];
            buf[10] = src_mac[2];
            buf[11] = 0xff;
            buf[12] = 0xfe;
            buf[13] = src_mac[3];
            buf[14] = src_mac[4];
            buf[15] = src_mac[5];
            
            // Destination (all routers: ff02::2)
            buf[16] = 0xff;
            buf[17] = 0x02;
            buf[23] = 2;
            
            // Payload length
            buf[38] = (payload_len >> 8) as u8;
            buf[39] = (payload_len & 0xff) as u8;
            buf[39] = 58; // Next header
            
            buf
        }

        fn compute_checksum(&self, pseudo: &[u8], icmp_hdr: &[u8], icmp_payload: &[u8]) -> u16 {
            let mut sum = 0u32;
            
            // Pseudo header
            for chunk in pseudo.chunks_exact(2) {
                sum += u16::from_be_bytes([chunk[0], chunk[1]]) as u32;
            }
            
            // ICMPv6 header
            for chunk in icmp_hdr.chunks_exact(2) {
                sum += u16::from_be_bytes([chunk[0], chunk[1]]) as u32;
            }
            
            // ICMPv6 payload
            for chunk in icmp_payload.chunks_exact(2) {
                sum += u16::from_be_bytes([chunk[0], chunk[1]]) as u32;
            }
            
            // Handle odd byte
            if icmp_payload.len() % 2 == 1 {
                sum += (icmp_payload.last().copied().unwrap_or(0) as u32) << 8;
            }
            
            // Fold carry
            while (sum >> 16) != 0 {
                sum = (sum & 0xffff) + (sum >> 16);
            }
            
            !sum as u16
        }

        async fn check_router_advertisements(&self) {
            // In a real implementation, this would receive and parse RA packets
            // For now, just a placeholder
        }

        pub async fn handle_router_advert(&self, ra: &RouterAdvert) -> Result<(), Box<dyn std::error::Error>> {
            // Parse router advertisement
            let router_lifetime = ra.get_router_lifetime();
            let reachable_time = ra.get_reachable_time();
            let retrans_timer = ra.get_retrans_timer();
            
            debug!("Router Advert on {}: lifetime={}, reachable={}, retrans={}", 
                self.iface_name, router_lifetime, reachable_time, retrans_timer);
            
            // Parse options
            let options = ra.get_options();
            for opt in options {
                match opt.get_code() {
                    NdpOptionCode::PrefixInformation => {
                        if let Some(prefix_info) = PrefixInformation::new(opt.packet()) {
                            self.handle_prefix_information(&prefix_info).await?;
                        }
                    }
                    NdpOptionCode::RouteInformation => {
                        if let Some(route_info) = RouteInformation::new(opt.packet()) {
                            self.handle_route_information(&route_info).await?;
                        }
                    }
                    NdpOptionCode::SourceLinkLayerAddress => {
                        // Router's MAC address
                    }
                    NdpOptionCode::Mtu => {
                        // MTU option
                    }
                    _ => {}
                }
            }
            
            // Stop sending router solicitations if we got a valid RA
            if router_lifetime > 0 {
                self.router_solicits_sent = self.max_router_solicits;
            }
            
            Ok(())
        }

        async fn handle_prefix_information(&self, prefix_info: &PrefixInformation) -> Result<(), Box<dyn std::error::Error>> {
            let prefix = prefix_info.get_prefix();
            let prefix_len = prefix_info.get_prefix_length();
            let on_link = prefix_info.get_on_link_flag();
            let autonomous = prefix_info.get_autonomous_flag();
            let valid_lifetime = prefix_info.get_valid_lifetime();
            let preferred_lifetime = prefix_info.get_preferred_lifetime();
            
            debug!("Prefix info: {}/{}, on_link={}, auto={}, valid={}, preferred={}", 
                prefix, prefix_len, on_link, autonomous, valid_lifetime, preferred_lifetime);
            
            if autonomous && valid_lifetime > 0 {
                // Generate address using SLAAC
                let iface = self.iface_mgr.get_interface(&self.iface_name).await.unwrap();
                let addr = self.generate_slaac_address(prefix, prefix_len, &iface.mac);
                
                // Add address to interface
                let net = ipnet::Ipv6Net::new(addr, prefix_len)?;
                self.iface_mgr.add_ipv6_address(&self.iface_name, net).await?;
                
                info!("Added SLAAC address {} on {}", addr, self.iface_name);
            }
            
            Ok(())
        }

        async fn handle_route_information(&self, route_info: &RouteInformation) -> Result<(), Box<dyn std::error::Error>> {
            let prefix = route_info.get_prefix();
            let prefix_len = route_info.get_prefix_length();
            let route_lifetime = route_info.get_route_lifetime();
            let preference = route_info.get_preference();
            
            debug!("Route info: {}/{}, lifetime={}, pref={}", 
                prefix, prefix_len, route_lifetime, preference);
            
            // Add route if valid
            if route_lifetime > 0 && prefix != Ipv6Addr::UNSPECIFIED {
                // Add default route or specific route
            }
            
            Ok(())
        }

        fn generate_slaac_address(&self, prefix: Ipv6Addr, prefix_len: u8, mac: &[u8; 6]) -> Ipv6Addr {
            // RFC 4291: EUI-64 based IID
            let mut addr = prefix;
            let mut octets = addr.octets();
            
            // Clear host bits
            let host_bits = 128 - prefix_len;
            if host_bits >= 64 {
                // IID is in lower 64 bits
                octets[8] = mac[0] ^ 0x02;
                octets[9] = mac[1];
                octets[10] = mac[2];
                octets[11] = 0xff;
                octets[12] = 0xfe;
                octets[13] = mac[3];
                octets[14] = mac[4];
                octets[15] = mac[5];
            }
            
            Ipv6Addr::from(octets)
        }

        pub async fn send_neighbor_solicit(&self, target: Ipv6Addr) -> Result<(), Box<dyn std::error::Error>> {
            let iface = self.iface_mgr.get_interface(&self.iface_name).await.unwrap();
            
            // Build Neighbor Solicitation (ICMPv6 type 135)
            let mut buf = vec![0u8; 24 + 8]; // NS header + options
            {
                let mut ns = MutableIcmpv6Packet::new(&mut buf).unwrap();
                ns.set_icmpv6_type(Icmpv6Type::NeighborSolicitation);
                ns.set_icmpv6_code(Icmpv6Code(0));
                ns.set_checksum(0);
                
                // Target address
                let target_bytes = target.octets();
                buf[8..24].copy_from_slice(&target_bytes);
                
                // Source link-layer address option
                let mut opt_data = vec![0u8; 8];
                opt_data[0] = NdpOptionCode::SourceLinkLayerAddress as u8;
                opt_data[1] = 1;
                opt_data[2..8].copy_from_slice(&iface.mac);
                
                // Calculate checksum
                // ... simplified
            }
            
            self.send_icmpv6_packet(&buf).await?;
            Ok(())
        }

        pub async fn send_neighbor_advert(&self, target: Ipv6Addr, solicited: bool, override_flag: bool) -> Result<(), Box<dyn std::error::Error>> {
            let iface = self.iface_mgr.get_interface(&self.iface_name).await.unwrap();
            
            // Build Neighbor Advertisement (ICMPv6 type 136)
            let mut buf = vec![0u8; 24 + 8];
            {
                let mut na = MutableIcmpv6Packet::new(&mut buf).unwrap();
                na.set_icmpv6_type(Icmpv6Type::NeighborAdvertisement);
                na.set_icmpv6_code(Icmpv6Code(0));
                na.set_checksum(0);
                
                // Flags: R (router), S (solicited), O (override)
                let mut flags = 0u8;
                if solicited { flags |= 0x40; } // S flag
                if override_flag { flags |= 0x20; } // O flag
                buf[8] = flags;
                
                // Target address
                let target_bytes = target.octets();
                buf[9..25].copy_from_slice(&target_bytes);
                
                // Target link-layer address option
                let mut opt_data = vec![0u8; 8];
                opt_data[0] = NdpOptionCode::TargetLinkLayerAddress as u8;
                opt_data[1] = 1;
                opt_data[2..8].copy_from_slice(&iface.mac);
                
                // Calculate checksum
            }
            
            self.send_icmpv6_packet(&buf).await?;
            Ok(())
        }

        pub fn shutdown(&self) {
            let _ = self.shutdown_tx.send(());
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod stub_ndp {
    use crate::state::DaemonState;
    use crate::interface::InterfaceManager;
    use std::sync::Arc;
    use std::net::Ipv6Addr;
    use std::time::Duration;
    use tokio::sync::mpsc;
    use tracing::{info, warn};

    pub struct NdpClient {
        state: Arc<DaemonState>,
        iface_name: String,
        iface_mgr: Arc<InterfaceManager>,
        shutdown_tx: mpsc::UnboundedSender<()>,
        shutdown_rx: mpsc::UnboundedReceiver<()>,
    }

    impl NdpClient {
        pub async fn new(state: Arc<DaemonState>, iface_name: String) -> Result<Self, Box<dyn std::error::Error>> {
            let iface_mgr = state.iface_mgr().await;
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
            info!("NDP client stub started on {} (not implemented on this platform)", self.iface_name);
            // Just wait for shutdown
            self.shutdown_rx.recv().await;
            Ok(())
        }

        pub fn shutdown(&self) {
            let _ = self.shutdown_tx.send(());
        }
    }
}

#[cfg(target_os = "linux")]
pub use linux_ndp::NdpClient;

#[cfg(not(target_os = "linux"))]
pub use stub_ndp::NdpClient;