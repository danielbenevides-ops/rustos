//! Package verification.

use std::path::PathBuf;
use portable_core::{Error, Result, Hash, HashAlgorithm, Signature, PublicKey, VerificationPolicy};
use tokio::fs;

/// Verify options
#[derive(Debug, Clone)]
pub struct VerifyOptions {
    pub verify_hash: bool,
    pub verify_signature: bool,
    pub expected_hash: Option<Hash>,
    pub public_keys: Vec<PublicKey>,
    pub policy: VerificationPolicy,
}

impl Default for VerifyOptions {
    fn default() -> Self {
        Self {
            verify_hash: true,
            verify_signature: true,
            expected_hash: None,
            public_keys: Vec::new(),
            policy: VerificationPolicy::default(),
        }
    }
}

/// Verifier
pub struct Verifier {
    options: VerifyOptions,
}

impl Verifier {
    pub fn new(options: VerifyOptions) -> Self {
        Self { options }
    }

    /// Verify package file
    pub async fn verify_file(&self, path: &PathBuf) -> Result<()> {
        // Check file exists
        if !path.exists() {
            return Err(Error::NotFound(format!("File not found: {}", path.display())));
        }

        // Verify hash
        if self.options.verify_hash {
            self.verify_hash(path).await?;
        }

        // Verify signature
        if self.options.verify_signature {
            self.verify_signature(path).await?;
        }

        Ok(())
    }

    async fn verify_hash(&self, path: &PathBuf) -> Result<()> {
        let data = fs::read(path).await?;
        let computed = Hash::compute(&data, HashAlgorithm::Blake3);
        
        if let Some(expected) = &self.options.expected_hash {
            if computed != *expected {
                return Err(Error::checksum_mismatch(expected.to_hex(), computed.to_hex()));
            }
        }
        
        // Could also check against known hashes database
        Ok(())
    }

    async fn verify_signature(&self, path: &PathBuf) -> Result<()> {
        // This would extract and verify the package signature
        // For now, just check if signature file exists
        let sig_path = path.with_extension("sig");
        if sig_path.exists() {
            let sig_data = fs::read(&sig_path).await?;
            let signature: Signature = serde_json::from_slice(&sig_data)?;
            
            let data = fs::read(path).await?;
            
            for key in &self.options.public_keys {
                if key.verify(&data, &signature).is_ok() {
                    return Ok(());
                }
            }
            
            return Err(Error::SignatureVerification("No valid signature found".into()));
        }
        
        // No signature file found
        if self.options.policy.required_key_ids.is_empty() {
            Ok(())
        } else {
            Err(Error::SignatureVerification("Signature required but not found".into()))
        }
    }

    /// Verify package integrity after installation
    pub async fn verify_installed(&self, install_path: &PathBuf, manifest_path: &PathBuf) -> Result<()> {
        // Read manifest
        let manifest_data = fs::read(manifest_path).await?;
        let manifest: portable_core::Manifest = serde_json::from_slice(&manifest_data)?;
        
        // Verify each file
        for entry in manifest.all_entries() {
            let file_path = install_path.join(entry.path());
            
            if !file_path.exists() {
                return Err(Error::NotFound(format!("File missing: {}", file_path.display())));
            }
            
            if let Some(expected_hash) = entry.hash() {
                let data = fs::read(&file_path).await?;
                let computed = Hash::compute(&data, expected_hash.algorithm());
                
                if computed != expected_hash {
                    return Err(Error::checksum_mismatch(
                        expected_hash.to_hex(),
                        computed.to_hex(),
                    ));
                }
            }
        }
        
        Ok(())
    }
}