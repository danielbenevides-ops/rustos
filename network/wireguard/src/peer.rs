//! Peer management for WireGuard

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use ipnet::IpNet;
use crate::{Error, Result};
use crate::key::{PublicKey, PresharedKey, KeyPair};
use crate::noise::{HandshakeState, HandshakeMessage};
use crate::crypto::{ChaChaPoly, NonceCounter, blake2s};

/// Peer state
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PeerState {
    Unknown,
    Handshake,
    Connected,
    Expired,
    Disconnected,
}

/// Peer configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeerConfig {
    pub public_key: PublicKey,
    pub preshared_key: Option<PresharedKey>,
    pub endpoint: Option<SocketAddr>,
    pub allowed_ips: Vec<IpNet>,
    pub persistent_keepalive: Option<u16>,
    pub last_handshake: Option<Instant>,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
}

impl PeerConfig {
    pub fn new(public_key: PublicKey) -> Self {
        Self {
            public_key,
            preshared_key: None,
            endpoint: None,
            allowed_ips: Vec::new(),
            persistent_keepalive: None,
            last_handshake: None,
            rx_bytes: 0,
            tx_bytes: 0,
        }
    }

    pub fn with_preshared_key(mut self, key: PresharedKey) -> Self {
        self.preshared_key = Some(key);
        self
    }

    pub fn with_endpoint(mut self, endpoint: SocketAddr) -> Self {
        self.endpoint = Some(endpoint);
        self
    }

    pub fn with_allowed_ips(mut self, ips: Vec<IpNet>) -> Self {
        self.allowed_ips = ips;
        self
    }

    pub fn with_persistent_keepalive(mut self, interval: u16) -> Self {
        self.persistent_keepalive = Some(interval);
        self
    }
}

/// Peer internal state
pub struct Peer {
    config: PeerConfig,
    state: Arc<RwLock<PeerState>>,
    handshake: Arc<RwLock<Option<HandshakeState>>>,
    sending_counter: Arc<RwLock<NonceCounter>>,
    receiving_counters: Arc<RwLock<HashMap<u32, NonceCounter>>>, // keyed by sender index
    last_handshake: Arc<RwLock<Option<Instant>>>,
    rx_bytes: Arc<RwLock<u64>>,
    tx_bytes: Arc<RwLock<u64>>,
    staged_handshake: Arc<RwLock<Option<HandshakeState>>>,
}

impl Peer {
    pub fn new(config: PeerConfig) -> Self {
        Self {
            config,
            state: Arc::new(RwLock::new(PeerState::Unknown)),
            handshake: Arc::new(RwLock::new(None)),
            sending_counter: Arc::new(RwLock::new(NonceCounter::new())),
            receiving_counters: Arc::new(RwLock::new(HashMap::new())),
            last_handshake: Arc::new(RwLock::new(None)),
            rx_bytes: Arc::new(RwLock::new(0)),
            tx_bytes: Arc::new(RwLock::new(0)),
            staged_handshake: Arc::new(RwLock::new(None)),
        }
    }

    pub fn config(&self) -> &PeerConfig {
        &self.config
    }

    pub fn state(&self) -> PeerState {
        *self.state.read().unwrap()
    }

    pub fn set_state(&self, state: PeerState) {
        *self.state.write().unwrap() = state;
    }

    pub fn public_key(&self) -> PublicKey {
        self.config.public_key
    }

    pub fn endpoint(&self) -> Option<SocketAddr> {
        self.config.endpoint
    }

    pub fn set_endpoint(&mut self, endpoint: SocketAddr) {
        self.config.endpoint = Some(endpoint);
    }

    pub fn allowed_ips(&self) -> &[IpNet] {
        &self.config.allowed_ips
    }

    pub fn add_allowed_ip(&mut self, ip: IpNet) {
        if !self.config.allowed_ips.contains(&ip) {
            self.config.allowed_ips.push(ip);
        }
    }

    pub fn persistent_keepalive(&self) -> Option<u16> {
        self.config.persistent_keepalive
    }

    pub fn last_handshake(&self) -> Option<Instant> {
        *self.last_handshake.read().unwrap()
    }

    pub fn rx_bytes(&self) -> u64 {
        *self.rx_bytes.read().unwrap()
    }

    pub fn tx_bytes(&self) -> u64 {
        *self.tx_bytes.read().unwrap()
    }

