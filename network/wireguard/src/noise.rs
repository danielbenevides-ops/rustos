//! Noise protocol implementation for WireGuard handshake

use std::sync::Arc;
use crate::{Error, Result};
use crate::key::{PrivateKey, PublicKey, PresharedKey, SharedSecret, KeyPair};
use crate::crypto::{blake2s, blake2b, KeyDerivation, ChaChaPoly, CONSTRUCTION, IDENTIFIER, LABEL_MAC1, HASH_SIZE, CHAINKEY_SIZE, KEY_SIZE};

/// Noise protocol states
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoiseState {
    Initial,
    Handshake,
    Transport,
}

/// Handshake state machine
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct HandshakeState {
    // Static keys
    pub local_static: PrivateKey,
    pub remote_static: Option<PublicKey>,

    // Ephemeral keys
    pub local_ephemeral: Option<PrivateKey>,
    pub remote_ephemeral: Option<PublicKey>,

    // Handshake hash
    pub hash: [u8; HASH_SIZE],

    // Chain key
    pub chain_key: [u8; CHAINKEY_SIZE],

    // Handshake pattern state
    pub state: NoiseState,
    pub step: usize,

    // Preshared key
    pub preshared_key: Option<PresharedKey>,

    // Derived keys
    pub sending_key: Option<[u8; KEY_SIZE]>,
    pub receiving_key: Option<[u8; KEY_SIZE]>,
}

impl HandshakeState {
    /// Create a new handshake state as initiator
    pub fn new_initiator(local_static: PrivateKey, remote_static: PublicKey, preshared_key: Option<PresharedKey>) -> Self {
        let mut state = Self {
            local_static,
            remote_static: Some(remote_static),
            local_ephemeral: None,
            remote_ephemeral: None,
            hash: [0u8; HASH_SIZE],
            chain_key: [0u8; CHAINKEY_SIZE],
            state: NoiseState::Initial,
            step: 0,
            preshared_key,
            sending_key: None,
            receiving_key: None,
        };
        state.initialize();
        state
    }

    /// Create a new handshake state as responder
    pub fn new_responder(local_static: PrivateKey, preshared_key: Option<PresharedKey>) -> Self {
        let mut state = Self {
            local_static,
            remote_static: None,
            local_ephemeral: None,
            remote_ephemeral: None,
            hash: [0u8; HASH_SIZE],
            chain_key: [0u8; CHAINKEY_SIZE],
            state: NoiseState::Initial,
            step: 0,
            preshared_key,
            sending_key: None,
            receiving_key: None,
        };
        state.initialize();
        state
    }

    fn initialize(&mut self) {
        // Hash = Hash(CONSTRUCTION)
        self.hash = blake2s(CONSTRUCTION);
        
        // Hash = Hash(Hash || IDENTIFIER)
        self.hash = blake2s(&[&self.hash, IDENTIFIER].concat());
        
        // Hash = Hash(Hash || remote_static_public)
        if let Some(remote) = &self.remote_static {
            self.hash = blake2s(&[&self.hash, remote.as_bytes()].concat());
        }
        
        // Chain key = Hash
        self.chain_key = self.hash;
    }

    /// Mix a DH result into the chain key and hash
    fn mix_dh(&mut self, dh_result: &SharedSecret) {
        // chain_key = HKDF(chain_key, dh_result)
        let (new_chain_key, _) = KeyDerivation::kdf2(&self.chain_key, dh_result.as_bytes()).unwrap();
        self.chain_key = new_chain_key;
        
        // hash = Hash(hash || dh_result)
        self.hash = blake2s(&[&self.hash, dh_result.as_bytes()].concat());
    }

    /// Mix a key into the chain key and hash
    fn mix_key(&mut self, key: &[u8]) {
        let (new_chain_key, new_key) = KeyDerivation::kdf2(&self.chain_key, key).unwrap();
        self.chain_key = new_chain_key;
        
        // hash = Hash(hash || key)
        self.hash = blake2s(&[&self.hash, new_key].concat());
    }

    /// Generate ephemeral key pair
    pub fn generate_ephemeral(&mut self) -> PublicKey {
        let ephemeral = PrivateKey::generate();
        let public = ephemeral.public_key();
        self.local_ephemeral = Some(ephemeral);
        public
    }

