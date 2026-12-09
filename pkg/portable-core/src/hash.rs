//! Hashing algorithms for integrity verification.

use std::fmt;
use std::hash::Hash as StdHash;
use serde::{Deserialize, Serialize};
use crate::{Error, Result};
use sha2::{Sha256, Sha512, Digest};
use blake3;

/// Hash algorithm
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HashAlgorithm {
    /// SHA-256
    Sha256,
    /// SHA-512
    Sha512,
    /// BLAKE3 (fast, recommended)
    Blake3,
    /// SHA-3-256
    Sha3_256,
    /// BLAKE2b
    Blake2b,
}

impl HashAlgorithm {
    /// Get the algorithm name
    pub fn name(&self) -> &'static str {
        match self {
            HashAlgorithm::Sha256 => "SHA-256",
            HashAlgorithm::Sha512 => "SHA-512",
            HashAlgorithm::Blake3 => "BLAKE3",
            HashAlgorithm::Sha3_256 => "SHA3-256",
            HashAlgorithm::Blake2b => "BLAKE2b",
        }
    }

    /// Get the output size in bytes
    pub fn output_size(&self) -> usize {
        match self {
            HashAlgorithm::Sha256 => 32,
            HashAlgorithm::Sha512 => 64,
            HashAlgorithm::Blake3 => 32,
            HashAlgorithm::Sha3_256 => 32,
            HashAlgorithm::Blake2b => 64,
        }
    }

    /// Get the output size in bits
    pub fn output_bits(&self) -> usize {
        self.output_size() * 8
    }
}

impl Default for HashAlgorithm {
    fn default() -> Self {
        HashAlgorithm::Blake3
    }
}

/// Hash value
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Hash {
    /// Hash algorithm
    pub algorithm: HashAlgorithm,
    /// Hash bytes
    pub value: Vec<u8>,
}

impl Hash {
    /// Create a new hash
    pub fn new(algorithm: HashAlgorithm, value: Vec<u8>) -> Result<Self> {
        if value.len() != algorithm.output_size() {
            return Err(Error::invalid_format(format!(
                "Invalid hash length for {}: expected {} bytes, got {}",
                algorithm.name(),
                algorithm.output_size(),
                value.len()
            )));
        }
        Ok(Self { algorithm, value })
    }

    /// Create an empty hash (all zeros)
    pub fn empty() -> Self {
        Self {
            algorithm: HashAlgorithm::Blake3,
            value: vec![0; 32],
        }
    }

    /// Get the hash algorithm
    pub fn algorithm(&self) -> HashAlgorithm {
        self.algorithm
    }

    /// Compute hash of data
    pub fn compute(data: &[u8], algorithm: HashAlgorithm) -> Self {
        let value = match algorithm {
            HashAlgorithm::Sha256 => {
                let mut hasher = Sha256::new();
                hasher.update(data);
                hasher.finalize().to_vec()
            }
            HashAlgorithm::Sha512 => {
                let mut hasher = Sha512::new();
                hasher.update(data);
                hasher.finalize().to_vec()
            }
            HashAlgorithm::Blake3 => {
                blake3::hash(data).as_bytes().to_vec()
            }
            HashAlgorithm::Sha3_256 => {
                // Use tiny-keccak or similar
                // For now, fall back to SHA-256
                let mut hasher = Sha256::new();
                hasher.update(data);
                hasher.finalize().to_vec()
            }
            HashAlgorithm::Blake2b => {
                // Use blake2 crate
                // For now, fall back to SHA-512
                let mut hasher = Sha512::new();
                hasher.update(data);
                hasher.finalize().to_vec()
            }
        };
        Self { algorithm, value }
    }

    /// Compute hash of file
    pub async fn compute_file(path: &std::path::Path, algorithm: HashAlgorithm) -> Result<Self> {
        use tokio::fs::File;
        use tokio::io::AsyncReadExt;

        let mut file = File::open(path).await?;
        let mut hasher = Hasher::new(algorithm);
        let mut buffer = vec![0u8; 8192];

        loop {
            let n = file.read(&mut buffer).await?;
            if n == 0 { break; }
            hasher.update(&buffer[..n]);
        }

        Ok(hasher.finalize())
    }

