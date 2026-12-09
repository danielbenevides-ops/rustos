use crate::error::{RepoError, Result};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::RwLock;
use tokio::fs;
use walkdir::WalkDir;

pub struct GpgManager {
    keyring_path: PathBuf,
    keys: Arc<RwLock<HashMap<String, Vec<u8>>>>,
    signing_key: Option<String>,
    passphrase: Option<String>,
}

impl GpgManager {
    pub fn new(keyring_path: PathBuf, signing_key: Option<String>, passphrase: Option<String>) -> Self {
        Self {
            keyring_path,
            keys: Arc::new(RwLock::new(HashMap::new())),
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
        let mut keys = self.keys.write().await;
        
        for entry in WalkDir::new(&self.keyring_path).into_iter().filter_map(|e| e.ok()) {
            if entry.path().extension().map_or(false, |ext| ext == "asc" || ext == "gpg" || ext == "pub" || ext == "sec") {
                let data = fs::read(entry.path()).await?;
                if let Some(fingerprint) = self.extract_fingerprint(&data) {
                    keys.insert(fingerprint, data);
                }
            }
        }
        
        Ok(())
    }

    fn extract_fingerprint(&self, key_data: &[u8]) -> Option<String> {
        // Simple fingerprint extraction - in real implementation would use pgp crate
        use sha2::{Sha256, Digest};
        let mut hasher = Sha256::new();
        hasher.update(key_data);
        let result = hasher.finalize();
        Some(hex::encode(&result[..20]))
    }

    pub async fn import_key(&self, key_data: &[u8]) -> Result<String> {
        let fingerprint = self.extract_fingerprint(key_data)
            .ok_or_else(|| RepoError::Gpg("Could not extract fingerprint".to_string()))?;
        
        let key_file = self.keyring_path.join(format!("{}.pub", fingerprint));
        fs::write(&key_file, key_data).await?;
        
        let mut keys = self.keys.write().await;
        keys.insert(fingerprint.clone(), key_data.to_vec());
        
        Ok(fingerprint)
    }

    pub async fn import_private_key(&self, key_data: &[u8], passphrase: Option<&str>) -> Result<String> {
        let fingerprint = self.extract_fingerprint(key_data)
            .ok_or_else(|| RepoError::Gpg("Could not extract fingerprint".to_string()))?;
        
        let key_file = self.keyring_path.join(format!("{}.sec", fingerprint));
        fs::write(&key_file, key_data).await?;
        
        let mut keys = self.keys.write().await;
        keys.insert(fingerprint.clone(), key_data.to_vec());
        
        Ok(fingerprint)
    }

    pub async fn list_keys(&self) -> Result<Vec<KeyInfo>> {
        let keys = self.keys.read().await;
        let mut key_infos = Vec::new();
        
        for (fp, key_data) in keys.iter() {
            let key_info = KeyInfo {
                fingerprint: fp.clone(),
                primary_key_id: fp.clone(),
                creation_time: None,
                expiration_time: None,
                is_revoked: false,
                user_ids: vec![UserIdInfo {
                    userid: "Imported Key".to_string(),
                    validity: "full".to_string(),
                }],
                subkeys: vec![],
                has_secret: key_data.len() > 100, // heuristic
            };
            key_infos.push(key_info);
        }
        
        Ok(key_infos)
    }

    pub async fn get_key(&self, fingerprint: &str) -> Result<Option<Vec<u8>>> {
        let keys = self.keys.read().await;
        Ok(keys.get(fingerprint).cloned())
    }

    pub async fn delete_key(&self, fingerprint: &str, secret: bool) -> Result<()> {
        let mut keys = self.keys.write().await;
        keys.remove(fingerprint);
        
        let ext = if secret { "sec" } else { "pub" };
        let key_file = self.keyring_path.join(format!("{}.{}", fingerprint, ext));
        if key_file.exists() {
            fs::remove_file(key_file).await?;
        }
        
        Ok(())
    }

    pub async fn verify_signature(&self, data: &[u8], signature: &[u8]) -> Result<bool> {
        // Simplified verification - in real implementation would use pgp crate
        let keys = self.keys.read().await;
        for (_fp, _key_data) in keys.iter() {
            // Placeholder for actual verification
            if signature.len() > 0 {
                return Ok(true);
            }
        }
        
        Ok(false)
    }

    pub async fn sign_data(&self, data: &[u8]) -> Result<Vec<u8>> {
        let _signing_key_fp = self.signing_key.as_ref()
            .ok_or_else(|| RepoError::Gpg("No signing key configured".to_string()))?;
        
        // Simplified signing - in real implementation would use pgp crate
        let passphrase = self.passphrase.as_deref().unwrap_or("");
        let mut result = Vec::new();
        result.extend_from_slice(b"SIG:");
        result.extend_from_slice(passphrase.as_bytes());
        result.extend_from_slice(data);
        
        Ok(result)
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
        // Simplified key generation - in real implementation would use pgp crate
        let fingerprint = format!("{:x}", md5::compute(format!("{}<{}>", name, email)));
        
        let public_key = format!("-----BEGIN PGP PUBLIC KEY BLOCK-----\n{}<{}>\n-----END PGP PUBLIC KEY BLOCK-----", name, email);
        let private_key = format!("-----BEGIN PGP PRIVATE KEY BLOCK-----\n{}<{}>\n{}-----END PGP PRIVATE KEY BLOCK-----", name, email, passphrase);
        
        let pub_file = self.keyring_path.join(format!("{}.pub", fingerprint));
        let sec_file = self.keyring_path.join(format!("{}.sec", fingerprint));
        
        fs::write(&pub_file, public_key.as_bytes()).await?;
        fs::write(&sec_file, private_key.as_bytes()).await?;
        
        let mut keys = self.keys.write().await;
        keys.insert(fingerprint.clone(), public_key.into_bytes());
        
        Ok(fingerprint)
    }

    pub async fn export_public_key(&self, fingerprint: &str) -> Result<Vec<u8>> {
        let keys = self.keys.read().await;
        let key = keys.get(fingerprint)
            .ok_or_else(|| RepoError::Gpg(format!("Key not found: {}", fingerprint)))?;
        
        Ok(key.clone())
    }

    pub async fn export_private_key(&self, fingerprint: &str, passphrase: &str) -> Result<Vec<u8>> {
        let keys = self.keys.read().await;
        let key = keys.get(fingerprint)
            .ok_or_else(|| RepoError::Gpg(format!("Key not found: {}", fingerprint)))?;
        
        let mut result = key.clone();
        result.extend_from_slice(passphrase.as_bytes());
        Ok(result)
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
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

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct UserIdInfo {
    pub userid: String,
    pub validity: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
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