    /// Process initiator first message (-> E)
    pub fn write_message_1(&mut self) -> Result<HandshakeMessage> {
        // Generate ephemeral
        let e_pub = self.generate_ephemeral();
        
        // hash = Hash(hash || e_pub)
        self.hash = blake2s(&[&self.hash, e_pub.as_bytes()].concat());
        
        // DH(local_ephemeral, remote_static)
        if let Some(remote_static) = &self.remote_static {
            if let Some(local_ephemeral) = &self.local_ephemeral {
                let dh = local_ephemeral.diffie_hellman(remote_static);
                self.mix_dh(&dh);
            }
        }

        // Encrypt empty payload with key = chain_key
        let key = self.chain_key;
        let mut cipher = ChaChaPoly::new(&key)?;
        let ciphertext = cipher.encrypt_counter(0, &[], &self.hash)?;

        // Create message
        let mut msg = HandshakeMessage::new(1);
        msg.set_ephemeral(e_pub);
        msg.set_ciphertext(ciphertext);
        
        // MAC1
        msg.set_mac1(Self::compute_mac1(&self.hash, &msg)?);
        
        self.step = 1;
        Ok(msg)
    }

    /// Process responder first message (<- E, EE, ES)
    pub fn read_message_1(&mut self, msg: &HandshakeMessage) -> Result<()> {
        // Verify MAC1
        if !Self::verify_mac1(&self.hash, msg)? {
            return Err(Error::HandshakeFailed("Invalid MAC1".into()));
        }

        // Decrypt
        let key = self.chain_key;
        let mut cipher = ChaChaPoly::new(&key)?;
        let _plaintext = cipher.decrypt_counter(0, msg.ciphertext(), &self.hash)?;

        // Set remote ephemeral
        self.remote_ephemeral = Some(msg.ephemeral()?);

        // hash = Hash(hash || remote_ephemeral)
        self.hash = blake2s(&[&self.hash, msg.ephemeral()?.as_bytes()].concat());

        // DH(local_static, remote_ephemeral)
        if let Some(remote_ephemeral) = &self.remote_ephemeral {
            let dh = self.local_static.diffie_hellman(remote_ephemeral);
            self.mix_dh(&dh);
        }

        // DH(local_ephemeral, remote_ephemeral) - will be done in write_message_2
        self.step = 1;
        Ok(())
    }

    /// Process initiator second message (-> E, EE, ES, S, T)
    pub fn write_message_2(&mut self) -> Result<HandshakeMessage> {
        // We already have local_ephemeral from message 1
        // remote_ephemeral was set from message 1

        // DH(local_ephemeral, remote_ephemeral)
        if let (Some(local_ephemeral), Some(remote_ephemeral)) = (&self.local_ephemeral, &self.remote_ephemeral) {
            let dh = local_ephemeral.diffie_hellman(remote_ephemeral);
            self.mix_dh(&dh);
        }

        // DH(local_static, remote_ephemeral)
        if let Some(remote_ephemeral) = &self.remote_ephemeral {
            let dh = self.local_static.diffie_hellman(remote_ephemeral);
            self.mix_dh(&dh);
        }

        // Encrypt static public key
        let key = self.chain_key;
        let mut cipher = ChaChaPoly::new(&key)?;
        let mut payload = Vec::new();
        payload.extend_from_slice(self.local_static.public_key().as_bytes());
        let ciphertext = cipher.encrypt_counter(0, &payload, &self.hash)?;

        // Update hash with encrypted static
        self.hash = blake2s(&[&self.hash, &ciphertext].concat());

        // Generate preshared key tag if present
        let mut msg = HandshakeMessage::new(2);
        msg.set_ciphertext(ciphertext);
        
        if let Some(psk) = &self.preshared_key {
            // mix psk
            self.mix_key(psk.as_bytes());
        }

        // Encrypt timestamp
        let timestamp = crate::crypto::Tai64n::now().to_bytes();
        let ciphertext = cipher.encrypt_counter(1, &timestamp, &self.hash)?;
        msg.set_timestamp(ciphertext);

        // MAC1
        msg.set_mac1(Self::compute_mac1(&self.hash, &msg)?);
        
        // Derive transport keys
        self.derive_transport_keys()?;
        
        self.step = 2;
        self.state = NoiseState::Transport;
        Ok(msg)
    }

