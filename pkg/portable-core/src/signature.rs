//! Cryptographic signatures for package verification.

use std::fmt;
use serde::{Deserialize, Serialize};
use crate::{Error, Result, Hash, HashAlgorithm};
use ed25519_dalek::{Signature as Ed25519Signature, SigningKey as Ed25519SigningKey, VerifyingKey as Ed25519VerifyingKey, Signer, Verifier};
use ring::signature::{Ed25519KeyPair, KeyPair as RingKeyPair, UnparsedPublicKey, ED25519};
use p256::ecdsa::{Signature as P256Signature, SigningKey as P256SigningKey, VerifyingKey as P256VerifyingKey, signature::{Signer as P256Signer, Verifier as P256Verifier}};
use pkcs8::{EncodePrivateKey, EncodePublicKey, LineEnding, PrivateKeyInfo, SubjectPublicKeyInfo};
use spki::SubjectPublicKeyInfoOwned;
use zeroize::Zeroize;

/// Signature algorithm
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SignatureAlgorithm {
    /// Ed25519 (recommended)
    Ed25519,
    /// ECDSA P-256
    EcdsaP256,
    /// RSA-PSS with SHA-256
    RsaPssSha256,
    /// RSA-PKCS1v15 with SHA-256
    RsaPkcs1Sha256,
}

impl SignatureAlgorithm {
    /// Get the algorithm name
    pub fn name(&self) -> &'static str {
        match self {
            SignatureAlgorithm::Ed25519 => "Ed25519",
            SignatureAlgorithm::EcdsaP256 => "ECDSA-P256",
            SignatureAlgorithm::RsaPssSha256 => "RSA-PSS-SHA256",
            SignatureAlgorithm::RsaPkcs1Sha256 => "RSA-PKCS1-SHA256",
        }
    }

    /// Get the key size in bits
    pub fn key_size(&self) -> usize {
        match self {
            SignatureAlgorithm::Ed25519 => 256,
            SignatureAlgorithm::EcdsaP256 => 256,
            SignatureAlgorithm::RsaPssSha256 => 2048,
            SignatureAlgorithm::RsaPkcs1Sha256 => 2048,
        }
    }

    /// Get the signature size in bytes
    pub fn signature_size(&self) -> usize {
        match self {
            SignatureAlgorithm::Ed25519 => 64,
            SignatureAlgorithm::EcdsaP256 => 64,
            SignatureAlgorithm::RsaPssSha256 => 256,
            SignatureAlgorithm::RsaPkcs1Sha256 => 256,
        }
    }
}

impl Default for SignatureAlgorithm {
    fn default() -> Self {
        SignatureAlgorithm::Ed25519
    }
}

/// Digital signature
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Signature {
    /// Signature algorithm
    pub algorithm: SignatureAlgorithm,
    /// Signature bytes
    pub signature: Vec<u8>,
    /// Public key used for verification (optional, for self-contained signatures)
    pub public_key: Option<Vec<u8>>,
    /// Key ID / fingerprint
    pub key_id: Option<String>,
    /// Timestamp of signature creation
    pub timestamp: Option<i64>,
    /// Additional metadata
    #[serde(default)]
    pub metadata: std::collections::HashMap<String, String>,
}

impl Signature {
    /// Create a new signature
    pub fn new(algorithm: SignatureAlgorithm, signature: Vec<u8>) -> Self {
        Self {
            algorithm,
            signature,
            public_key: None,
            key_id: None,
            timestamp: Some(chrono::Utc::now().timestamp()),
            metadata: std::collections::HashMap::new(),
        }
    }

    /// Create an Ed25519 signature
    pub fn ed25519(signature: Vec<u8>) -> Self {
        Self::new(SignatureAlgorithm::Ed25519, signature)
    }

    /// Create an ECDSA P-256 signature
    pub fn ecdsa_p256(signature: Vec<u8>) -> Self {
        Self::new(SignatureAlgorithm::EcdsaP256, signature)
    }

