//! Index signing and verification.

use portable_core::{Error, Result, Signature, PublicKey, PrivateKey, Hash, HashAlgorithm};
use ring::signature::{Ed25519KeyPair, KeyPair, UnparsedPublicKey, ED25519};
use ring::rand::SystemRandom;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Signing key pair
#[derive(Debug, Clone)]
pub struct SigningKey {
    key_pair: Ed25519KeyPair,
    public_key: PublicKey,
}

impl SigningKey {
    /// Generate a new signing key
    pub fn generate() -> Result<Self> {
        let rng = SystemRandom::new();
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng)
            .map_err(|e| Error::Crypto(format!("Failed to generate key: {}", e)))?;
        
        let key_pair = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref())
            .map_err(|e| Error::Crypto(format!("Failed to create key pair: {}", e)))?;

        let public_key = PublicKey::from_ed25519(key_pair.public_key().as_ref())?;

        Ok(Self {
            key_pair,
            public_key,
        })
    }

    /// Load signing key from PKCS#8
    pub fn from_pkcs8(pkcs8: &[u8]) -> Result<Self> {
        let key_pair = Ed25519KeyPair::from_pkcs8(pkcs8)
            .map_err(|e| Error::Crypto(format!("Failed to load key: {}", e)))?;

        let public_key = PublicKey::from_ed25519(key_pair.public_key().as_ref())?;

        Ok(Self {
            key_pair,
            public_key,
        })
    }

    /// Get public key
    pub fn public_key(&self) -> &PublicKey {
        &self.public_key
    }

    /// Sign data
    pub fn sign(&self, data: &[u8]) -> Result<Signature> {
        let signature = self.key_pair.sign(data);
        Signature::from_ed25519(signature.as_ref())
    }

    /// Export public key as PKCS#8
    pub fn export_public_key(&self) -> Vec<u8> {
        self.public_key.to_pkcs8()
    }

    /// Export private key as PKCS#8 (encrypted)
    pub fn export_private_key(&self, password: &[u8]) -> Result<Vec<u8>> {
        // Would use ring's PKCS#8 encryption
        // For now, return unencrypted (not recommended for production)
        Ok(self.key_pair.private_key().to_vec())
    }
}

/// Verification key (public key only)
#[derive(Debug, Clone)]
pub struct VerificationKey {
    public_key: PublicKey,
}

impl VerificationKey {
    /// Create from public key
    pub fn new(public_key: PublicKey) -> Self {
        Self { public_key }
    }

    /// Create from PKCS#8 public key
    pub fn from_pkcs8(pkcs8: &[u8]) -> Result<Self> {
        let public_key = PublicKey::from_pkcs8(pkcs8)?;
        Ok(Self::new(public_key))
    }

    /// Get public key
    pub fn public_key(&self) -> &PublicKey {
        &self.public_key
    }

    /// Verify signature
    pub fn verify(&self, data: &[u8], signature: &Signature) -> Result<()> {
        let peer_public_key = UnparsedPublicKey::new(&ED25519, self.public_key.as_bytes());
        peer_public_key.verify(data, signature.as_bytes())
            .map_err(|e| Error::InvalidSignature(format!("Signature verification failed: {}", e)))
    }

    /// Get key fingerprint
    pub fn fingerprint(&self) -> String {
        self.public_key.fingerprint()
    }
}

/// Index signer for signing repository indexes
pub struct IndexSigner {
    signing_key: SigningKey,
    verification_keys: HashMap<String, VerificationKey>,
}

impl IndexSigner {
    pub fn new(signing_key: SigningKey) -> Self {
        let fingerprint = signing_key.public_key().fingerprint();
        let mut verification_keys = HashMap::new();
        verification_keys.insert(fingerprint.clone(), VerificationKey::new(signing_key.public_key().clone()));
        
        Self {
            signing_key,
            verification_keys,
        }
    }

    pub fn add_verification_key(&mut self, key: VerificationKey) {
        self.verification_keys.insert(key.fingerprint(), key);
    }

    pub fn remove_verification_key(&mut self, fingerprint: &str) -> bool {
        self.verification_keys.remove(fingerprint).is_some()
    }

    pub fn get_verification_key(&self, fingerprint: &str) -> Option<&VerificationKey> {
        self.verification_keys.get(fingerprint)
    }

    pub fn list_verification_keys(&self) -> Vec<&VerificationKey> {
        self.verification_keys.values().collect()
    }

    /// Sign repository index
    pub fn sign_index(&self, index: &mut crate::RepositoryIndex) -> Result<()> {
        index.sign(&self.signing_key.key_pair)
    }

    /// Verify index signature
    pub fn verify_index(&self, index: &crate::RepositoryIndex) -> Result<()> {
        if let Some(sig) = &index.signature {
            // Try to find matching verification key
            for key in self.verification_keys.values() {
                if key.verify(&serde_json::to_vec(index).map_err(|e| Error::Serialization(e.into()))?, sig).is_ok() {
                    return Ok(());
                }
            }
            return Err(Error::InvalidSignature("No matching verification key".into()));
        }
        Err(Error::InvalidSignature("Index not signed".into()))
    }

    /// Sign arbitrary data
    pub fn sign(&self, data: &[u8]) -> Result<Signature> {
        self.signing_key.sign(data)
    }

