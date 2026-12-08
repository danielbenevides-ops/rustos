//! WireGuard device management

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use ipnet::IpNet;
use crate::{Error, Result};
use crate::key::{PrivateKey, PublicKey, KeyPair};
use crate::peer::{Peer, PeerConfig, PeerState, PeerManager};
use crate::noise::HandshakeMessage;
use crate::transport::{TransportManager, TransportPacket};

/// Device state
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeviceState {
    Down,
    Up,
    Degraded,
}

/// WireGuard device configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceConfig {
    pub name: String,
    pub private_key: PrivateKey,
    pub listen_port: Option<u16>,
    pub fwmark: Option<u32>,
    pub peers: Vec<PeerConfig>,
    pub mtu: Option<u16>,
}

impl DeviceConfig {
    pub fn new(name: String, private_key: PrivateKey) -> Self {
        Self {
            name,
            private_key,
            listen_port: None,
            fwmark: None,
            peers: Vec::new(),
            mtu: Some(1420),
        }
    }

    pub fn with_listen_port(mut self, port: u16) -> Self {
        self.listen_port = Some(port);
        self
    }

    pub fn with_fwmark(mut self, fwmark: u32) -> Self {
        self.fwmark = Some(fwmark);
        self
    }

    pub fn add_peer(mut self, peer: PeerConfig) -> Self {
        self.peers.push(peer);
        self
    }

    pub fn with_mtu(mut self, mtu: u16) -> Self {
        self.mtu = Some(mtu);
        self
    }
}

/// WireGuard device
pub struct WireGuardDevice {
    config: DeviceConfig,
    state: Arc<RwLock<DeviceState>>,
    peer_manager: PeerManager,
    transport: TransportManager,
    key_pair: KeyPair,
    socket: Option<tokio::net::UdpSocket>,
    local_endpoint: Option<SocketAddr>,
    rx_bytes: Arc<RwLock<u64>>,
    tx_bytes: Arc<RwLock<u64>>,
    last_handshake: Arc<RwLock<Option<Instant>>>,
}

impl WireGuardDevice {
    /// Create a new WireGuard device
    pub fn new(config: DeviceConfig) -> Result<Self> {
        let key_pair = KeyPair::from_private(config.private_key.clone());
        let peer_manager = PeerManager::new();

        // Add configured peers
        for peer_config in &config.peers {
            let peer = Peer::new(peer_config.clone());
            peer_manager.add_peer(peer)?;
        }

        let transport = TransportManager::new(key_pair.public);

        Ok(Self {
            config,
            state: Arc::new(RwLock::new(DeviceState::Down)),
            peer_manager,
            transport,
            key_pair,
            socket: None,
            local_endpoint: None,
            rx_bytes: Arc::new(RwLock::new(0)),
            tx_bytes: Arc::new(RwLock::new(0)),
            last_handshake: Arc::new(RwLock::new(None)),
        })
    }

    /// Get device name
    pub fn name(&self) -> &str {
        &self.config.name
    }

    /// Get device state
    pub fn state(&self) -> DeviceState {
        *self.state.read().unwrap()
    }

    /// Get public key
    pub fn public_key(&self) -> PublicKey {
        self.key_pair.public
    }

    /// Get private key
    pub fn private_key(&self) -> PrivateKey {
        self.key_pair.private.clone()
    }

    /// Get listen port
    pub fn listen_port(&self) -> Option<u16> {
        self.config.listen_port
    }

    /// Get fwmark
    pub fn fwmark(&self) -> Option<u32> {
        self.config.fwmark
    }

    /// Get MTU
    pub fn mtu(&self) -> u16 {
        self.config.mtu.unwrap_or(1420)
    }

    /// Start the device (bind UDP socket)
    pub async fn start(&mut self) -> Result<()> {
        if *self.state.read().unwrap() == DeviceState::Up {
            return Ok(());
        }

        let port = self.config.listen_port.unwrap_or(51820);
        let socket = tokio::net::UdpSocket::bind(format!("0.0.0.0:{}", port)).await?;

        // Set socket options
        if let Some(fwmark) = self.config.fwmark {
            #[cfg(target_os = "linux")]
            {
                use std::os::unix::io::AsRawFd;
                use nix::sys::socket::setsockopt;
                use nix::sys::socket::sockopt::Mark;
                setsockopt(socket.as_raw_fd(), Mark, fwmark)?;
            }
        }

        self.socket = Some(socket);
        *self.state.write().unwrap() = DeviceState::Up;
        
        log::info!("WireGuard device {} started on port {}", self.config.name, port);
        Ok(())
    }

