use crate::error::{RepoError, Result};
use sequoia_openpgp as openpgp;
use openpgp::cert::Cert;
use openpgp::packet::key::Key4;
use openpgp::packet::Key;
use openpgp::policy::StandardPolicy;
use openpgp::types::SignatureType;
use openpgp::serialize::Serialize;
use openpgp::parse::Parse;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::RwLock;
use tokio::fs;

const POLICY: StandardPolicy = StandardPolicy::new();

pub struct GpgManager {
    keyring_path: PathBuf,
    certs: Arc<RwLock<HashMap<String, Cert>>>,
    signing_key: Option<String>,
    passphrase: Option<String>,
}

impl GpgManager {
    pub fn new(keyring_path: PathBuf, signing_key: Option<String>, passphrase: Option<String>) -> Self {
        Self {
            keyring_path,
            certs: Arc::new(RwLock::new(HashMap::new())),
            signing_key,
            passphrase,
        }
    }

    pub async fn init(&self) -> Result<()> {
        fs::create_dir_all(&self.keyring_path).await?;
        self.load_keyring().await?;
        Ok(())
    }

    async fn load_keyring(&self) -> Result<()> {
        let mut certs = self.certs.write().await;
        
        for entry in WalkDir::new(&self.keyring_path).into_iter().filter_map(|e| e.ok()) {
            if entry.path().extension().map_or(false, |ext| ext == "asc" || ext == "gpg" || ext == "pub") {
                let data = fs::read(entry.path()).await?;
                if let Ok(cert) = Cert::from_bytes(&data) {
                    let fingerprint = cert.fingerprint().to_hex();
                    certs.insert(fingerprint, cert);
                }
            }
        }
        
        Ok(())
    }

    pub async fn import_key(&self, key_data: &[u8]) -> Result<String> {
        let cert = Cert::from_bytes(key_data)
            .map_err(|e| RepoError::Gpg(format!("Failed to parse key: {}", e)))?;
        
        let fingerprint = cert.fingerprint().to_hex();
        let key_file = self.keyring_path.join(format!("{}.pub", fingerprint));
        fs::write(&key_file, key_data).await?;
        
        let mut certs = self.certs.write().await;
        certs.insert(fingerprint.clone(), cert);
        
        Ok(fingerprint)
    }

    pub async fn import_private_key(&self, key_data: &[u8], passphrase: Option<&str>) -> Result<String> {
        let cert = Cert::from_bytes(key_data)
            .map_err(|e| RepoError::Gpg(format!("Failed to parse private key: {}", e)))?;
        
        let fingerprint = cert.fingerprint().to_hex();
        let key_file = self.keyring_path.join(format!("{}.sec", fingerprint));
        fs::write(&key_file, key_data).await?;
        
        let mut certs = self.certs.write().await;
        certs.insert(fingerprint.clone(), cert);
        
        Ok(fingerprint)
    }

    pub async fn list_keys(&self) -> Result<Vec<KeyInfo>> {
        let certs = self.certs.read().await;
        let mut keys = Vec::new();
        
        for (fp, cert) in certs.iter() {
            let mut key_info = KeyInfo {
                fingerprint: fp.clone(),
                primary_key_id: cert.primary_key().keyid().to_hex(),
                creation_time: cert.primary_key().creation_time().map(|t| t.to_string()),
                expiration_time: cert.primary_key().expiration_time().map(|t| t.to_string()),
                is_revoked: cert.revocation_status(POLICY, None).revoked(),
                user_ids: Vec::new(),
                subkeys: Vec::new(),
                has_secret: cert.primary_key().has_secret(),
            };
            
            for uid in cert.userids() {
                key_info.user_ids.push(UserIdInfo {
                    userid: uid.userid().to_string(),
                    validity: uid.binding_signature(POLICY, None).is_ok().to_string(),
                });
            }
            
            for subkey in cert.keys().subkeys() {
                key_info.subkeys.push(SubkeyInfo {
                    key_id: subkey.keyid().to_hex(),
                    creation_time: subkey.creation_time().map(|t| t.to_string()),
                    expiration_time: subkey.expiration_time().map(|t| t.to_string()),
                    revoked: subkey.revocation_status(POLICY, None).revoked(),
                    has_secret: subkey.has_secret(),
                    can_sign: subkey.key().flags().can_sign(),
                    can_encrypt: subkey.key().flags().can_encrypt(),
                    can_authenticate: subkey.key().flags().can_authenticate(),
                });
            }
            
            keys.push(key_info);
        }
        
        Ok(keys)
    }

    pub async fn get_key(&self, fingerprint: &str) -> Result<Option<Cert>> {
        let certs = self.certs.read().await;
        Ok(certs.get(fingerprint).cloned())
    }

    pub async fn delete_key(&self, fingerprint: &str, secret: bool) -> Result<()> {
        let mut certs = self.certs.write().await;
        certs.remove(fingerprint);
        
        let ext = if secret { "sec" } else { "pub" };
        let key_file = self.keyring_path.join(format!("{}.{}", fingerprint, ext));
        if key_file.exists() {
            fs::remove_file(key_file).await?;
        }
        
        Ok(())
    }

