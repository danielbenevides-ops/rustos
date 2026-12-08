//! Container Image Signing and Verification (cosign compatible)
//! Sign, verify, and attest container images

pub mod signer;
pub mod verifier;
pub mod keyless;
pub mod key;
pub mod attestation;
pub mod runit_integration;

use std::path::PathBuf;
use anyhow::Result;
use tracing::info;

/// Cosign client for signing/verification
pub struct CosignClient {
    registry: String,
    key_path: Option<PathBuf>,
    password: Option<String>,
    fulcio_url: String,
    rekor_url: String,
}

impl CosignClient {
    pub fn new(registry: &str) -> Self {
        Self {
            registry: registry.to_string(),
            key_path: None,
            password: None,
            fulcio_url: "https://fulcio.sigstore.dev".to_string(),
            rekor_url: "https://rekor.sigstore.dev".to_string(),
        }
    }

    pub fn with_key(mut self, key_path: PathBuf, password: Option<String>) -> Self {
        self.key_path = Some(key_path);
        self.password = password;
        self
    }

    pub fn with_fulcio(mut self, url: &str) -> Self {
        self.fulcio_url = url.to_string();
        self
    }

    pub fn with_rekor(mut self, url: &str) -> Self {
        self.rekor_url = url.to_string();
        self
    }

    /// Sign an image
    pub async fn sign(&self, image_ref: &str, annotations: Option<std::collections::HashMap<String, String>>) -> Result<SignResult> {
        info!("Signing image: {}", image_ref);

        if let Some(key_path) = &self.key_path {
            // Sign with local key
            signer::sign_with_key(image_ref, key_path, self.password.as_deref(), annotations).await
        } else {
            // Keyless signing
            keyless::sign_keyless(image_ref, &self.fulcio_url, &self.rekor_url, annotations).await
        }
    }

    /// Verify an image signature
    pub async fn verify(&self, image_ref: &str, policy: Option<VerifyPolicy>) -> Result<VerifyResult> {
        info!("Verifying image: {}", image_ref);
        
        verifier::verify_signature(image_ref, &self.rekor_url, policy).await
    }

    /// Attest image (SLSA provenance)
    pub async fn attest(&self, image_ref: &str, predicate_type: &str, predicate: &[u8]) -> Result<AttestationResult> {
        info!("Attesting image: {}", image_ref);
        
        attestation::create_attestation(image_ref, predicate_type, predicate, &self.fulcio_url, &self.rekor_url).await
    }

    /// Verify attestation
    pub async fn verify_attestation(&self, image_ref: &str, predicate_type: &str) -> Result<AttestationVerifyResult> {
        info!("Verifying attestation for: {}", image_ref);
        
        attestation::verify_attestation(image_ref, predicate_type, &self.rekor_url).await
    }

    /// Generate runit service for cosign
    pub fn generate_runit_service(&self) -> runit_integration::RunitService {
        runit_integration::create_cosign_service(&self.registry)
    }
}

/// Sign result
#[derive(Debug, Clone)]
pub struct SignResult {
    pub image_ref: String,
    pub digest: String,
    pub signature_digest: String,
    pub certificate: Option<String>,
    pub bundle_path: Option<PathBuf>,
}

/// Verify result
#[derive(Debug, Clone)]
pub struct VerifyResult {
    pub image_ref: String,
    pub digest: String,
    pub verified: bool,
    pub signatures: Vec<SignatureInfo>,
    pub certificates: Vec<CertificateInfo>,
}

/// Signature information
#[derive(Debug, Clone)]
pub struct SignatureInfo {
    pub digest: String,
    pub algorithm: String,
    pub signed_by: String,
    pub timestamp: u64,
}

/// Certificate information
#[derive(Debug, Clone)]
pub struct CertificateInfo {
    pub subject: String,
    pub issuer: String,
    pub not_before: u64,
    pub not_after: u64,
    pub san: Vec<String>,
}

/// Verification policy
#[derive(Debug, Clone, Default)]
pub struct VerifyPolicy {
    pub require_rekor: bool,
    pub require_fulcio: bool,
    pub allowed_issuers: Vec<String>,
    pub allowed_subjects: Vec<String>,
    pub max_age: Option<u64>,
}

/// Attestation result
#[derive(Debug, Clone)]
pub struct AttestationResult {
    pub image_ref: String,
    pub digest: String,
    pub attestation_digest: String,
    pub predicate_type: String,
}

/// Attestation verification result
#[derive(Debug, Clone)]
pub struct AttestationVerifyResult {
    pub image_ref: String,
    pub predicate_type: String,
    pub verified: bool,
    pub predicate: Option<Vec<u8>>,
    pub certificates: Vec<CertificateInfo>,
}

/// Re-export types
pub use signer::*;
pub use verifier::*;
pub use keyless::*;
pub use key::*;
pub use attestation::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_client_creation() {
        let client = CosignClient::new("registry.example.com");
        assert_eq!(client.registry, "registry.example.com");
    }
}