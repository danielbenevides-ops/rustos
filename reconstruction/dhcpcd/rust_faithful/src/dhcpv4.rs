use crate::interface::{InterfaceManager, InterfaceError};
use crate::packet::{Dhcpv4Packet, Dhcpv4MessageType};
use crate::state::{DaemonState, StateEvent};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::time::interval;
use tracing::{debug, error, info, warn};

pub struct Dhcpv4Client {
    state: Arc<DaemonState>,
    iface_name: String,
    iface_mgr: Arc<InterfaceManager>,
    shutdown_tx: mpsc::UnboundedSender<()>,
    shutdown_rx: mpsc::UnboundedReceiver<()>,
}

impl Dhcpv4Client {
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
        info!("Starting DHCPv4 client on {}", self.iface_name);
        
        // Start DHCP process
        self.start_dhcp().await?;
        
        // Main loop
        let mut recv_interval = interval(Duration::from_millis(100));
        let mut state_check_interval = interval(Duration::from_secs(1));
        
        loop {
            tokio::select! {
                _ = self.shutdown_rx.recv() => {
                    info!("DHCPv4 client shutdown requested for {}", self.iface_name);
                    break;
                }
                _ = recv_interval.tick() => {
                    if let Err(e) = self.receive_packets().await {
                        // Check if it's a WouldBlock or TimedOut error
                        if let InterfaceError::Config(s) = &e {
                            if s.contains("WouldBlock") || s.contains("TimedOut") {
                                // Ignore these
                            } else {
                                error!("Error receiving DHCPv4 packets: {}", e);
                            }
                        } else {
                            error!("Error receiving DHCPv4 packets: {}", e);
                        }
                    }
                }
                _ = state_check_interval.tick() => {
                    self.check_state().await;
                }
            }
        }
        
        Ok(())
    }

    async fn start_dhcp(&self) -> Result<(), Box<dyn std::error::Error>> {
        let sender = self.state.sender();
        let _ = sender.send(StateEvent::InterfaceUp(self.iface_name.clone()));
        Ok(())
    }

    async fn receive_packets(&self) -> Result<(), InterfaceError> {
        loop {
            match self.iface_mgr.receive_dhcpv4(&self.iface_name).await {
                Ok(Some(packet)) => {
                    let sender = self.state.sender();
                    let _ = sender.send(StateEvent::Dhcpv4Packet(self.iface_name.clone(), packet));
                }
                Ok(None) => break, // No more packets
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    async fn check_state(&self) {
        let state = self.state.get_dhcpv4_state(&self.iface_name).await;
        match state {
            crate::state::Dhcpv4State::Selecting => {
                // Check for timeout
                self.handle_selecting_timeout().await;
            }
            crate::state::Dhcpv4State::Requesting => {
                self.handle_requesting_timeout().await;
            }
            crate::state::Dhcpv4State::Bound => {
                // Check lease expiration
                self.check_lease_expiration().await;
            }
            crate::state::Dhcpv4State::Renewing => {
                self.handle_renewing_timeout().await;
            }
            crate::state::Dhcpv4State::Rebinding => {
                self.handle_rebinding_timeout().await;
            }
            _ => {}
        }
    }

    async fn handle_selecting_timeout(&self) {
        // In a real implementation, track when DISCOVER was sent and retry
        // For now, just log
        debug!("DHCPv4 selecting on {}", self.iface_name);
    }

    async fn handle_requesting_timeout(&self) {
        debug!("DHCPv4 requesting on {}", self.iface_name);
    }

    async fn check_lease_expiration(&self) {
        if let Some(lease) = self.state.get_dhcpv4_lease(&self.iface_name).await {
            let elapsed = lease.acquired.elapsed().as_secs();
            if elapsed >= lease.lease_time as u64 {
                let sender = self.state.sender();
                let _ = sender.send(StateEvent::LeaseExpired(self.iface_name.clone()));
            } else if elapsed >= lease.renewal_time as u64 {
                let sender = self.state.sender();
                let _ = sender.send(StateEvent::LeaseRenew(self.iface_name.clone()));
            } else if elapsed >= lease.rebind_time as u64 {
                let sender = self.state.sender();
                let _ = sender.send(StateEvent::LeaseRebind(self.iface_name.clone()));
            }
        }
    }

    async fn handle_renewing_timeout(&self) {
        // Retry renewal
        debug!("DHCPv4 renewing timeout on {}", self.iface_name);
    }

    async fn handle_rebinding_timeout(&self) {
        // Retry rebind
        debug!("DHCPv4 rebinding timeout on {}", self.iface_name);
    }

    pub fn shutdown(&self) {
        let _ = self.shutdown_tx.send(());
    }
}

/// DHCPv4 client builder for testing
#[cfg(test)]
pub mod test {
    use super::*;
    
    pub fn create_test_packet(msg_type: Dhcpv4MessageType, xid: u32, yiaddr: std::net::Ipv4Addr) -> Dhcpv4Packet {
        let mut packet = Dhcpv4Packet::new_request([0, 0, 0, 0, 0, 0], xid);
        packet.set_message_type(msg_type);
        packet.yiaddr = yiaddr;
        packet.magic_cookie = Dhcpv4Packet::MAGIC_COOKIE;
        packet
    }
}