    /// Initiate handshake as initiator
    pub fn initiate_handshake(&self, local_static: &crate::key::PrivateKey) -> Result<HandshakeMessage> {
        let handshake = HandshakeState::new_initiator(
            local_static.clone(),
            self.config.public_key,
            self.config.preshared_key.clone(),
        );

        let msg = handshake.write_message_1()?;
        
        // Store handshake state
        *self.handshake.write().unwrap() = Some(handshake);
        self.set_state(PeerState::Handshake);
        
        Ok(msg)
    }

    /// Initiate handshake as responder (called when receiving initiation)
    pub fn initiate_handshake_responder(&self, local_static: &crate::key::PrivateKey) -> Result<()> {
        let handshake = HandshakeState::new_responder(
            local_static.clone(),
            self.config.preshared_key.clone(),
        );
        
        *self.handshake.write().unwrap() = Some(handshake);
        self.set_state(PeerState::Handshake);
        
        Ok(())
    }

    /// Process handshake initiation (message 1)
    pub fn process_handshake_message_1(&self, msg: &HandshakeMessage) -> Result<HandshakeMessage> {
        let mut handshake = self.handshake.write().unwrap().take()
            .ok_or(Error::HandshakeFailed("No handshake state".into()))?;

        handshake.read_message_1(msg)?;
        
        // Generate response (message 2)
        let response = handshake.write_message_2()?;
        
        // Store updated handshake
        *self.handshake.write().unwrap() = Some(handshake);
        
        Ok(response)
    }

    /// Process handshake response (message 2)
    pub fn process_handshake_message_2(&self, msg: &HandshakeMessage) -> Result<()> {
        let mut handshake = self.handshake.write().unwrap().take()
            .ok_or(Error::HandshakeFailed("No handshake state".into()))?;

        handshake.read_message_2(msg)?;
        
        // Handshake complete
        *self.last_handshake.write().unwrap() = Some(Instant::now());
        *self.config.last_handshake = Some(Instant::now());
        self.set_state(PeerState::Connected);
        
        // Clear handshake state
        *self.handshake.write().unwrap() = None;
        
        Ok(())
    }

    /// Get sending counter for transport
    pub fn get_sending_counter(&self) -> u64 {
        let mut counter = self.sending_counter.write().unwrap();
        let current = counter.current();
        counter.next();
        current
    }

    /// Get or create receiving counter for sender index
    pub fn get_receiving_counter(&self, sender_index: u32) -> NonceCounter {
        let mut counters = self.receiving_counters.write().unwrap();
        counters.entry(sender_index).or_insert_with(NonceCounter::new)
    }

    /// Check if packet is a replay
    pub fn check_replay(&self, sender_index: u32, counter: u64) -> bool {
        let mut counters = self.receiving_counters.write().unwrap();
        if let Some(nc) = counters.get_mut(&sender_index) {
            if counter <= nc.current() {
                return true; // Replay
            }
            // Update counter
            nc.counter = counter;
        } else {
            let mut nc = NonceCounter::new();
            nc.counter = counter;
            counters.insert(sender_index, nc);
        }
        false
    }

    /// Encrypt transport packet
    pub fn encrypt_packet(&self, payload: &[u8]) -> Result<Vec<u8>> {
        let sending_key = {
            let handshake = self.handshake.read().unwrap();
            handshake.as_ref().and_then(|h| h.sending_key())
        }.ok_or(Error::HandshakeFailed("No sending key".into()))?;

        let mut cipher = ChaChaPoly::new(sending_key)?;
        let counter = self.get_sending_counter();
        let mut nonce = [0u8; 12];
        nonce[4..].copy_from_slice(&counter.to_le_bytes());
        
        cipher.encrypt(&nonce, payload, &[])
    }

    /// Decrypt transport packet
    pub fn decrypt_packet(&self, sender_index: u32, ciphertext: &[u8]) -> Result<Vec<u8>> {
        let receiving_key = {
            let handshake = self.handshake.read().unwrap();
            handshake.as_ref().and_then(|h| h.receiving_key())
        }.ok_or(Error::HandshakeFailed("No receiving key".into()))?;

        // Check replay
        let mut nonce = [0u8; 12];
        // Counter is in first 8 bytes after receiver index
        if ciphertext.len() < 12 {
            return Err(Error::InvalidPacket("Packet too short".into()));
        }
        let counter = u64::from_le_bytes(ciphertext[4..12].try_into().unwrap());
        
        if self.check_replay(sender_index, counter) {
            return Err(Error::ReplayAttack);
        }

        let mut cipher = ChaChaPoly::new(receiving_key)?;
        let payload = cipher.decrypt_counter(counter, &ciphertext[12..], &[])?;
        
        *self.rx_bytes.write().unwrap() += payload.len() as u64;
        
        Ok(payload)
    }

