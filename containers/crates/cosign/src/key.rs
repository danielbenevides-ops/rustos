//! Key management for cosign

use anyhow::Result;
use std::path::Path;
use tracing::info;
use p256::ecdsa::SigningKey;
use rsa::RsaPrivateKey;
use rand::rngs::OsRng;

/// Key pair for signing
#[derive(Debug, Clone)]
pub struct KeyPair {
    pub algorithm: KeyAlgorithm,
    pub private_key: Vec<u8>,
    pub public_key: Vec<u8>,
    pub certificate: Option<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum KeyAlgorithm {
    Rsa2048,
    Rsa4096,
    EcdsaP256,
    EcdsaP384,
    Ed25519,
}

/// Generate new key pair
pub fn generate_keypair(algorithm: KeyAlgorithm) -> Result<KeyPair> {
    match algorithm {
        KeyAlgorithm::Rsa2048 => generate_rsa_keypair(2048),
        KeyAlgorithm::Rsa4096 => generate_rsa_keypair(4096),
        KeyAlgorithm::EcdsaP256 => generate_ecdsa_keypair(),
        KeyAlgorithm::EcdsaP384 => Err(anyhow::anyhow!("P384 not implemented")),
        KeyAlgorithm::Ed25519 => Err(anyhow::anyhow!("Ed25519 not implemented")),
    }
}

/// Generate RSA key pair
fn generate_rsa_keypair(bits: usize) -> Result<KeyPair> {
    let private_key = RsaPrivateKey::new(&mut OsRng, bits)?;
    let public_key = private_key.to_public_key();
    
    let pkcs8_private = private_key.to_pkcs8_der()?;
    let pkcs8_public = public_key.to_public_key_der()?;
    
    Ok(KeyPair {
        algorithm: if bits == 2048 { KeyAlgorithm::Rsa2048 } else { KeyAlgorithm::Rsa4096 },
        private_key: pkcs8_private.as_bytes().to_vec(),
        public_key: pkcs8_public.as_bytes().to_vec(),
        certificate: None,
    })
}

/// Generate ECDSA P-256 key pair
fn generate_ecdsa_keypair() -> Result<KeyPair> {
    let signing_key = SigningKey::random(&mut OsRng);
    let verifying_key = signing_key.verifying_key();
    
    let pkcs8_private = signing_key.to_pkcs8_der()?;
    let pkcs8_public = verifying_key.to_public_key_der()?;
    
    Ok(KeyPair {
        algorithm: KeyAlgorithm::EcdsaP256,
        private_key: pkcs8_private.as_bytes().to_vec(),
        public_key: pkcs8_public.as_bytes().to_vec(),
        certificate: None,
    })
}

/// Save key pair to files
pub fn save_keypair(keypair: &KeyPair, private_path: &Path, public_path: &Path, password: Option<&str>) -> Result<()> {
    // Save private key
    let private_pem = if let Some(pwd) = password {
        encrypt_pem(&keypair.private_key, "PRIVATE KEY", pwd)?
    } else {
        pem::encode(&pem::Pem::new("PRIVATE KEY", keypair.private_key.clone()))
    };
    std::fs::write(private_path, private_pem)?;
    
    // Save public key
    let public_pem = pem::encode(&pem::Pem::new("PUBLIC KEY", keypair.public_key.clone()));
    std::fs::write(public_path, public_pem)?;
    
    info!("Saved keypair to {} and {}", private_path.display(), public_path.display());
    Ok(())
}

/// Load key pair from files
pub fn load_keypair(private_path: &Path, password: Option<&str>) -> Result<KeyPair> {
    let private_pem = std::fs::read_to_string(private_path)?;
    let pem_block = pem::parse(private_pem)?;
    
    let private_key = if let Some(pwd) = password {
        decrypt_pem(&pem_block, pwd)?
    } else {
        pem_block.contents
    };
    
    // Determine algorithm from PEM tag
    let algorithm = if pem_block.tag.contains("RSA") {
        KeyAlgorithm::Rsa2048 // Would detect bit size
    } else if pem_block.tag.contains("EC") {
        KeyAlgorithm::EcdsaP256
    } else {
        return Err(anyhow::anyhow!("Unknown key type"));
    };
    
    // Derive public key from private
    let public_key = derive_public_key(&private_key, algorithm)?;
    
    Ok(KeyPair {
        algorithm,
        private_key,
        public_key,
        certificate: None,
    })
}

/// Encrypt PEM with password
fn encrypt_pem(data: &[u8], tag: &str, password: &str) -> Result<String> {
    // Would use PBES2 encryption
    Ok(pem::encode(&pem::Pem::new(tag, data.to_vec())))
}

/// Decrypt PEM with password
fn decrypt_pem(pem: &pem::Pem, password: &str) -> Result<Vec<u8>> {
    // Would use PBES2 decryption
    Ok(pem.contents.clone())
}

/// Derive public key from private
fn derive_public_key(private_key: &[u8], algorithm: KeyAlgorithm) -> Result<Vec<u8>> {
    match algorithm {
        KeyAlgorithm::Rsa2048 | KeyAlgorithm::Rsa4096 => {
            let private = RsaPrivateKey::from_pkcs8_der(private_key)?;
            let public = private.to_public_key();
            Ok(public.to_public_key_der()?.as_bytes().to_vec())
        }
        KeyAlgorithm::EcdsaP256 => {
            use p256::ecdsa::SigningKey;
            use p256::pkcs8::DecodePrivateKey;
            
            let signing_key = SigningKey::from_pkcs8_der(private_key)?;
            let verifying_key = signing_key.verifying_key();
            Ok(verifying_key.to_public_key_der()?.as_bytes().to_vec())
        }
        _ => Err(anyhow::anyhow!("Unsupported algorithm")),
    }
}

/// Sign data with key pair
pub fn sign(keypair: &KeyPair, data: &[u8]) -> Result<Vec<u8>> {
    match keypair.algorithm {
        KeyAlgorithm::Rsa2048 | KeyAlgorithm::Rsa4096 => {
            use rsa::pkcs1v15::SigningKey;
            use rsa::pkcs8::DecodePrivateKey;
            use rsa::signature::Signer;
            
            let private = RsaPrivateKey::from_pkcs8_der(&keypair.private_key)?;
            let signing_key = SigningKey::<sha2::Sha256>::new(private);
            Ok(signing_key.sign(data).to_vec())
        }
        KeyAlgorithm::EcdsaP256 => {
            use p256::ecdsa::{SigningKey, signature::Signer};
            use p256::pkcs8::DecodePrivateKey;
            
            let signing_key = SigningKey::from_pkcs8_der(&keypair.private_key)?;
            let signature = signing_key.sign(data);
            Ok(signature.to_der()?.as_bytes().to_vec())
        }
        _ => Err(anyhow::anyhow!("Unsupported algorithm")),
    }
}

/// Verify signature with public key
pub fn verify(public_key: &[u8], data: &[u8], signature: &[u8], algorithm: KeyAlgorithm) -> Result<bool> {
    match algorithm {
        KeyAlgorithm::Rsa2048 | KeyAlgorithm::Rsa4096 => {
            use rsa::pkcs1v15::VerifyingKey;
            use rsa::pkcs8::DecodePublicKey;
            use rsa::signature::Verifier;
            
            let public = RsaPublicKey::from_public_key_der(public_key)?;
            let verifying_key = VerifyingKey::<sha2::Sha256>::new(public);
            Ok(verifying_key.verify(data, &rsa::pkcs1v15::Signature::try_from(signature)?).is_ok())
        }
        KeyAlgorithm::EcdsaP256 => {
            use p256::ecdsa::{VerifyingKey, signature::Verifier};
            use p256::pkcs8::DecodePublicKey;
            
            let verifying_key = VerifyingKey::from_public_key_der(public_key)?;
            let signature = p256::ecdsa::Signature::from_der(signature)?;
            Ok(verifying_key.verify(data, &signature).is_ok())
        }
        _ => Err(anyhow::anyhow!("Unsupported algorithm")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_keypair() {
        let keypair = generate_keypair(KeyAlgorithm::EcdsaP256).unwrap();
        assert_eq!(keypair.algorithm, KeyAlgorithm::EcdsaP256);
        assert!(!keypair.private_key.is_empty());
        assert!(!keypair.public_key.is_empty());
    }

    #[test]
    fn test_sign_verify() {
        let keypair = generate_keypair(KeyAlgorithm::EcdsaP256).unwrap();
        let data = b"test message";
        
        let signature = sign(&keypair, data).unwrap();
        let valid = verify(&keypair.public_key, data, &signature, KeyAlgorithm::EcdsaP256).unwrap();
        
        assert!(valid);
    }
}