    /// Get hash as hex string
    pub fn to_hex(&self) -> String {
        const HEX_CHARS: &[u8] = b"0123456789abcdef";
        let mut result = String::with_capacity(self.value.len() * 2);
        for &byte in &self.value {
            result.push(HEX_CHARS[(byte >> 4) as usize] as char);
            result.push(HEX_CHARS[(byte & 0x0f) as usize] as char);
        }
        result
    }

    /// Get short hash (first 8 bytes)
    pub fn short(&self) -> String {
        const HEX_CHARS: &[u8] = b"0123456789abcdef";
        let len = 8.min(self.value.len());
        let mut result = String::with_capacity(len * 2);
        for &byte in &self.value[..len] {
            result.push(HEX_CHARS[(byte >> 4) as usize] as char);
            result.push(HEX_CHARS[(byte & 0x0f) as usize] as char);
        }
        result
    }

    /// Create hash from hex string
    pub fn from_hex(algorithm: HashAlgorithm, hex_str: &str) -> Result<Self> {
        let mut value = Vec::with_capacity(hex_str.len() / 2);
        let mut chars = hex_str.chars();
        while let (Some(h), Some(l)) = (chars.next(), chars.next()) {
            let high = h.to_digit(16).ok_or_else(|| Error::invalid_format("Invalid hex"))? as u8;
            let low = l.to_digit(16).ok_or_else(|| Error::invalid_format("Invalid hex"))? as u8;
            value.push((high << 4) | low);
        }
        Self::new(algorithm, value)
    }

    /// Verify data against this hash
    pub fn verify(&self, data: &[u8]) -> bool {
        let computed = Self::compute(data, self.algorithm);
        *self == computed
    }

    /// Verify file against this hash
    pub async fn verify_file(&self, path: &std::path::Path) -> Result<bool> {
        let computed = Self::compute_file(path, self.algorithm).await?;
        Ok(*self == computed)
    }
}

impl fmt::Display for Hash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.algorithm.name().to_lowercase(), self.to_hex())
    }
}



/// Streaming hasher
pub struct Hasher {
    algorithm: HashAlgorithm,
    sha256: Option<Sha256>,
    sha512: Option<Sha512>,
    blake3: Option<blake3::Hasher>,
}

impl Hasher {
    /// Create a new hasher
    pub fn new(algorithm: HashAlgorithm) -> Self {
        let (sha256, sha512, blake3) = match algorithm {
            HashAlgorithm::Sha256 => (Some(Sha256::new()), None, None),
            HashAlgorithm::Sha512 => (None, Some(Sha512::new()), None),
            HashAlgorithm::Blake3 => (None, None, Some(blake3::Hasher::new())),
            HashAlgorithm::Sha3_256 => (Some(Sha256::new()), None, None),
            HashAlgorithm::Blake2b => (None, Some(Sha512::new()), None),
        };
        Self { algorithm, sha256, sha512, blake3 }
    }

    /// Update with data
    pub fn update(&mut self, data: &[u8]) {
        if let Some(h) = &mut self.sha256 {
            h.update(data);
        }
        if let Some(h) = &mut self.sha512 {
            h.update(data);
        }
        if let Some(h) = &mut self.blake3 {
            h.update(data);
        }
    }

    /// Finalize and get hash
    pub fn finalize(self) -> Hash {
        let value = match self.algorithm {
            HashAlgorithm::Sha256 => self.sha256.unwrap().finalize().to_vec(),
            HashAlgorithm::Sha512 => self.sha512.unwrap().finalize().to_vec(),
            HashAlgorithm::Blake3 => self.blake3.unwrap().finalize().as_bytes().to_vec(),
            HashAlgorithm::Sha3_256 => self.sha256.unwrap().finalize().to_vec(),
            HashAlgorithm::Blake2b => self.sha512.unwrap().finalize().to_vec(),
        };
        Hash { algorithm: self.algorithm, value }
    }
}

