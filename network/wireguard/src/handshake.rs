//! Handshake management for WireGuard

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use crate::{Error, Result};
use crate::key::{PrivateKey, PublicKey};
use crate::noise::{HandshakeState, HandshakeMessage, parse_handshake_message};
use crate::peer::Peer;

/// Handshake manager for handling concurrent handshakes
pub struct HandshakeManager {
    local_static: PrivateKey,
    pending_initiations: Arc<RwLock<HashMap<PublicKey, PendingHandshake>>>,
    pending_responses: Arc<RwLock<HashMap<u32, PendingHandshake>>>, // keyed by sender index
    cookie_secret: Arc<RwLock<[u8; 32]>>,
    last_cookie_rotation: Arc<RwLock<Instant>>,
    handshake_timeout: Duration,
    max_pending_handshakes: usize,
}

struct PendingHandshake {
    state: HandshakeState,
    peer_public: PublicKey,
    endpoint: SocketAddr,
    created: Instant,
    retries: u32,
}

impl HandshakeManager {
    pub fn new(local_static: PrivateKey) -> Self {
        let mut cookie_secret = [0u8; 32];
        rand::RngCore::fill_bytes(&mut rand_core::OsRng, &mut cookie_secret);
        
        Self {
            local_static,
            pending_initiations: Arc::new(RwLock::new(HashMap::new())),
            pending_responses: Arc::new(RwLock::new(HashMap::new())),
            cookie_secret: Arc::new(RwLock::new(cookie_secret)),
            last_cookie_rotation: Arc::new(RwLock::new(Instant::now())),
            handshake_timeout: Duration::from_secs(10),
            max_pending_handshakes: 1024,
        }
    }

    /// Initiate handshake with a peer
    pub fn initiate_handshake(&self, peer: &Peer, endpoint: SocketAddr) -> Result<HandshakeMessage> {
        // Check if we already have a pending handshake for this peer
        {
            let mut pending = self.pending_initiations.write().unwrap();
            if pending.len() >= self.max_pending_handshakes {
                return Err(Error::HandshakeFailed("Too many pending handshakes".into()));
            }
            
            if pending.contains_key(&peer.public_key()) {
                return Err(Error::HandshakeFailed("Handshake already in progress".into()));
            }
        }

        // Create handshake state
        let handshake = HandshakeState::new_initiator(
            self.local_static.clone(),
            peer.public_key(),
            peer.config().preshared_key.clone(),
        );

        // Generate first message
        let msg = handshake.write_message_1()?;

        // Store pending handshake
        let pending = PendingHandshake {
            state: handshake,
            peer_public: peer.public_key(),
            endpoint,
            created: Instant::now(),
            retries: 0,
        };

        self.pending_initiations.write().unwrap().insert(peer.public_key(), pending);
        self.pending_responses.write().unwrap().insert(msg.sender_index, 
            self.pending_initiations.read().unwrap().get(&peer.public_key()).unwrap().clone());

        Ok(msg)
    }

    /// Process incoming handshake initiation (message 1)
    pub fn process_initiation(&self, msg: &HandshakeMessage, src: SocketAddr) -> Result<HandshakeMessage> {
        // Check if under load (cookie required)
        if self.should_send_cookie(src) {
            return Ok(self.create_cookie_response(msg)?);
        }

        // Check rate limiting
        self.check_rate_limit(src)?;

        // Create responder handshake state
        let mut handshake = HandshakeState::new_responder(
            self.local_static.clone(),
            None, // Preshared key would be looked up from peer config
        );

        // Process message 1
        handshake.read_message_1(msg)?;

        // Generate message 2
        let response = handshake.write_message_2()?;

        // Store pending response
        let pending = PendingHandshake {
            state: handshake,
            peer_public: msg.ephemeral()?, // This is the initiator's ephemeral, not static
            endpoint: src,
            created: Instant::now(),
            retries: 0,
        };

        self.pending_responses.write().unwrap().insert(response.sender_index, pending);

        Ok(response)
    }