    /// Stop the device
    pub async fn stop(&mut self) -> Result<()> {
        self.socket = None;
        *self.state.write().unwrap() = DeviceState::Down;
        log::info!("WireGuard device {} stopped", self.config.name);
        Ok(())
    }

    /// Add a peer dynamically
    pub fn add_peer(&self, config: PeerConfig) -> Result<()> {
        let peer = Peer::new(config);
        self.peer_manager.add_peer(peer)
    }

    /// Remove a peer
    pub fn remove_peer(&self, public_key: &PublicKey) -> Result<()> {
        self.peer_manager.remove_peer(public_key)
    }

    /// Get a peer
    pub fn get_peer(&self, public_key: &PublicKey) -> Option<Peer> {
        self.peer_manager.get_peer(public_key)
    }

    /// Get all peers
    pub fn get_all_peers(&self) -> Vec<Peer> {
        self.peer_manager.get_all_peers()
    }

    /// Get connected peers
    pub fn get_connected_peers(&self) -> Vec<Peer> {
        self.peer_manager.get_connected_peers()
    }

    /// Process incoming packet
    pub async fn process_packet(&self, data: &[u8], src: SocketAddr) -> Result<()> {
        if data.is_empty() {
            return Ok(());
        }

        let msg_type = data[0];

        match msg_type {
            1 => {
                // Handshake initiation
                let msg = crate::noise::parse_handshake_message(data)?;
                self.handle_handshake_initiation(msg, src).await?;
            }
            2 => {
                // Handshake response
                let msg = crate::noise::parse_handshake_message(data)?;
                self.handle_handshake_response(msg, src).await?;
            }
            4 => {
                // Transport data
                self.handle_transport_data(data, src).await?;
            }
            _ => {
                log::warn!("Unknown WireGuard message type: {}", msg_type);
            }
        }

        Ok(())
    }

    async fn handle_handshake_initiation(&self, msg: HandshakeMessage, src: SocketAddr) -> Result<()> {
        // Find peer by sender index or ephemeral key
        let peer = if let Some(peer) = self.peer_manager.get_peer_by_sender_index(msg.sender_index) {
            peer
        } else if let Some(ephemeral) = msg.ephemeral() {
            // Find peer by static public key (would need to track)
            // For now, assume we can find it
            self.peer_manager.get_all_peers().into_iter().find(|p| {
                // In real implementation, would match based on static key
                true
            }).ok_or(Error::PeerNotFound("Unknown peer".into()))?
        } else {
            return Err(Error::PeerNotFound("No peer for handshake".into()));
        };

        // Update endpoint
        peer.update_endpoint(src);

        // Process handshake
        let response = peer.process_handshake_message_1(&msg)?;

        // Register sender index for future packets
        self.peer_manager.register_sender_index(peer.public_key(), response.sender_index);

        // Send response
        let response_bytes = response.to_bytes()?;
        if let Some(socket) = &self.socket {
            socket.send_to(&response_bytes, src).await?;
            *self.tx_bytes.write().unwrap() += response_bytes.len() as u64;
        }

        Ok(())
    }

    async fn handle_handshake_response(&self, msg: HandshakeMessage, src: SocketAddr) -> Result<()> {
        // Find peer by sender index
        let peer = self.peer_manager.get_peer_by_sender_index(msg.sender_index)
            .ok_or(Error::PeerNotFound("No peer for handshake response".into()))?;

        peer.process_handshake_message_2(&msg)?;
        *self.last_handshake.write().unwrap() = Some(Instant::now());

        // Register sender index
        self.peer_manager.register_sender_index(peer.public_key(), msg.sender_index);

        Ok(())
    }