    /// Set the public key
    pub fn with_public_key(mut self, key: Vec<u8>) -> Self {
        self.public_key = Some(key);
        self
    }

    /// Set the key ID
    pub fn with_key_id(mut self, key_id: String) -> Self {
        self.key_id = Some(key_id);
        self
    }

    /// Set the timestamp
    pub fn with_timestamp(mut self, timestamp: i64) -> Self {
        self.timestamp = Some(timestamp);
        self
    }

    /// Add metadata
    pub fn with_metadata(mut self, key: String, value: String) -> Self {
        self.metadata.insert(key, value);
        self
    }

    /// Verify this signature against data
    pub fn verify(&self, data: &[u8], policy: &VerificationPolicy) -> Result<()> {
        // Check algorithm is allowed
        if !policy.allowed_algorithms.contains(&self.algorithm) {
            return Err(Error::signature_verification(format!(
                "Algorithm {} not allowed by policy",
                self.algorithm.name()
            )));
        }

        // Get public key
        let public_key = self.public_key.as_ref()
            .ok_or_else(|| Error::signature_verification("No public key provided"))?;

        // Verify based on algorithm
        match self.algorithm {
            SignatureAlgorithm::Ed25519 => self.verify_ed25519(data, public_key),
            SignatureAlgorithm::EcdsaP256 => self.verify_ecdsa_p256(data, public_key),
            SignatureAlgorithm::RsaPssSha256 => self.verify_rsa_pss(data, public_key),
            SignatureAlgorithm::RsaPkcs1Sha256 => self.verify_rsa_pkcs1(data, public_key),
        }
    }

    /// Verify Ed25519 signature
    fn verify_ed25519(&self, data: &[u8], public_key: &[u8]) -> Result<()> {
        if public_key.len() != 32 {
            return Err(Error::signature_verification("Invalid Ed25519 public key length"));
        }
        if self.signature.len() != 64 {
            return Err(Error::signature_verification("Invalid Ed25519 signature length"));
        }

        let verifying_key = Ed25519VerifyingKey::from_bytes(public_key.try_into().unwrap())
            .map_err(|e| Error::signature_verification(format!("Invalid public key: {}", e)))?;
        let signature = Ed25519Signature::from_bytes(self.signature.as_slice().try_into().unwrap());

        verifying_key.verify(data, &signature)
            .map_err(|e| Error::signature_verification(format!("Verification failed: {}", e)))?;

        Ok(())
    }

    /// Verify ECDSA P-256 signature
    fn verify_ecdsa_p256(&self, data: &[u8], public_key: &[u8]) -> Result<()> {
        let verifying_key = P256VerifyingKey::from_sec1_bytes(public_key)
            .map_err(|e| Error::signature_verification(format!("Invalid public key: {}", e)))?;
        let signature = P256Signature::from_der(&self.signature)
            .map_err(|e| Error::signature_verification(format!("Invalid signature format: {}", e)))?;

        verifying_key.verify(data, &signature)
            .map_err(|e| Error::signature_verification(format!("Verification failed: {}", e)))?;

        Ok(())
    }

    /// Verify RSA-PSS signature
    fn verify_rsa_pss(&self, _data: &[u8], _public_key: &[u8]) -> Result<()> {
        Err(Error::Unsupported("RSA-PSS verification not yet implemented".into()))
    }

    /// Verify RSA-PKCS1v15 signature
    fn verify_rsa_pkcs1(&self, _data: &[u8], _public_key: &[u8]) -> Result<()> {
        Err(Error::Unsupported("RSA-PKCS1v15 verification not yet implemented".into()))
    }

    /// Get signature as hex string
    pub fn to_hex(&self) -> String {
        hex::encode(&self.signature)
    }