    pub async fn verify_signature(&self, data: &[u8], signature: &[u8]) -> Result<bool> {
        let certs = self.certs.read().await;
        
        let sig = openpgp::Packet::from_bytes(signature)
            .map_err(|e| RepoError::Gpg(format!("Failed to parse signature: {}", e)))?;
        
        if let openpgp::Packet::Signature(sig) = sig {
            for (fp, cert) in certs.iter() {
                let verifier = sig.verify_message(&POLICY, None, data, cert)
                    .map_err(|e| RepoError::Gpg(format!("Verification failed: {}", e)))?;
                
                if verifier.is_ok() {
                    return Ok(true);
                }
            }
        }
        
        Ok(false)
    }

    pub async fn sign_data(&self, data: &[u8]) -> Result<Vec<u8>> {
        let signing_key_fp = self.signing_key.as_ref()
            .ok_or_else(|| RepoError::Gpg("No signing key configured".to_string()))?;
        
        let certs = self.certs.read().await;
        let cert = certs.get(signing_key_fp)
            .ok_or_else(|| RepoError::Gpg(format!("Signing key not found: {}", signing_key_fp)))?;
        
        let passphrase = self.passphrase.as_deref().unwrap_or("");
        
        let signer = cert.keys()
            .with_policy(&POLICY, None)
            .supported()
            .alive()
            .revoked(false)
            .for_signing()
            .next()
            .ok_or_else(|| RepoError::Gpg("No suitable signing subkey found".to_string()))?;
        
        let keypair = signer.key().clone()
            .into_keypair()
            .map_err(|e| RepoError::Gpg(format!("Key is not a secret key: {}", e)))?;
        
        let mut signer = openpgp::crypto::sign::Signer::new(&POLICY, keypair, SignatureType::Binary)
            .map_err(|e| RepoError::Gpg(format!("Failed to create signer: {}", e)))?;
        
        signer.sign(data)
            .map_err(|e| RepoError::Gpg(format!("Signing failed: {}", e)))
    }

    pub async fn sign_file(&self, file_path: &Path) -> Result<PathBuf> {
        let data = fs::read(file_path).await?;
        let signature = self.sign_data(&data).await?;
        
        let sig_path = file_path.with_extension("sig");
        fs::write(&sig_path, signature).await?;
        
        Ok(sig_path)
    }

    pub async fn verify_file(&self, file_path: &Path, sig_path: &Path) -> Result<bool> {
        let data = fs::read(file_path).await?;
        let signature = fs::read(sig_path).await?;
        
        self.verify_signature(&data, &signature).await
    }

    pub async fn generate_key(&self, name: &str, email: &str, passphrase: &str) -> Result<String> {
        let (cert, rev) = Cert::new()
            .add_userid(format!("{} <{}>", name, email))
            .set_creation_time(openpgp::types::Timestamp::now())
            .generate()
            .map_err(|e| RepoError::Gpg(format!("Key generation failed: {}", e)))?;
        
        let fingerprint = cert.fingerprint().to_hex();
        
        let public_key = cert.to_vec().map_err(|e| RepoError::Gpg(format!("Failed to serialize public key: {}", e)))?;
        let private_key = cert.clone().into_tsk(passphrase)
            .map_err(|e| RepoError::Gpg(format!("Failed to create secret key: {}", e)))?
            .to_vec()
            .map_err(|e| RepoError::Gpg(format!("Failed to serialize private key: {}", e)))?;
        
        let pub_file = self.keyring_path.join(format!("{}.pub", fingerprint));
        let sec_file = self.keyring_path.join(format!("{}.sec", fingerprint));
        
        fs::write(&pub_file, public_key).await?;
        fs::write(&sec_file, private_key).await?;
        
        let mut certs = self.certs.write().await;
        certs.insert(fingerprint.clone(), cert);
        
        let rev_file = self.keyring_path.join(format!("{}.rev", fingerprint));
        fs::write(&rev_file, rev.to_vec().map_err(|e| RepoError::Gpg(format!("Failed to serialize revocation: {}", e)))?).await?;
        
        Ok(fingerprint)
    }

    pub async fn export_public_key(&self, fingerprint: &str) -> Result<Vec<u8>> {
        let certs = self.certs.read().await;
        let cert = certs.get(fingerprint)
            .ok_or_else(|| RepoError::Gpg(format!("Key not found: {}", fingerprint)))?;
        
        cert.to_vec().map_err(|e| RepoError::Gpg(format!("Failed to export key: {}", e)))
    }

    pub async fn export_private_key(&self, fingerprint: &str, passphrase: &str) -> Result<Vec<u8>> {
        let certs = self.certs.read().await;
        let cert = certs.get(fingerprint)
            .ok_or_else(|| RepoError::Gpg(format!("Key not found: {}", fingerprint)))?;
        
        let tsk = cert.clone().into_tsk(passphrase)
            .map_err(|e| RepoError::Gpg(format!("Failed to create secret key: {}", e)))?;
        
        tsk.to_vec().map_err(|e| RepoError::Gpg(format!("Failed to export private key: {}", e)))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyInfo {
    pub fingerprint: String,
    pub primary_key_id: String,
    pub creation_time: Option<String>,
    pub expiration_time: Option<String>,
    pub is_revoked: bool,
    pub user_ids: Vec<UserIdInfo>,
    pub subkeys: Vec<SubkeyInfo>,
    pub has_secret: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserIdInfo {
    pub userid: String,
    pub validity: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubkeyInfo {
    pub key_id: String,
    pub creation_time: Option<String>,
    pub expiration_time: Option<String>,
    pub revoked: bool,
    pub has_secret: bool,
    pub can_sign: bool,
    pub can_encrypt: bool,
    pub can_authenticate: bool,
}

use walkdir::WalkDir;