    /// Process responder second message (<- E, EE, ES, S, T)
    pub fn read_message_2(&mut self, msg: &HandshakeMessage) -> Result<()> {
        // Verify MAC1
        if !Self::verify_mac1(&self.hash, msg)? {
            return Err(Error::HandshakeFailed("Invalid MAC1".into()));
        }

        // Decrypt static
        let key = self.chain_key;
        let mut cipher = ChaChaPoly::new(&key)?;
        let plaintext = cipher.decrypt_counter(0, msg.ciphertext(), &self.hash)?;
        
        if plaintext.len() != 32 {
            return Err(Error::HandshakeFailed("Invalid static key length".into()));
        }

        let mut remote_static_bytes = [0u8; 32];
        remote_static_bytes.copy_from_slice(&plaintext);
        self.remote_static = Some(PublicKey::from_bytes(&remote_static_bytes));

        // Update hash with ciphertext
        self.hash = blake2s(&[&self.hash, msg.ciphertext()].concat());

        // DH(local_ephemeral, remote_static)
        if let Some(remote_static) = &self.remote_static {
            if let Some(local_ephemeral) = &self.local_ephemeral {
                let dh = local_ephemeral.diffie_hellman(remote_static);
                self.mix_dh(&dh);
            }
        }

        // Generate preshared key tag if present
        if let Some(psk) = &self.preshared_key {
            self.mix_key(psk.as_bytes());
        }

        // Decrypt timestamp
        let plaintext = cipher.decrypt_counter(1, msg.timestamp()?, &self.hash)?;
        // Verify timestamp (check if within reasonable range)
        let timestamp = crate::crypto::Tai64n::from_bytes(&plaintext.try_into().unwrap());
        // TODO: Check timestamp freshness

        // Derive transport keys
        self.derive_transport_keys()?;
        
        self.step = 2;
        self.state = NoiseState::Transport;
        Ok(())
    }

    /// Derive transport keys from chain key
    fn derive_transport_keys(&mut self) -> Result<()> {
        let (sending, receiving) = KeyDerivation::kdf2(&self.chain_key, b"").unwrap();
        self.sending_key = Some(sending);
        self.receiving_key = Some(receiving);
        Ok(())
    }

    /// Get sending key for transport
    pub fn sending_key(&self) -> Option<&[u8; 32]> {
        self.sending_key.as_ref()
    }

    /// Get receiving key for transport
    pub fn receiving_key(&self) -> Option<&[u8; 32]> {
        self.receiving_key.as_ref()
    }

    /// Compute MAC1 for handshake message
    fn compute_mac1(hash: &[u8; HASH_SIZE], msg: &HandshakeMessage) -> Result<[u8; 16]> {
        // MAC1 = HMAC-BLAKE2s(key=mac1_key, data=msg_without_mac1)
        let mac1_key = blake2s(&[hash, LABEL_MAC1].concat());
        Ok(KeyDerivation::mac1(&mac1_key, msg.to_bytes_without_mac1()?))
    }

    /// Verify MAC1
    fn verify_mac1(hash: &[u8; HASH_SIZE], msg: &HandshakeMessage) -> Result<bool> {
        let expected = Self::compute_mac1(hash, msg)?;
        Ok(constant_time_eq(&expected, msg.mac1()))
    }
}

/// Handshake message types
#[derive(Debug, Clone)]
pub struct HandshakeMessage {
    pub msg_type: u8,      // 1 = initiation, 2 = response, 4 = transport
    pub sender_index: u32, // Little-endian
    pub ephemeral: Option<PublicKey>,
    pub ciphertext: Vec<u8>,
    pub timestamp: Option<Vec<u8>>, // Encrypted
    pub mac1: [u8; 16],
    pub mac2: Option<[u8; 16]>, // For cookie reply
}

impl HandshakeMessage {
    pub fn new(msg_type: u8) -> Self {
        Self {
            msg_type,
            sender_index: rand::random(),
            ephemeral: None,
            ciphertext: Vec::new(),
            timestamp: None,
            mac1: [0u8; 16],
            mac2: None,
        }
    }

    pub fn set_ephemeral(&mut self, ephemeral: PublicKey) {
        self.ephemeral = Some(ephemeral);
    }

    pub fn ephemeral(&self) -> Result<PublicKey> {
        self.ephemeral.ok_or(Error::HandshakeFailed("Missing ephemeral key".into()))
    }

    pub fn set_ciphertext(&mut self, ciphertext: Vec<u8>) {
        self.ciphertext = ciphertext;
    }

    pub fn ciphertext(&self) -> &[u8] {
        &self.ciphertext
    }

    pub fn set_timestamp(&mut self, timestamp: Vec<u8>) {
        self.timestamp = Some(timestamp);
    }

    pub fn timestamp(&self) -> Result<&[u8]> {
        self.timestamp.as_ref().map(|v| v.as_slice()).ok_or(Error::HandshakeFailed("Missing timestamp".into()))
    }

    pub fn set_mac1(&mut self, mac1: [u8; 16]) {
        self.mac1 = mac1;
    }

    pub fn mac1(&self) -> &[u8; 16] {
        &self.mac1
    }