    /// Get key fingerprint
    pub fn fingerprint(&self) -> String {
        if let Some(pk) = &self.public_key {
            let hash = Hash::compute(pk, HashAlgorithm::Sha256);
            hash.to_hex()[..16].to_string()
        } else if let Some(kid) = &self.key_id {
            kid.clone()
        } else {
            "unknown".to_string()
        }
    }
}

/// Public key wrapper
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicKey {
    /// Key algorithm
    pub algorithm: SignatureAlgorithm,
    /// Key bytes (format depends on algorithm)
    pub key: Vec<u8>,
    /// Key ID / fingerprint
    pub key_id: String,
    /// Key creation timestamp
    pub created: i64,
    /// Key expiration timestamp (optional)
    pub expires: Option<i64>,
    /// Key usage flags
    pub usage: KeyUsage,
}

impl PublicKey {
    /// Create a new public key
    pub fn new(algorithm: SignatureAlgorithm, key: Vec<u8>) -> Self {
        let hash = Hash::compute(&key, HashAlgorithm::Sha256);
        let key_id = hash.to_hex()[..16].to_string();
        Self {
            algorithm,
            key,
            key_id,
            created: chrono::Utc::now().timestamp(),
            expires: None,
            usage: KeyUsage::default(),
        }
    }

    /// Create from PEM
    pub fn from_pem(pem: &str) -> Result<Self> {
        // Parse PEM and extract key
        Err(Error::Unsupported("PEM parsing not yet implemented".into()))
    }

    /// Export to PEM
    pub fn to_pem(&self) -> Result<String> {
        Err(Error::Unsupported("PEM export not yet implemented".into()))
    }

    /// Verify a signature
    pub fn verify(&self, data: &[u8], signature: &Signature) -> Result<()> {
        signature.verify(data, &VerificationPolicy::default())
    }

    /// Check if key is expired
    pub fn is_expired(&self) -> bool {
        self.expires.map_or(false, |exp| exp < chrono::Utc::now().timestamp())
    }
}

/// Private key wrapper
#[derive(Debug, Clone)]
pub struct PrivateKey {
    /// Key algorithm
    pub algorithm: SignatureAlgorithm,
    /// Key bytes (format depends on algorithm)
    key: Vec<u8>,
    /// Key ID / fingerprint
    pub key_id: String,
    /// Key creation timestamp
    pub created: i64,
    /// Key expiration timestamp (optional)
    pub expires: Option<i64>,
}

impl PrivateKey {
    /// Generate a new Ed25519 key pair
    pub fn generate_ed25519() -> Result<KeyPair> {
        use rand::rngs::OsRng;
        let signing_key = Ed25519SigningKey::generate(&mut OsRng);
        let verifying_key = signing_key.verifying_key();
        
        let private = PrivateKey {
            algorithm: SignatureAlgorithm::Ed25519,
            key: signing_key.to_bytes().to_vec(),
            key_id: Hash::compute(verifying_key.as_bytes(), HashAlgorithm::Sha256).to_hex()[..16].to_string(),
            created: chrono::Utc::now().timestamp(),
            expires: None,
        };
        
        let public = PublicKey {
            algorithm: SignatureAlgorithm::Ed25519,
            key: verifying_key.as_bytes().to_vec(),
            key_id: private.key_id.clone(),
            created: private.created,
            expires: None,
            usage: KeyUsage::default(),
        };
        
        Ok(KeyPair { private, public })
    }

    /// Generate a new ECDSA P-256 key pair
    pub fn generate_ecdsa_p256() -> Result<KeyPair> {
        use rand::rngs::OsRng;
        let signing_key = P256SigningKey::random(&mut OsRng);
        let verifying_key = signing_key.verifying_key();
        
        let private = PrivateKey {
            algorithm: SignatureAlgorithm::EcdsaP256,
            key: signing_key.to_bytes().to_vec(),
            key_id: Hash::compute(verifying_key.to_sec1_bytes().as_slice(), HashAlgorithm::Sha256).to_hex()[..16].to_string(),
            created: chrono::Utc::now().timestamp(),
            expires: None,
        };
        
        let public = PublicKey {
            algorithm: SignatureAlgorithm::EcdsaP256,
            key: verifying_key.to_sec1_bytes().to_vec(),
            key_id: private.key_id.clone(),
            created: private.created,
            expires: None,
            usage: KeyUsage::default(),
        };
        
        Ok(KeyPair { private, public })
    }