    /// Verify arbitrary data
    pub fn verify(&self, data: &[u8], signature: &Signature) -> Result<()> {
        for key in self.verification_keys.values() {
            if key.verify(data, signature).is_ok() {
                return Ok(());
            }
        }
        Err(Error::InvalidSignature("No matching verification key".into()))
    }

    /// Get signing key fingerprint
    pub fn signer_fingerprint(&self) -> String {
        self.signing_key.public_key().fingerprint()
    }
}

/// Signed data container
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignedData<T> {
    pub data: T,
    pub signature: Signature,
    pub signer: String, // Key fingerprint
    pub signed_at: chrono::DateTime<chrono::Utc>,
    pub hash_algorithm: HashAlgorithm,
}

impl<T> SignedData<T>
where
    T: Serialize + for<'de> Deserialize<'de>,
{
    pub fn new(data: T, signer: &IndexSigner) -> Result<Self> {
        let serialized = serde_json::to_vec(&data)?;
        let signature = signer.sign(&serialized)?;
        
        Ok(Self {
            data,
            signature,
            signer: signer.signer_fingerprint(),
            signed_at: chrono::Utc::now(),
            hash_algorithm: HashAlgorithm::Blake3,
        })
    }

    pub fn verify(&self, verifier: &IndexSigner) -> Result<()> {
        let serialized = serde_json::to_vec(&self.data)?;
        verifier.verify(&serialized, &self.signature)
    }

    pub fn verify_with_key(&self, key: &VerificationKey) -> Result<()> {
        let serialized = serde_json::to_vec(&self.data)?;
        key.verify(&serialized, &self.signature)
    }
}

/// Multi-signer for threshold signatures
pub struct MultiSigner {
    signers: Vec<SigningKey>,
    threshold: usize,
}

impl MultiSigner {
    pub fn new(signers: Vec<SigningKey>, threshold: usize) -> Result<Self> {
        if threshold == 0 || threshold > signers.len() {
            return Err(Error::InvalidArgument("Invalid threshold".into()));
        }
        Ok(Self { signers, threshold })
    }

    /// Sign with multiple signers (produces multiple signatures)
    pub fn sign(&self, data: &[u8]) -> Result<Vec<Signature>> {
        let mut signatures = Vec::new();
        for signer in &self.signers {
            signatures.push(signer.sign(data)?);
        }
        Ok(signatures)
    }

    /// Verify with threshold
    pub fn verify(&self, data: &[u8], signatures: &[Signature], verification_keys: &[VerificationKey]) -> Result<()> {
        let mut valid_count = 0;
        
        for sig in signatures {
            for key in verification_keys {
                if key.verify(data, sig).is_ok() {
                    valid_count += 1;
                    break;
                }
            }
        }

        if valid_count >= self.threshold {
            Ok(())
        } else {
            Err(Error::InvalidSignature(format!(
                "Insufficient valid signatures: {}/{} required",
                valid_count, self.threshold
            )))
        }
    }
}

/// Key store for managing signing keys
pub struct KeyStore {
    signing_keys: HashMap<String, SigningKey>,
    verification_keys: HashMap<String, VerificationKey>,
    default_signer: Option<String>,
}

impl KeyStore {
    pub fn new() -> Self {
        Self {
            signing_keys: HashMap::new(),
            verification_keys: HashMap::new(),
            default_signer: None,
        }
    }

    pub fn add_signing_key(&mut self, name: String, key: SigningKey) {
        self.signing_keys.insert(name.clone(), key);
        if self.default_signer.is_none() {
            self.default_signer = Some(name);
        }
    }

    pub fn add_verification_key(&mut self, name: String, key: VerificationKey) {
        self.verification_keys.insert(name, key);
    }

    pub fn get_signing_key(&self, name: &str) -> Option<&SigningKey> {
        self.signing_keys.get(name)
    }

    pub fn get_verification_key(&self, name: &str) -> Option<&VerificationKey> {
        self.verification_keys.get(name)
    }

    pub fn get_default_signer(&self) -> Option<&SigningKey> {
        self.default_signer.as_ref().and_then(|n| self.signing_keys.get(n))
    }

    pub fn set_default_signer(&mut self, name: &str) -> Result<()> {
        if self.signing_keys.contains_key(name) {
            self.default_signer = Some(name.to_string());
            Ok(())
        } else {
            Err(Error::NotFound(format!("Signing key not found: {}", name)))
        }
    }

    pub fn list_signing_keys(&self) -> Vec<String> {
        self.signing_keys.keys().cloned().collect()
    }

    pub fn list_verification_keys(&self) -> Vec<String> {
        self.verification_keys.keys().cloned().collect()
    }

    pub fn create_index_signer(&self, name: &str) -> Result<IndexSigner> {
        let signing_key = self.signing_keys.get(name)
            .ok_or_else(|| Error::NotFound(format!("Signing key not found: {}", name)))?
            .clone();
        
        let mut signer = IndexSigner::new(signing_key);
        
        // Add all verification keys
        for (_, vk) in &self.verification_keys {
            signer.add_verification_key(vk.clone());
        }
        
        Ok(signer)
    }
}

impl Default for KeyStore {
    fn default() -> Self {
        Self::new()
    }
}