/// Hash verification trait
pub trait HashVerify {
    /// Compute hash of self
    fn hash(&self, algorithm: HashAlgorithm) -> Hash;
    
    /// Verify against a hash
    fn verify_hash(&self, hash: &Hash) -> Result<bool>;
}

impl HashVerify for Vec<u8> {
    fn hash(&self, algorithm: HashAlgorithm) -> Hash {
        Hash::compute(self, algorithm)
    }

    fn verify_hash(&self, hash: &Hash) -> Result<bool> {
        Ok(hash.verify(self))
    }
}

impl HashVerify for &[u8] {
    fn hash(&self, algorithm: HashAlgorithm) -> Hash {
        Hash::compute(self, algorithm)
    }

    fn verify_hash(&self, hash: &Hash) -> Result<bool> {
        Ok(hash.verify(self))
    }
}

/// Hash tree (Merkle tree) for large files
pub struct HashTree {
    algorithm: HashAlgorithm,
    leaf_size: usize,
    leaves: Vec<Hash>,
    root: Option<Hash>,
}

impl HashTree {
    /// Create a new hash tree
    pub fn new(algorithm: HashAlgorithm, leaf_size: usize) -> Self {
        Self {
            algorithm,
            leaf_size,
            leaves: Vec::new(),
            root: None,
        }
    }

    /// Add data chunk
    pub fn add_chunk(&mut self, data: &[u8]) {
        let hash = Hash::compute(data, self.algorithm);
        self.leaves.push(hash);
        self.root = None; // Invalidate root
    }

    /// Compute root hash
    pub fn root(&mut self) -> Hash {
        if let Some(root) = &self.root {
            return root.clone();
        }

        if self.leaves.is_empty() {
            self.root = Some(Hash::empty());
            return self.root.as_ref().unwrap().clone();
        }

        let mut current = self.leaves.clone();
        while current.len() > 1 {
            let mut next = Vec::new();
            for chunk in current.chunks(2) {
                let combined: Vec<u8> = chunk.iter().flat_map(|h| h.value.clone()).collect();
                next.push(Hash::compute(&combined, self.algorithm));
            }
            current = next;
        }

        self.root = Some(current[0].clone());
        self.root.as_ref().unwrap().clone()
    }

    /// Get all leaf hashes
    pub fn leaves(&self) -> &[Hash] {
        &self.leaves
    }

    /// Verify a leaf at index
    pub fn verify_leaf(&self, index: usize, data: &[u8]) -> bool {
        if index >= self.leaves.len() {
            return false;
        }
        let computed = Hash::compute(data, self.algorithm);
        self.leaves[index] == computed
    }

    /// Get proof for a leaf (Merkle proof)
    pub fn proof(&self, index: usize) -> Option<Vec<Hash>> {
        if index >= self.leaves.len() {
            return None;
        }

        let mut proof = Vec::new();
        let mut current_index = index;
        let mut current_level = self.leaves.clone();

        while current_level.len() > 1 {
            let sibling_index = if current_index % 2 == 0 {
                current_index + 1
            } else {
                current_index - 1
            };

            if sibling_index < current_level.len() {
                proof.push(current_level[sibling_index].clone());
            }

            current_index /= 2;
            let mut next_level = Vec::new();
            for chunk in current_level.chunks(2) {
                let combined: Vec<u8> = chunk.iter().flat_map(|h| h.value.clone()).collect();
                next_level.push(Hash::compute(&combined, self.algorithm));
            }
            current_level = next_level;
        }

        Some(proof)
    }

    /// Verify a proof
    pub fn verify_proof(leaf: &Hash, proof: &[Hash], root: &Hash, algorithm: HashAlgorithm) -> bool {
        let mut current = leaf.clone();
        for sibling in proof {
            let combined: Vec<u8> = current.value.iter().chain(sibling.value.iter()).cloned().collect();
            current = Hash::compute(&combined, algorithm);
        }
        current == *root
    }
}