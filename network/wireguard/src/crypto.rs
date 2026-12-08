//! Cryptographic operations for WireGuard

use chacha20poly1305::{ChaCha20Poly1305, KeyInit, Nonce};
use blake2::{Blake2b, Digest};
use zeroize::{Zeroize, ZeroizeOnDrop};
use crate::{Error, Result};

/// WireGuard cryptographic constants
pub const CONSTRUCTION: &[u8] = b"Noise_IKpsk2_25519_ChaChaPoly_BLAKE2s";
pub const IDENTIFIER: &[u8] = b"WireGuard v1 zx2c4 Jason@zx2c4.com";
pub const LABEL_MAC1: &[u8] = b"mac1----";
pub const LABEL_COOKIE: &[u8] = b"cookie--";
pub const CHAINKEY_SIZE: usize = 32;
pub const HASH_SIZE: usize = 32;
pub const KEY_SIZE: usize = 32;
pub const NONCE_SIZE: usize = 12;
pub const TAG_SIZE: usize = 16;

/// ChaCha20-Poly1305 cipher
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct ChaChaPoly {
    cipher: ChaCha20Poly1305,
}

impl ChaChaPoly {
    /// Create a new cipher with the given key
    pub fn new(key: &[u8; 32]) -> Result<Self> {
        let cipher = ChaCha20Poly1305::new(chacha20poly1305::Key::from_slice(key));
        Ok(Self { cipher })
    }

    /// Encrypt data with authentication
    pub fn encrypt(&self, nonce: &[u8; 12], plaintext: &[u8], aad: &[u8]) -> Result<Vec<u8>> {
        let nonce = Nonce::from_slice(nonce);
        self.cipher.encrypt(nonce, chacha20poly1305::aead::Payload {
            msg: plaintext,
            aad,
        }).map_err(|e| Error::Crypto(format!("Encryption failed: {}", e)))
    }

    /// Decrypt data with authentication
    pub fn decrypt(&self, nonce: &[u8; 12], ciphertext: &[u8], aad: &[u8]) -> Result<Vec<u8>> {
        let nonce = Nonce::from_slice(nonce);
        self.cipher.decrypt(nonce, chacha20poly1305::aead::Payload {
            msg: ciphertext,
            aad,
        }).map_err(|e| Error::Crypto(format!("Decryption failed: {}", e)))
    }

    /// Encrypt and tag with counter nonce
    pub fn encrypt_counter(&self, counter: u64, plaintext: &[u8], aad: &[u8]) -> Result<Vec<u8>> {
        let mut nonce = [0u8; 12];
        nonce[4..].copy_from_slice(&counter.to_le_bytes());
        self.encrypt(&nonce, plaintext, aad)
    }

    /// Decrypt and verify with counter nonce
    pub fn decrypt_counter(&self, counter: u64, ciphertext: &[u8], aad: &[u8]) -> Result<Vec<u8>> {
        let mut nonce = [0u8; 12];
        nonce[4..].copy_from_slice(&counter.to_le_bytes());
        self.decrypt(&nonce, ciphertext, aad)
    }
}

/// BLAKE2s hash function
pub fn blake2s(data: &[u8]) -> [u8; 32] {
    let mut hasher = blake2::Blake2s256::new();
    hasher.update(data);
    let result = hasher.finalize();
    let mut out = [0u8; 32];
    out.copy_from_slice(&result);
    out
}

/// BLAKE2b hash function (for WireGuard MAC calculation)
pub fn blake2b(data: &[u8]) -> [u8; 64] {
    let mut hasher = blake2::Blake2b512::new();
    hasher.update(data);
    let result = hasher.finalize();
    let mut out = [0u8; 64];
    out.copy_from_slice(&result);
    out
}

/// Key derivation function (KDF) for WireGuard
pub struct KeyDerivation;