    /// Check if allowed IP matches
    pub fn is_allowed_ip(&self, ip: IpAddr) -> bool {
        self.config.allowed_ips.iter().any(|net| net.contains(ip))
    }

    /// Update endpoint from received packet
    pub fn update_endpoint(&mut self, endpoint: SocketAddr) {
        self.config.endpoint = Some(endpoint);
    }

    /// Increment TX bytes
    pub fn add_tx_bytes(&self, bytes: u64) {
        *self.tx_bytes.write().unwrap() += bytes;
        self.config.tx_bytes += bytes;
    }

    /// Check if handshake is expired (older than 3 minutes)
    pub fn is_handshake_expired(&self) -> bool {
        if let Some(last) = *self.last_handshake.read().unwrap() {
            last.elapsed() > Duration::from_secs(180)
        } else {
            true
        }
    }

    /// Check if keepalive should be sent
    pub fn should_send_keepalive(&self) -> bool {
        if let Some(interval) = self.config.persistent_keepalive {
            if let Some(last) = *self.last_handshake.read().unwrap() {
                last.elapsed() > Duration::from_secs(interval as u64)
            } else {
                true
            }
        } else {
            false
        }
    }

    /// Create keepalive packet (empty transport packet)
    pub fn create_keepalive(&self) -> Result<Vec<u8>> {
        self.encrypt_packet(&[])
    }
}

/// Peer manager
pub struct PeerManager {
    peers: Arc<RwLock<HashMap<PublicKey, Peer>>>,
    peers_by_index: Arc<RwLock<HashMap<u32, PublicKey>>>, // sender_index -> public_key
}

impl PeerManager {
    pub fn new() -> Self {
        Self {
            peers: Arc::new(RwLock::new(HashMap::new())),
            peers_by_index: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn add_peer(&self, peer: Peer) -> Result<()> {
        let pk = peer.public_key();
        let mut peers = self.peers.write().unwrap();
        if peers.contains_key(&pk) {
            return Err(Error::PeerAlreadyExists(pk.to_string()));
        }
        peers.insert(pk, peer);
        Ok(())
    }

    pub fn remove_peer(&self, public_key: &PublicKey) -> Result<()> {
        let mut peers = self.peers.write().unwrap();
        peers.remove(public_key).ok_or(Error::PeerNotFound(public_key.to_string()))?;
        Ok(())
    }

    pub fn get_peer(&self, public_key: &PublicKey) -> Option<Peer> {
        let peers = self.peers.read().unwrap();
        peers.get(public_key).cloned()
    }

    pub fn get_peer_by_sender_index(&self, sender_index: u32) -> Option<Peer> {
        let peers_by_index = self.peers_by_index.read().unwrap();
        let pk = peers_by_index.get(&sender_index)?;
        let peers = self.peers.read().unwrap();
        peers.get(pk).cloned()
    }

    pub fn register_sender_index(&self, public_key: PublicKey, sender_index: u32) {
        let mut peers_by_index = self.peers_by_index.write().unwrap();
        peers_by_index.insert(sender_index, public_key);
    }

    pub fn get_all_peers(&self) -> Vec<Peer> {
        let peers = self.peers.read().unwrap();
        peers.values().cloned().collect()
    }

    pub fn get_connected_peers(&self) -> Vec<Peer> {
        let peers = self.peers.read().unwrap();
        peers.values()
            .filter(|p| p.state() == PeerState::Connected)
            .cloned()
            .collect()
    }

    pub fn cleanup_expired(&self) -> Vec<PublicKey> {
        let mut peers = self.peers.write().unwrap();
        let mut expired = Vec::new();
        
        peers.retain(|pk, peer| {
            if peer.is_handshake_expired() && peer.state() != PeerState::Connected {
                expired.push(*pk);
                false
            } else {
                true
            }
        });
        
        // Clean up sender index mapping
        let mut peers_by_index = self.peers_by_index.write().unwrap();
        peers_by_index.retain(|_, pk| peers.contains_key(pk));
        
        expired
    }
}

impl Default for PeerManager {
    fn default() -> Self {
        Self::new()
    }
}