    async fn handle_transport_data(&self, data: &[u8], src: SocketAddr) -> Result<()> {
        // Parse transport packet
        let packet = TransportPacket::parse(data)?;
        
        // Find peer by receiver index (our sender index)
        let peer = self.peer_manager.get_peer_by_sender_index(packet.receiver_index)
            .ok_or(Error::PeerNotFound("No peer for transport packet".into()))?;

        // Decrypt
        let plaintext = peer.decrypt_packet(packet.sender_index, &packet.ciphertext)?;

        // Process decrypted payload (would route to network stack)
        log::debug!("Received {} bytes from peer {}", plaintext.len(), peer.public_key());

        *self.rx_bytes.write().unwrap() += plaintext.len() as u64;

        Ok(())
    }

    /// Send packet to peer
    pub async fn send_packet(&self, peer_public: &PublicKey, payload: &[u8]) -> Result<()> {
        let peer = self.peer_manager.get_peer(peer_public)
            .ok_or(Error::PeerNotFound(peer_public.to_string()))?;

        let endpoint = peer.endpoint()
            .ok_or(Error::Config("Peer endpoint not known".into()))?;

        // Encrypt
        let ciphertext = peer.encrypt_packet(payload)?;

        // Create transport packet
        let packet = TransportPacket::new(peer.public_key(), ciphertext);

        // Send
        if let Some(socket) = &self.socket {
            let bytes = packet.to_bytes();
            socket.send_to(&bytes, endpoint).await?;
            *self.tx_bytes.write().unwrap() += bytes.len() as u64;
            peer.add_tx_bytes(bytes.len() as u64);
        }

        Ok(())
    }

    /// Send keepalive to all peers that need it
    pub async fn send_keepalives(&self) -> Result<()> {
        for peer in self.peer_manager.get_connected_peers() {
            if peer.should_send_keepalive() {
                if let Ok(keepalive) = peer.create_keepalive() {
                    let packet = TransportPacket::new(peer.public_key(), keepalive);
                    if let Some(endpoint) = peer.endpoint() {
                        if let Some(socket) = &self.socket {
                            let _ = socket.send_to(&packet.to_bytes(), endpoint).await;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Cleanup expired peers
    pub fn cleanup_expired(&self) {
        let expired = self.peer_manager.cleanup_expired();
        for pk in expired {
            log::info!("Removed expired peer: {}", pk);
        }
    }

    /// Get statistics
    pub fn stats(&self) -> DeviceStats {
        DeviceStats {
            name: self.config.name.clone(),
            state: self.state(),
            public_key: self.public_key(),
            listen_port: self.listen_port(),
            rx_bytes: *self.rx_bytes.read().unwrap(),
            tx_bytes: *self.tx_bytes.read().unwrap(),
            peer_count: self.peer_manager.get_all_peers().len(),
            connected_peers: self.peer_manager.get_connected_peers().len(),
            last_handshake: *self.last_handshake.read().unwrap(),
        }
    }
}

/// Device statistics
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceStats {
    pub name: String,
    pub state: DeviceState,
    pub public_key: PublicKey,
    pub listen_port: Option<u16>,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub peer_count: usize,
    pub connected_peers: usize,
    pub last_handshake: Option<Instant>,
}

/// Device manager for multiple WireGuard interfaces
pub struct DeviceManager {
    devices: Arc<RwLock<HashMap<String, Arc<WireGuardDevice>>>>,
}

impl DeviceManager {
    pub fn new() -> Self {
        Self {
            devices: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn add_device(&self, device: Arc<WireGuardDevice>) -> Result<()> {
        let mut devices = self.devices.write().unwrap();
        if devices.contains_key(&device.name().to_string()) {
            return Err(Error::Config(format!("Device {} already exists", device.name())));
        }
        devices.insert(device.name().to_string(), device);
        Ok(())
    }

    pub fn remove_device(&self, name: &str) -> Result<()> {
        let mut devices = self.devices.write().unwrap();
        devices.remove(name).ok_or(Error::InterfaceNotFound(name.to_string()))?;
        Ok(())
    }

    pub fn get_device(&self, name: &str) -> Option<Arc<WireGuardDevice>> {
        let devices = self.devices.read().unwrap();
        devices.get(name).cloned()
    }

    pub fn get_all_devices(&self) -> Vec<Arc<WireGuardDevice>> {
        let devices = self.devices.read().unwrap();
        devices.values().cloned().collect()
    }
}

impl Default for DeviceManager {
    fn default() -> Self {
        Self::new()
    }
}