    /// Load private key from PKCS#8 DER
    pub fn from_pkcs8_der(der: &[u8], algorithm: SignatureAlgorithm) -> Result<Self> {
        let key_info = PrivateKeyInfo::try_from(der)
            .map_err(|e| Error::KeyError(format!("Invalid PKCS#8: {}", e)))?;
        
        let key_id = Hash::compute(key_info.private_key, HashAlgorithm::Sha256).to_hex()[..16].to_string();
        
        Ok(Self {
            algorithm,
            key: key_info.private_key.to_vec(),
            key_id,
            created: chrono::Utc::now().timestamp(),
            expires: None,
        })
    }

    /// Export private key to PKCS#8 DER
    pub fn to_pkcs8_der(&self) -> Result<Vec<u8>> {
        let key_info = PrivateKeyInfo::new(self.algorithm.into(), &self.key);
        key_info.to_der()
            .map_err(|e| Error::KeyError(format!("Failed to encode PKCS#8: {}", e)))
    }

    /// Sign data
    pub fn sign(&self, data: &[u8]) -> Result<Signature> {
        match self.algorithm {
            SignatureAlgorithm::Ed25519 => self.sign_ed25519(data),
            SignatureAlgorithm::EcdsaP256 => self.sign_ecdsa_p256(data),
            SignatureAlgorithm::RsaPssSha256 => Err(Error::Unsupported("RSA-PSS signing not implemented".into())),
            SignatureAlgorithm::RsaPkcs1Sha256 => Err(Error::Unsupported("RSA-PKCS1v15 signing not implemented".into())),
        }
    }

    /// Sign with Ed25519
    fn sign_ed25519(&self, data: &[u8]) -> Result<Signature> {
        if self.key.len() != 32 {
            return Err(Error::KeyError("Invalid Ed25519 private key length".into()));
        }
        
        let signing_key = Ed25519SigningKey::from_bytes(self.key.as_slice().try_into().unwrap());
        let signature = signing_key.sign(data);
        
        Ok(Signature::ed25519(signature.to_bytes().to_vec()))
    }

    /// Sign with ECDSA P-256
    fn sign_ecdsa_p256(&self, data: &[u8]) -> Result<Signature> {
        let signing_key = P256SigningKey::from_bytes(self.key.as_slice().into())
            .map_err(|e| Error::KeyError(format!("Invalid ECDSA private key: {}", e)))?;
        
        let signature: P256Signature = signing_key.sign(data);
        
        Ok(Signature::ecdsa_p256(signature.to_der().as_bytes().to_vec()))
    }

    /// Get the corresponding public key
    pub fn public_key(&self) -> Result<PublicKey> {
        match self.algorithm {
            SignatureAlgorithm::Ed25519 => {
                let signing_key = Ed25519SigningKey::from_bytes(self.key.as_slice().try_into().unwrap());
                let verifying_key = signing_key.verifying_key();
                Ok(PublicKey::new(SignatureAlgorithm::Ed25519, verifying_key.as_bytes().to_vec()))
            }
            SignatureAlgorithm::EcdsaP256 => {
                let signing_key = P256SigningKey::from_bytes(self.key.as_slice().into())
                    .map_err(|e| Error::KeyError(format!("Invalid ECDSA private key: {}", e)))?;
                let verifying_key = signing_key.verifying_key();
                Ok(PublicKey::new(SignatureAlgorithm::EcdsaP256, verifying_key.to_sec1_bytes().to_vec()))
            }
            _ => Err(Error::Unsupported("Algorithm not supported".into())),
        }
    }
}