    pub fn set_mac2(&mut self, mac2: [u8; 16]) {
        self.mac2 = Some(mac2);
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        let mut out = Vec::new();
        out.push(self.msg_type);
        out.extend_from_slice(&self.sender_index.to_le_bytes());
        
        if let Some(ephemeral) = &self.ephemeral {
            out.extend_from_slice(ephemeral.as_bytes());
        }
        
        out.extend_from_slice(&(self.ciphertext.len() as u16).to_le_bytes());
        out.extend_from_slice(&self.ciphertext);
        
        if let Some(timestamp) = &self.timestamp {
            out.extend_from_slice(&(timestamp.len() as u16).to_le_bytes());
            out.extend_from_slice(timestamp);
        }
        
        out.extend_from_slice(&self.mac1);
        
        if let Some(mac2) = &self.mac2 {
            out.extend_from_slice(mac2);
        }
        
        Ok(out)
    }

    fn to_bytes_without_mac1(&self) -> Result<Vec<u8>> {
        let mut out = Vec::new();
        out.push(self.msg_type);
        out.extend_from_slice(&self.sender_index.to_le_bytes());
        
        if let Some(ephemeral) = &self.ephemeral {
            out.extend_from_slice(ephemeral.as_bytes());
        }
        
        out.extend_from_slice(&(self.ciphertext.len() as u16).to_le_bytes());
        out.extend_from_slice(&self.ciphertext);
        
        if let Some(timestamp) = &self.timestamp {
            out.extend_from_slice(&(timestamp.len() as u16).to_le_bytes());
            out.extend_from_slice(timestamp);
        }
        
        Ok(out)
    }
}

/// Parse handshake message from bytes
pub fn parse_handshake_message(data: &[u8]) -> Result<HandshakeMessage> {
    if data.len() < 33 { // min size: type(1) + sender_index(4) + mac1(16) + ephemeral(32) = 53 for type 1
        return Err(Error::InvalidPacket("Message too short".into()));
    }

    let mut offset = 0;
    let msg_type = data[offset];
    offset += 1;

    if offset + 4 > data.len() {
        return Err(Error::InvalidPacket("Missing sender index".into()));
    }
    let sender_index = u32::from_le_bytes(data[offset..offset+4].try_into().unwrap());
    offset += 4;

    let mut msg = HandshakeMessage::new(msg_type);
    msg.sender_index = sender_index;

    match msg_type {
        1 | 2 => {
            // Ephemeral public key
            if offset + 32 > data.len() {
                return Err(Error::InvalidPacket("Missing ephemeral key".into()));
            }
            let ephemeral_bytes: [u8; 32] = data[offset..offset+32].try_into().unwrap();
            msg.ephemeral = Some(PublicKey::from_bytes(&ephemeral_bytes));
            offset += 32;

            // Ciphertext length
            if offset + 2 > data.len() {
                return Err(Error::InvalidPacket("Missing ciphertext length".into()));
            }
            let ct_len = u16::from_le_bytes(data[offset..offset+2].try_into().unwrap()) as usize;
            offset += 2;

            if offset + ct_len > data.len() {
                return Err(Error::InvalidPacket("Ciphertext truncated".into()));
            }
            msg.ciphertext = data[offset..offset+ct_len].to_vec();
            offset += ct_len;

            // Timestamp (for type 2)
            if msg_type == 2 {
                if offset + 2 > data.len() {
                    return Err(Error::InvalidPacket("Missing timestamp length".into()));
                }
                let ts_len = u16::from_le_bytes(data[offset..offset+2].try_into().unwrap()) as usize;
                offset += 2;

                if offset + ts_len > data.len() {
                    return Err(Error::InvalidPacket("Timestamp truncated".into()));
                }
                msg.timestamp = Some(data[offset..offset+ts_len].to_vec());
                offset += ts_len;
            }
        }
        4 => {
            // Transport message
            if offset + 8 > data.len() {
                return Err(Error::InvalidPacket("Missing receiver index and counter".into()));
            }
            // receiver_index = u32 from data[offset..offset+4]
            // counter = u64 from data[offset+4..offset+12]
            offset += 12;
            
            let ct_len = data.len() - offset - 16; // minus MAC
            msg.ciphertext = data[offset..offset+ct_len].to_vec();
            offset += ct_len;
        }
        _ => {
            return Err(Error::InvalidPacket(format!("Unknown message type: {}", msg_type)));
        }
    }

    // MAC1
    if offset + 16 > data.len() {
        return Err(Error::InvalidPacket("Missing MAC1".into()));
    }
    msg.mac1 = data[offset..offset+16].try_into().unwrap();
    offset += 16;

    // MAC2 (optional, for cookie reply)
    if offset + 16 <= data.len() {
        msg.mac2 = Some(data[offset..offset+16].try_into().unwrap());
    }

    Ok(msg)
}

/// Constant-time comparison
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut result = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        result |= x ^ y;
    }
    result == 0
}