    /// Process incoming handshake response (message 2)
    pub fn process_response(&self, msg: &HandshakeMessage) -> Result<()> {
        // Find pending initiation by sender index
        let mut pending_initiations = self.pending_initiations.write().unwrap();
        
        // We need to find which peer this response belongs to
        // In practice, would track by receiver_index
        for (peer_pk, pending) in pending_initiations.iter_mut() {
            if pending.state.sending_key().is_some() {
                // Try to process with this handshake state
                let mut handshake = pending.state.clone();
                match handshake.read_message_2(msg) {
                    Ok(()) => {
                        // Handshake complete!
                        // Derive keys and activate peer
                        pending.state = handshake;
                        return Ok(());
                    }
                    Err(_) => continue, // Try next
                }
            }
        }

        Err(Error::HandshakeFailed("No matching pending handshake".into()))
    }

    /// Process incoming transport packet
    pub fn process_transport(&self, data: &[u8]) -> Result<()> {
        // Transport packets are handled by the peer directly
        Ok(())
    }

    /// Check if we should send a cookie response (under load)
    fn should_send_cookie(&self, src: SocketAddr) -> bool {
        // Simple check: if too many pending handshakes
        let pending = self.pending_initiations.read().unwrap().len() + 
                     self.pending_responses.read().unwrap().len();
        pending > self.max_pending_handshakes / 2
    }

    /// Create cookie response
    fn create_cookie_response(&self, msg: &HandshakeMessage) -> Result<HandshakeMessage> {
        let cookie_secret = self.cookie_secret.read().unwrap();
        
        // Compute cookie = MAC1(cookie_secret, msg)
        let mac = crate::crypto::KeyDerivation::mac1(&cookie_secret, msg.to_bytes_without_mac1()?);
        
        let mut response = HandshakeMessage::new(1); // Type 1 with cookie
        response.sender_index = msg.sender_index;
        response.set_mac1(mac);
        response.set_mac2(Some([0u8; 16])); // MAC2 for cookie
        
        Ok(response)
    }

    /// Check rate limit for source
    fn check_rate_limit(&self, _src: SocketAddr) -> Result<()> {
        // Would implement token bucket or similar
        Ok(())
    }

    /// Complete handshake and return derived keys
    pub fn complete_handshake(&self, peer_public: &PublicKey) -> Result<HandshakeState> {
        let mut pending = self.pending_initiations.write().unwrap();
        if let Some(pending) = pending.remove(peer_public) {
            self.pending_responses.write().unwrap().retain(|_, v| v.peer_public != *peer_public);
            Ok(pending.state)
        } else {
            Err(Error::HandshakeFailed("No pending handshake".into()))
        }
    }

    /// Cleanup expired handshakes
    pub fn cleanup_expired(&self) {
        let now = Instant::now();
        
        // Cleanup pending initiations
        self.pending_initiations.write().unwrap().retain(|_, v| {
            now.duration_since(v.created) < self.handshake_timeout
        });

        // Cleanup pending responses
        self.pending_responses.write().unwrap().retain(|_, v| {
            now.duration_since(v.created) < self.handshake_timeout
        });

        // Rotate cookie secret periodically
        let mut last_rotation = self.last_cookie_rotation.write().unwrap();
        if now.duration_since(*last_rotation) > Duration::from_secs(120) {
            let mut secret = self.cookie_secret.write().unwrap();
            rand::RngCore::fill_bytes(&mut rand_core::OsRng, &mut *secret);
            *last_rotation = now;
        }
    }

    /// Get handshake timeout
    pub fn handshake_timeout(&self) -> Duration {
        self.handshake_timeout
    }

    /// Set handshake timeout
    pub fn set_handshake_timeout(&mut self, timeout: Duration) {
        self.handshake_timeout = timeout;
    }
}

/// Handshake result
#[derive(Debug, Clone)]
pub struct HandshakeResult {
    pub peer_public: PublicKey,
    pub sending_key: [u8; 32],
    pub receiving_key: [u8; 32],
    pub preshared_key: Option<[u8; 32]>,
    pub endpoint: SocketAddr,
}