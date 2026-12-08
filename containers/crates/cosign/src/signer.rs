//! Image signing implementation

use anyhow::Result;
use std::path::Path;
use tracing::info;
use oci_distribution::{Client, Reference};
use oci_spec::image::ImageManifest;
use cosign::{Signer, KeyPair};
use sha2::{Sha256, Digest};
use serde::{Serialize, Deserialize};

/// Sign image with local key
pub async fn sign_with_key(
    image_ref: &str,
    key_path: &Path,
    password: Option<&str>,
    annotations: Option<std::collections::HashMap<String, String>>,
) -> Result<crate::SignResult> {
    // Load keypair
    let keypair = load_keypair(key_path, password)?;
    
    // Get image manifest
    let client = Client::new("https://index.docker.io");
    let reference = image_ref.parse::<Reference>()?;
    let manifest = client.manifest(&reference).await?;
    
    // Calculate image digest
    let manifest_json = serde_json::to_vec(&manifest)?;
    let mut hasher = Sha256::new();
    hasher.update(&manifest_json);
    let digest = format!("sha256:{}", hex::encode(hasher.finalize()));
    
    // Create signature payload
    let payload = SignaturePayload {
        critical: CriticalPayload {
            identity: None,
            image: DockerImageRef {
                registry: reference.registry().to_string(),
                repository: reference.repository().to_string(),
                digest: digest.clone(),
            },
            r#type: "cosign container image signature".to_string(),
        },
        optional: OptionalPayload {
            annotations: annotations.unwrap_or_default(),
        },
    };
    
    // Sign payload
    let signature = keypair.sign(&serde_json::to_vec(&payload)?)?;
    
    // Create signature manifest
    let sig_manifest = create_signature_manifest(&signature, &digest)?;
    
    // Push signature to registry
    let sig_ref = format!("{}-sig:{}", image_ref, &digest[7..19]);
    client.push_manifest(&sig_ref.parse()?, &sig_manifest).await?;
    
    info!("Signed image: {} with digest: {}", image_ref, digest);
    
    Ok(crate::SignResult {
        image_ref: image_ref.to_string(),
        digest,
        signature_digest: signature.digest.clone(),
        certificate: keypair.certificate().map(|c| pem::encode(&c)),
        bundle_path: None,
    })
}

/// Signature payload structure
#[derive(Debug, Serialize, Deserialize)]
struct SignaturePayload {
    critical: CriticalPayload,
    optional: OptionalPayload,
}

#[derive(Debug, Serialize, Deserialize)]
struct CriticalPayload {
    identity: Option<String>,
    image: DockerImageRef,
    r#type: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct DockerImageRef {
    registry: String,
    repository: String,
    digest: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct OptionalPayload {
    annotations: std::collections::HashMap<String, String>,
}

/// Create signature manifest
fn create_signature_manifest(signature: &Signature, image_digest: &str) -> Result<ImageManifest> {
    // Would create proper OCI manifest for signature
    Ok(ImageManifest::default())
}

/// Load keypair from file
fn load_keypair(key_path: &Path, password: Option<&str>) -> Result<KeyPair> {
    let pem_data = std::fs::read(key_path)?;
    
    // Parse PEM
    let pem = pem::parse(&pem_data)?;
    
    // Decrypt if password provided
    let key_data = if let Some(pwd) = password {
        // Would decrypt with password
        pem.contents
    } else {
        pem.contents
    };
    
    // Parse private key
    let keypair = if pem.tag.contains("RSA") {
        KeyPair::from_rsa_pkcs8(&key_data)?
    } else if pem.tag.contains("EC") {
        KeyPair::from_ec_pkcs8(&key_data)?
    } else {
        return Err(anyhow::anyhow!("Unsupported key type"));
    };
    
    Ok(keypair)
}

/// Signature structure
#[derive(Debug, Clone)]
pub struct Signature {
    pub digest: String,
    pub algorithm: String,
    pub data: Vec<u8>,
    pub certificate: Option<Vec<u8>>,
}

impl Signature {
    pub fn new(algorithm: &str, data: Vec<u8>) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(&data);
        Self {
            digest: format!("sha256:{}", hex::encode(hasher.finalize())),
            algorithm: algorithm.to_string(),
            data,
            certificate: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_signature_creation() {
        let sig = Signature::new("sha256", b"test".to_vec());
        assert!(sig.digest.starts_with("sha256:"));
    }
}