impl Drop for PrivateKey {
    fn drop(&mut self) {
        self.key.zeroize();
    }
}

/// Key pair (private + public)
#[derive(Debug, Clone)]
pub struct KeyPair {
    /// Private key
    pub private: PrivateKey,
    /// Public key
    pub public: PublicKey,
}

impl KeyPair {
    /// Generate Ed25519 key pair
    pub fn generate_ed25519() -> Result<Self> {
        PrivateKey::generate_ed25519()
    }

    /// Generate ECDSA P-256 key pair
    pub fn generate_ecdsa_p256() -> Result<Self> {
        PrivateKey::generate_ecdsa_p256()
    }

    /// Sign data
    pub fn sign(&self, data: &[u8]) -> Result<Signature> {
        self.private.sign(data)
    }
}

/// Key usage flags
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyUsage {
    /// Can sign packages
    pub sign: bool,
    /// Can verify signatures
    pub verify: bool,
    /// Can encrypt
    pub encrypt: bool,
    /// Can decrypt
    pub decrypt: bool,
    /// Can derive keys
    pub derive: bool,
}

impl Default for KeyUsage {
    fn default() -> Self {
        Self {
            sign: true,
            verify: true,
            encrypt: false,
            decrypt: false,
            derive: false,
        }
    }
}

/// Signed data container
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignedData<T> {
    /// The actual data
    pub data: T,
    /// Signature
    pub signature: Signature,
}

impl<T> SignedData<T> {
    /// Create new signed data
    pub fn new(data: T, signature: Signature) -> Self {
        Self { data, signature }
    }

    /// Verify the signature
    pub fn verify(&self, policy: &VerificationPolicy) -> Result<()>
    where
        T: serde::Serialize,
    {
        let data_bytes = serde_json::to_vec(&self.data)
            .map_err(|e| Error::Serialization(e))?;
        self.signature.verify(&data_bytes, policy)
    }
}

/// Verification policy
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerificationPolicy {
    /// Allowed signature algorithms
    pub allowed_algorithms: Vec<SignatureAlgorithm>,
    /// Required key IDs (if any)
    pub required_key_ids: Vec<String>,
    /// Minimum key size in bits
    pub min_key_size: usize,
    /// Maximum signature age in seconds (0 = no limit)
    pub max_age: u64,
    /// Require timestamp
    pub require_timestamp: bool,
    /// Trusted root keys
    pub trusted_keys: Vec<PublicKey>,
}

impl Default for VerificationPolicy {
    fn default() -> Self {
        Self {
            allowed_algorithms: vec![
                SignatureAlgorithm::Ed25519,
                SignatureAlgorithm::EcdsaP256,
            ],
            required_key_ids: Vec::new(),
            min_key_size: 256,
            max_age: 0,
            require_timestamp: false,
            trusted_keys: Vec::new(),
        }
    }
}

impl VerificationPolicy {
    /// Create a strict policy
    pub fn strict() -> Self {
        Self {
            allowed_algorithms: vec![SignatureAlgorithm::Ed25519],
            required_key_ids: Vec::new(),
            min_key_size: 256,
            max_age: 365 * 24 * 60 * 60, // 1 year
            require_timestamp: true,
            trusted_keys: Vec::new(),
        }
    }

    /// Create a permissive policy
    pub fn permissive() -> Self {
        Self {
            allowed_algorithms: vec![
                SignatureAlgorithm::Ed25519,
                SignatureAlgorithm::EcdsaP256,
                SignatureAlgorithm::RsaPssSha256,
                SignatureAlgorithm::RsaPkcs1Sha256,
            ],
            required_key_ids: Vec::new(),
            min_key_size: 1024,
            max_age: 0,
            require_timestamp: false,
            trusted_keys: Vec::new(),
        }
    }
}