impl KeyDerivation {
    /// KDF1: HKDF-based key derivation
    pub fn kdf1(key: &[u8], input: &[u8]) -> Result<[u8; 32]> {
        // Simplified HKDF using BLAKE2s
        let mut hasher = blake2::Blake2s256::new();
        hasher.update(key);
        hasher.update(input);
        let result = hasher.finalize();
        let mut out = [0u8; 32];
        out.copy_from_slice(&result);
        Ok(out)
    }

    /// KDF2: Two-key derivation
    pub fn kdf2(key: &[u8], input: &[u8]) -> Result<([u8; 32], [u8; 32])> {
        let key1 = Self::kdf1(key, &[input, &[0x01]].concat())?;
        let key2 = Self::kdf1(key, &[input, &[0x02]].concat())?;
        Ok((key1, key2))
    }

    /// KDF3: Three-key derivation
    pub fn kdf3(key: &[u8], input: &[u8]) -> Result<([u8; 32], [u8; 32], [u8; 32])> {
        let key1 = Self::kdf1(key, &[input, &[0x01]].concat())?;
        let key2 = Self::kdf1(key, &[input, &[0x02]].concat())?;
        let key3 = Self::kdf1(key, &[input, &[0x03]].concat())?;
        Ok((key1, key2, key3))
    }

    /// Derive transport key from session key
    pub fn derive_transport_key(session_key: &[u8], direction: &[u8]) -> Result<[u8; 32]> {
        Self::kdf1(session_key, direction)
    }

    /// Compute MAC1 for WireGuard
    pub fn mac1(key: &[u8], message: &[u8]) -> [u8; 16] {
        let mut hasher = blake2::Blake2bMac::<16>::new_with_salt_and_personal(key, &[], &[]);
        hasher.update(message);
        let result = hasher.finalize().into_bytes();
        let mut out = [0u8; 16];
        out.copy_from_slice(&result);
        out
    }

    /// Compute cookie for WireGuard
    pub fn cookie(key: &[u8], message: &[u8]) -> [u8; 16] {
        let mut hasher = blake2::Blake2bMac::<16>::new_with_salt_and_personal(key, &[], &[]);
        hasher.update(message);
        let result = hasher.finalize().into_bytes();
        let mut out = [0u8; 16];
        out.copy_from_slice(&result);
        out
    }
}

/// Nonce counter for WireGuard
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NonceCounter {
    counter: u64,
}

impl NonceCounter {
    pub fn new() -> Self {
        Self { counter: 0 }
    }

    pub fn next(&mut self) -> [u8; 12] {
        let mut nonce = [0u8; 12];
        nonce[4..].copy_from_slice(&self.counter.to_le_bytes());
        self.counter = self.counter.wrapping_add(1);
        nonce
    }

    pub fn current(&self) -> u64 {
        self.counter
    }

    pub fn reset(&mut self) {
        self.counter = 0;
    }
}

impl Default for NonceCounter {
    fn default() -> Self {
        Self::new()
    }
}

/// TAI64N timestamp for WireGuard
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Tai64n {
    pub seconds: u64,
    pub nanoseconds: u32,
}

impl Tai64n {
    pub fn now() -> Self {
        let now = std::time::SystemTime::now();
        let duration = now.duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        Self {
            seconds: duration.as_secs(),
            nanoseconds: duration.subsec_nanos(),
        }
    }

    pub fn to_bytes(&self) -> [u8; 12] {
        let mut out = [0u8; 12];
        out[0..8].copy_from_slice(&self.seconds.to_be_bytes());
        out[8..12].copy_from_slice(&self.nanoseconds.to_be_bytes());
        out
    }

    pub fn from_bytes(bytes: &[u8; 12]) -> Self {
        Self {
            seconds: u64::from_be_bytes(bytes[0..8].try_into().unwrap()),
            nanoseconds: u32::from_be_bytes(bytes[8..12].try_into().unwrap()),
        }
    }
}

/// Generate random bytes
pub fn random_bytes<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    rand::RngCore::fill_bytes(&mut rand_core::OsRng, &mut bytes);
    bytes
}

/// Constant-time comparison
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut result = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        result |= x ^ y;
    }
    result == 0
}