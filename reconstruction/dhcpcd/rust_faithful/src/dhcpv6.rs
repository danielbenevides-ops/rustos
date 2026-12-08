use crate::interface::{InterfaceManager, InterfaceError};
use crate::packet::{Dhcpv6Packet, Dhcpv6MessageType};
use crate::state::{DaemonState, StateEvent};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::time::interval;
use tracing::{debug, error, info};

pub struct Dhcpv6Client {
    state: Arc<DaemonState>,
    iface_name: String,
    iface_mgr: Arc<InterfaceManager>,
    shutdown_tx: mpsc::UnboundedSender<()>,
    shutdown_rx: mpsc::UnboundedReceiver<()>,
}

impl Dhcpv6Client {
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
        info!("Starting DHCPv6 client on {}", self.iface_name);
        
        // Start DHCPv6 process
        self.start_dhcpv6().await?;
        
        // Main loop
        let mut recv_interval = interval(Duration::from_millis(100));
        let mut state_check_interval = interval(Duration::from_secs(1));
        
        loop {
            tokio::select! {
                _ = self.shutdown_rx.recv() => {
                    info!("DHCPv6 client shutdown requested for {}", self.iface_name);
                    break;
                }
                _ = recv_interval.tick() => {
                    if let Err(e) = self.receive_packets().await {
                        // Check if it's a WouldBlock or TimedOut error
                        if let InterfaceError::Config(s) = &e {
                            if s.contains("WouldBlock") || s.contains("TimedOut") {
                                // Ignore these
                            } else {
                                error!("Error receiving DHCPv6 packets: {}", e);
                            }
                        } else {
                            error!("Error receiving DHCPv6 packets: {}", e);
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

    async fn start_dhcpv6(&self) -> Result<(), Box<dyn std::error::Error>> {
        let sender = self.state.sender();
        let _ = sender.send(StateEvent::InterfaceUp(self.iface_name.clone()));
        Ok(())
    }

    async fn receive_packets(&self) -> Result<(), InterfaceError> {
        loop {
            match self.iface_mgr.receive_dhcpv6(&self.iface_name).await {
                Ok(Some(packet)) => {
                    let sender = self.state.sender();
                    let _ = sender.send(StateEvent::Dhcpv6Packet(self.iface_name.clone(), packet));
                }
                Ok(None) => break,
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    async fn check_state(&self) {
        let state = self.state.get_dhcpv6_state(&self.iface_name).await;
        match state {
            crate::state::Dhcpv6State::Solicit => {
                self.handle_solicit_timeout().await;
            }
            crate::state::Dhcpv6State::Request => {
                self.handle_request_timeout().await;
            }
            crate::state::Dhcpv6State::Bound => {
                self.check_lease_expiration().await;
            }
            crate::state::Dhcpv6State::Renew => {
                self.handle_renew_timeout().await;
            }
            crate::state::Dhcpv6State::Rebind => {
                self.handle_rebind_timeout().await;
            }
            _ => {}
        }
    }

    async fn handle_solicit_timeout(&self) {
        // Retry SOLICIT with exponential backoff
        debug!("DHCPv6 solicit timeout on {}", self.iface_name);
    }

    async fn handle_request_timeout(&self) {
        debug!("DHCPv6 request timeout on {}", self.iface_name);
    }

    async fn check_lease_expiration(&self) {
        if let Some(lease) = self.state.get_dhcpv6_lease(&self.iface_name).await {
            let elapsed = lease.acquired.elapsed().as_secs();
            if elapsed >= lease.valid_lifetime as u64 {
                let sender = self.state.sender();
                let _ = sender.send(StateEvent::LeaseExpired(self.iface_name.clone()));
            } else if elapsed >= lease.preferred_lifetime as u64 {
                let sender = self.state.sender();
                let _ = sender.send(StateEvent::LeaseRenew(self.iface_name.clone()));
            }
        }
    }

    async fn handle_renew_timeout(&self) {
        debug!("DHCPv6 renew timeout on {}", self.iface_name);
    }

    async fn handle_rebind_timeout(&self) {
        debug!("DHCPv6 rebind timeout on {}", self.iface_name);
    }

    pub fn shutdown(&self) {
        let _ = self.shutdown_tx.send(());
    }
}