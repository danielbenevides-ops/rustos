//! Transport packet handling for WireGuard

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use crate::{Error, Result};

/// Transport packet structure
#[derive(Debug, Clone)]
pub struct TransportPacket {
    pub receiver_index: u32,  // Our sender index
    pub sender_index: u32,    // Peer's sender index
    pub counter: u64,         // Replay counter
    pub ciphertext: Vec<u8>,  // Encrypted payload + auth tag
}

impl TransportPacket {
    /// Create a new transport packet
    pub fn new(receiver_index: u32, ciphertext: Vec<u8>) -> Self {
        // In a real implementation, sender_index and counter would be from the peer's state
        Self {
            receiver_index,
            sender_index: 0, // Would be set by peer
            counter: 0,      // Would be set by peer's sending counter
            ciphertext,
        }
    }

    /// Parse transport packet from bytes
    pub fn parse(data: &[u8]) -> Result<Self> {
        if data.len() < 17 { // type(1) + receiver_index(4) + sender_index(4) + counter(8) = 17
            return Err(Error::InvalidPacket("Transport packet too short".into()));
        }

        let msg_type = data[0];
        if msg_type != 4 {
            return Err(Error::InvalidPacket(format!("Not a transport packet: type {}", msg_type)));
        }

        let receiver_index = u32::from_le_bytes(data[1..5].try_into().unwrap());
        let sender_index = u32::from_le_bytes(data[5..9].try_into().unwrap());
        let counter = u64::from_le_bytes(data[9..17].try_into().unwrap());

        // The rest is ciphertext (includes auth tag)
        let ciphertext = data[17..].to_vec();

        Ok(Self {
            receiver_index,
            sender_index,
            counter,
            ciphertext,
        })
    }

    /// Serialize transport packet to bytes
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        out.push(4); // Transport message type
        out.extend_from_slice(&self.receiver_index.to_le_bytes());
        out.extend_from_slice(&self.sender_index.to_le_bytes());
        out.extend_from_slice(&self.counter.to_le_bytes());
        out.extend_from_slice(&self.ciphertext);
        out
    }
}

/// Transport manager for handling packet encryption/decryption
pub struct TransportManager {
    local_sender_index: u32,
}

impl TransportManager {
    pub fn new(local_public_key: crate::key::PublicKey) -> Self {
        // Generate sender index from public key hash
        let sender_index = u32::from_le_bytes(
            crate::crypto::blake2s(local_public_key.as_bytes())[0..4].try_into().unwrap()
        );
        
        Self {
            local_sender_index: sender_index,
        }
    }

    pub fn local_sender_index(&self) -> u32 {
        self.local_sender_index
    }

    /// Encrypt a payload for sending to a peer
    pub fn encrypt(
        &self,
        peer: &crate::peer::Peer,
        payload: &[u8],
    ) -> Result<TransportPacket> {
        let ciphertext = peer.encrypt_packet(payload)?;
        
        Ok(TransportPacket {
            receiver_index: peer.public_key().into(), // Would use peer's sender index
            sender_index: self.local_sender_index,
            counter: peer.get_sending_counter(),
            ciphertext,
        })
    }

    /// Decrypt a transport packet
    pub fn decrypt(
        &self,
        peer: &crate::peer::Peer,
        packet: &TransportPacket,
    ) -> Result<Vec<u8>> {
        peer.decrypt_packet(packet.sender_index, &packet.ciphertext)
    }
}

/// Parse IP packet to extract destination for routing
pub fn parse_ip_destination(data: &[u8]) -> Option<IpAddr> {
    if data.is_empty() {
        return None;
    }

    // Check IP version
    let version = data[0] >> 4;
    match version {
        4 => {
            if data.len() < 20 {
                return None;
            }
            // IPv4 destination is at offset 16
            let dst = Ipv4Addr::from([
                data[16], data[17], data[18], data[19],
            ]);
            Some(IpAddr::V4(dst))
        }
        6 => {
            if data.len() < 40 {
                return None;
            }
            // IPv6 destination is at offset 24
            let mut addr = [0u8; 16];
            addr.copy_from_slice(&data[24..40]);
            Some(IpAddr::V6(Ipv6Addr::from(addr)))
        }
        _ => None,
    }
}

/// Find peer for destination IP
pub fn find_peer_for_destination<'a>(
    peers: &'a [crate::peer::Peer],
    dst: IpAddr,
) -> Option<&'a crate::peer::Peer> {
    for peer in peers {
        if peer.is_allowed_ip(dst) {
            return Some(peer);
        }
    }
    None
}