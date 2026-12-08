#!/usr/bin/env rust
//! Image Signing with Cosign and Notation
//! Supports keyless signing, key-based signing, and signature verification

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use serde::{Deserialize, Serialize};
use anyhow::{Result, Context};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignOptions {
    pub image: String,
    pub keyless: bool,
    pub key_path: Option<PathBuf>,
    pub password: Option<String>,
    pub annotations: HashMap<String, String>,
    pub tlog_upload: bool,
    pub registry: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerifyOptions {
    pub image: String,
    pub key_path: Option<PathBuf>,
    pub certificate_path: Option<PathBuf>,
    pub certificate_identity: Option<String>,
    pub certificate_oidc_issuer: Option<String>,
    pub check_tlog: bool,
    pub policy_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignatureResult {
    pub image: String,
    pub digest: String,
    pub signatures: Vec<SignatureInfo>,
    pub signed_at: String,
    pub signer: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignatureInfo {
    pub signature: String,
    pub certificate: Option<String>,
    pub chain: Option<Vec<String>>,
    pub annotations: HashMap<String, String>,
    pub media_type: String,
}

pub struct CosignSigner {
    cache_dir: PathBuf,
}

impl CosignSigner {
    pub fn new(cache_dir: PathBuf) -> Self {
        Self { cache_dir }
    }

    pub fn sign(&self, options: SignOptions) -> Result<SignatureResult> {
        let mut cmd = Command::new("cosign");
        cmd.arg("sign");

        if options.keyless {
            cmd.args(["--yes"]);
        } else if let Some(key) = &options.key_path {
            cmd.args(["--key", key.to_str().unwrap()]);
            if let Some(pass) = &options.password {
                cmd.env("COSIGN_PASSWORD", pass);
            }
        } else {
            anyhow::bail!("Either keyless or key_path must be provided");
        }

        for (k, v) in &options.annotations {
            cmd.args(["--annotation", &format!("{}={}", k, v)]);
        }

        if !options.tlog_upload {
            cmd.args(["--tlog-upload=false"]);
        }

        if let Some(reg) = &options.registry {
            cmd.env("COSIGN_REPOSITORY", reg);
        }

        cmd.arg(&options.image);

        let output = cmd.output().context("Failed to run cosign sign")?;
        if !output.status.success() {
            anyhow::bail!("cosign sign failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        self.get_signatures(&options.image)
    }

    pub fn sign_keyless(&self, image: &str, annotations: HashMap<String, String>) -> Result<SignatureResult> {
        self.sign(SignOptions {
            image: image.to_string(),
            keyless: true,
            key_path: None,
            password: None,
            annotations,
            tlog_upload: true,
            registry: None,
        })
    }

    pub fn sign_with_key(&self, image: &str, key_path: &Path, password: Option<String>, annotations: HashMap<String, String>) -> Result<SignatureResult> {
        self.sign(SignOptions {
            image: image.to_string(),
            keyless: false,
            key_path: Some(key_path.to_path_buf()),
            password,
            annotations,
            tlog_upload: true,
            registry: None,
        })
    }

    pub fn verify(&self, options: VerifyOptions) -> Result<VerificationResult> {
        let mut cmd = Command::new("cosign");
        cmd.arg("verify");

        if let Some(key) = &options.key_path {
            cmd.args(["--key", key.to_str().unwrap()]);
        } else if let Some(cert) = &options.certificate_path {
            cmd.args(["--certificate", cert.to_str().unwrap()]);
        } else if let Some(identity) = &options.certificate_identity {
            cmd.args(["--certificate-identity", identity]);
            if let Some(issuer) = &options.certificate_oidc_issuer {
                cmd.args(["--certificate-oidc-issuer", issuer]);
            }
        }

        if options.check_tlog {
            cmd.args(["--check-claims=false"]);
        } else {
            cmd.args(["--check-claims=true"]);
        }

        if let Some(policy) = &options.policy_path {
            cmd.args(["--policy", policy.to_str().unwrap()]);
        }

        cmd.arg(&options.image);

        let output = cmd.output().context("Failed to run cosign verify")?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);

        let verified = output.status.success();
        
        let signatures = if verified {
            self.get_signatures(&options.image)?.signatures
        } else {
            vec![]
        };

        Ok(VerificationResult {
            image: options.image,
            verified,
            signatures,
            errors: if !verified { vec![stderr.to_string()] } else { vec![] },
            checked_at: chrono::Utc::now().to_rfc3339(),
        })
    }

    pub fn verify_keyless(&self, image: &str, identity: &str, issuer: &str) -> Result<VerificationResult> {
        self.verify(VerifyOptions {
            image: image.to_string(),
            key_path: None,
            certificate_path: None,
            certificate_identity: Some(identity.to_string()),
            certificate_oidc_issuer: Some(issuer.to_string()),
            check_tlog: true,
            policy_path: None,
        })
    }

    pub fn get_signatures(&self, image: &str) -> Result<SignatureResult> {
        let mut cmd = Command::new("cosign");
        cmd.args(["verify", "--output", "json", image]);
        
        let output = cmd.output().context("Failed to get signatures")?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        
        if output.status.success() {
            let sigs: Vec<serde_json::Value> = serde_json::from_str(&stdout)?;
            let signatures = sigs.into_iter().map(|s| SignatureInfo {
                signature: s["signature"].as_str().unwrap_or("").to_string(),
                certificate: s["certificate"].as_str().map(|s| s.to_string()),
                chain: s["chain"].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect()),
                annotations: s["annotations"].as_object().map(|o| o.iter().map(|(k,v)| (k.clone(), v.as_str().unwrap_or("").to_string())).collect()).unwrap_or_default(),
                media_type: s["mediaType"].as_str().unwrap_or("application/vnd.dev.cosign.simplesigning.v1+json").to_string(),
            }).collect();

            let digest = self.get_image_digest(image)?;
            
            Ok(SignatureResult {
                image: image.to_string(),
                digest,
                signatures,
                signed_at: chrono::Utc::now().to_rfc3339(),
                signer: None,
            })
        } else {
            anyhow::bail!("Failed to verify: {}", stdout)
        }
    }

    fn get_image_digest(&self, image: &str) -> Result<String> {
        let mut cmd = Command::new("docker");
        cmd.args(["inspect", "--format", "{{.Id}}", image]);
        let output = cmd.output()?;
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }

    pub fn generate_keypair(&self, output_dir: &Path) -> Result<(PathBuf, PathBuf)> {
        let private_key = output_dir.join("cosign.key");
        let public_key = output_dir.join("cosign.pub");

        let mut cmd = Command::new("cosign");
        cmd.args(["generate-key-pair", "--output-key-prefix", output_dir.to_str().unwrap()]);
        
        let output = cmd.output().context("Failed to generate keypair")?;
        if !output.status.success() {
            anyhow::bail!("Key generation failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok((private_key, public_key))
    }

    pub fn attach_sbom(&self, image: &str, sbom_path: &Path, keyless: bool, key: Option<&Path>) -> Result<()> {
        let mut cmd = Command::new("cosign");
        cmd.args(["attach", "sbom", "--sbom", sbom_path.to_str().unwrap()]);

        if keyless {
            cmd.args(["--yes"]);
        } else if let Some(k) = key {
            cmd.args(["--key", k.to_str().unwrap()]);
        }

        cmd.arg(image);

        let output = cmd.output().context("Failed to attach SBOM")?;
        if !output.status.success() {
            anyhow::bail!("SBOM attachment failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }

    pub fn attach_signature(&self, image: &str, signature_path: &Path, certificate_path: Option<&Path>) -> Result<()> {
        let mut cmd = Command::new("cosign");
        cmd.args(["attach", "signature", "--signature", signature_path.to_str().unwrap()]);
        
        if let Some(cert) = certificate_path {
            cmd.args(["--certificate", cert.to_str().unwrap()]);
        }

        cmd.arg(image);

        let output = cmd.output().context("Failed to attach signature")?;
        if !output.status.success() {
            anyhow::bail!("Signature attachment failed: {}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerificationResult {
    pub image: String,
    pub verified: bool,
    pub signatures: Vec<SignatureInfo>,
    pub errors: Vec<String>,
    pub checked_at: String,
}

pub struct NotationSigner {
    cache_dir: PathBuf,
}

impl NotationSigner {
    pub fn new(cache_dir: PathBuf) -> Self {
        Self { cache_dir }
    }

    pub fn sign(&self, image: &str, plugin: &str, key_id: &str) -> Result<NotationSignature> {
        let mut cmd = Command::new("notation");
        cmd.args(["sign", "--plugin", plugin, "--id", key_id, image]);
        
        let output = cmd.output().context("Failed to run notation sign")?;
        if !output.status.success() {
            anyhow::bail!("Notation sign failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(NotationSignature {
            image: image.to_string(),
            plugin: plugin.to_string(),
            key_id: key_id.to_string(),
            signed_at: chrono::Utc::now().to_rfc3339(),
        })
    }

    pub fn verify(&self, image: &str, trust_policy: &Path) -> Result<NotationVerification> {
        let mut cmd = Command::new("notation");
        cmd.args(["verify", "--trust-policy", trust_policy.to_str().unwrap(), image]);
        
        let output = cmd.output().context("Failed to run notation verify")?;
        let verified = output.status.success();
        
        Ok(NotationVerification {
            image: image.to_string(),
            verified,
            checked_at: chrono::Utc::now().to_rfc3339(),
            output: String::from_utf8_lossy(&output.stdout).to_string(),
        })
    }

    pub fn list_keys(&self, plugin: &str) -> Result<Vec<NotationKey>> {
        let mut cmd = Command::new("notation");
        cmd.args(["key", "list", "--plugin", plugin, "--output", "json"]);
        
        let output = cmd.output().context("Failed to list keys")?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let keys: Vec<NotationKey> = serde_json::from_str(&stdout)?;
        Ok(keys)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotationSignature {
    pub image: String,
    pub plugin: String,
    pub key_id: String,
    pub signed_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotationVerification {
    pub image: String,
    pub verified: bool,
    pub checked_at: String,
    pub output: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotationKey {
    pub name: String,
    pub id: String,
    pub plugin: String,
}

pub struct SigstoreClient {
    cache_dir: PathBuf,
}

impl SigstoreClient {
    pub fn new(cache_dir: PathBuf) -> Self {
        Self { cache_dir }
    }

    pub fn get_public_key(&self, identity: &str, issuer: &str) -> Result<String> {
        let mut cmd = Command::new("cosign");
        cmd.args(["verify-blob", "--certificate-identity", identity, "--certificate-oidc-issuer", issuer, "--output-file", "/dev/stdout"]);
        
        let output = cmd.output()?;
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }

    pub fn download_tlog_entries(&self, image: &str) -> Result<Vec<TlogEntry>> {
        let mut cmd = Command::new("cosign");
        cmd.args(["download-tlog", image]);
        
        let output = cmd.output()?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let entries: Vec<TlogEntry> = serde_json::from_str(&stdout)?;
        Ok(entries)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TlogEntry {
    pub log_index: u64,
    pub log_id: String,
    pub integrated_time: u64,
    pub canonicalized_body: String,
}

pub fn create_signing_policy(output: &Path) -> Result<()> {
    let policy = r#"{
  "version": "0.1.0",
  "trustPolicies": [
    {
      "name": "rustos-images",
      "registryScopes": ["*"],
      "signatureVerification": {
        "level": "strict"
      },
      "trustIdentities": [
        {
          "type": "fulcio",
          "identity": "https://github.com/rustos",
          "issuer": "https://token.actions.githubusercontent.com"
        }
      ]
    }
  ]
}"#;
    
    std::fs::write(output, policy)?;
    Ok(())
}

pub fn create_cosign_yaml(output: &Path, images: &[String]) -> Result<()> {
    let mut content = String::from("# Cosign configuration\n");
    content.push_str("images:\n");
    for img in images {
        content.push_str(&format!("  - {}\n", img));
    }
    content.push_str("\nannotations:\n");
    content.push_str("  io.github.rustos.builder: oci-builder\n");
    content.push_str("  io.github.rustos.version: \"0.1.0\"\n");
    
    std::fs::write(output, content)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sign_options() {
        let opts = SignOptions {
            image: "test:latest".to_string(),
            keyless: true,
            key_path: None,
            password: None,
            annotations: HashMap::new(),
            tlog_upload: true,
            registry: None,
        };
        assert!(opts.keyless);
    }

    #[test]
    fn test_verification_result() {
        let result = VerificationResult {
            image: "test:latest".to_string(),
            verified: true,
            signatures: vec![],
            errors: vec![],
            checked_at: chrono::Utc::now().to_rfc3339(),
        };
        assert!(result.verified);
    }
}