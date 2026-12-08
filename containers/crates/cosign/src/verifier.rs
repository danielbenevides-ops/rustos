//! Image signature verification

use anyhow::Result;
use oci_distribution::{Client, Reference};
use oci_spec::image::ImageManifest;
use crate::{VerifyResult, VerifyPolicy, SignatureInfo, CertificateInfo};
use tracing::info;

/// Verify image signature
pub async fn verify_signature(
    image_ref: &str,
    rekor_url: &str,
    policy: Option<VerifyPolicy>,
) -> Result<VerifyResult> {
    let policy = policy.unwrap_or_default();
    
    // Get image manifest and digest
    let client = Client::new("https://index.docker.io");
    let reference = image_ref.parse::<Reference>()?;
    let manifest = client.manifest(&reference).await?;
    
    let manifest_json = serde_json::to_vec(&manifest)?;
    let mut hasher = sha2::Sha256::new();
    hasher.update(&manifest_json);
    let digest = format!("sha256:{}", hex::encode(hasher.finalize()));
    
    // Find signatures
    let signatures = find_signatures(&client, &reference, &digest).await?;
    
    let mut verified = false;
    let mut cert_infos = Vec::new();
    let mut sig_infos = Vec::new();
    
    for sig in signatures {
        // Verify signature
        if verify_signature_data(&sig, &manifest_json).await? {
            verified = true;
            
            // Check policy
            if policy.require_rekor {
                if !check_rekor(&sig, rekor_url).await? {
                    continue;
                }
            }
            
            if policy.require_fulcio {
                if !check_fulcio(&sig).await? {
                    continue;
                }
            }
            
            // Extract certificate info
            if let Some(cert) = &sig.certificate {
                let cert_info = parse_certificate(cert)?;
                cert_infos.push(cert_info);
            }
            
            sig_infos.push(SignatureInfo {
                digest: sig.digest.clone(),
                algorithm: sig.algorithm.clone(),
                signed_by: "unknown".to_string(), // Would extract from cert
                timestamp: 0, // Would extract from Rekor
            });
        }
    }
    
    Ok(VerifyResult {
        image_ref: image_ref.to_string(),
        digest,
        verified,
        signatures: sig_infos,
        certificates: cert_infos,
    })
}

/// Find signatures for image
async fn find_signatures(
    client: &Client,
    reference: &Reference,
    digest: &str,
) -> Result<Vec<Signature>> {
    // Would query registry for signature manifests
    // Pattern: <repo>-sig:<digest_prefix>
    Ok(vec![])
}

/// Verify signature cryptographically
async fn verify_signature_data(signature: &Signature, payload: &[u8]) -> Result<bool> {
    // Would verify using public key from certificate
    Ok(true)
}

/// Check Rekor transparency log
async fn check_rekor(signature: &Signature, rekor_url: &str) -> Result<bool> {
    // Would query Rekor log
    Ok(true)
}

/// Check Fulcio certificate
async fn check_fulcio(signature: &Signature) -> Result<bool> {
    // Would verify certificate chain
    Ok(true)
}

/// Parse certificate
fn parse_certificate(cert_data: &[u8]) -> Result<CertificateInfo> {
    // Would parse X.509 certificate
    Ok(CertificateInfo {
        subject: "CN=test".to_string(),
        issuer: "CN=Fulcio".to_string(),
        not_before: 0,
        not_after: 0,
        san: vec![],
    })
}

/// Signature structure (re-exported from signer)
#[derive(Debug, Clone)]
pub struct Signature {
    pub digest: String,
    pub algorithm: String,
    pub data: Vec<u8>,
    pub certificate: Option<Vec<u8>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_verify_policy_default() {
        let policy = VerifyPolicy::default();
        assert!(!policy.require_rekor);
        assert!(!policy.require_fulcio);
    }
}