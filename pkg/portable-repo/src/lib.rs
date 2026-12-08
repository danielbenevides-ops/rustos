//! Repository index with SHA256 + signatures.

pub mod index;
pub mod manager;
pub mod signer;
pub mod mirror;

pub use index::{RepositoryIndex, IndexEntry, IndexFormat};
pub use manager::{RepositoryManager, RepositoryConfig, RemoteRepository};
pub use signer::{IndexSigner, SigningKey, VerificationKey};
pub use mirror::{MirrorManager, MirrorConfig, MirrorStatus};

use portable_core::{Error, Result, Package, PackageMetadata, PackageFormat, Architecture, Hash, HashAlgorithm, Signature, PublicKey, PrivateKey, VerificationPolicy};
use std::path::PathBuf;

/// Repository format handler
pub struct RepositoryFormat;

impl RepositoryFormat {
    /// Load repository index
    pub async fn load_index(path: &PathBuf) -> Result<RepositoryIndex> {
        RepositoryIndex::load(path).await
    }

    /// Save repository index
    pub async fn save_index(index: &RepositoryIndex, path: &PathBuf) -> Result<()> {
        index.save(path).await
    }

    /// Verify repository index
    pub fn verify_index(index: &RepositoryIndex, policy: &VerificationPolicy) -> Result<()> {
        index.verify(policy)
    }

    /// Sign repository index
    pub fn sign_index(index: &mut RepositoryIndex, private_key: &PrivateKey) -> Result<()> {
        index.sign(private_key)
    }
}

/// Create a new repository
pub fn create_repository(name: String, path: PathBuf, channel: Channel) -> RepositoryManager {
    let mut manager = RepositoryManager::new(path);
    manager.create_repository(name, channel);
    manager
}

/// Repository channel
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    Stable,
    Testing,
    Unstable,
    Custom(String),
}

impl Default for Channel {
    fn default() -> Self {
        Channel::Stable
    }
}

impl std::fmt::Display for Channel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Channel::Stable => write!(f, "stable"),
            Channel::Testing => write!(f, "testing"),
            Channel::Unstable => write!(f, "unstable"),
            Channel::Custom(s) => write!(f, "{}", s),
        }
    }
}

/// Repository metadata
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct RepositoryMetadata {
    pub name: String,
    pub description: String,
    pub channel: Channel,
    pub priority: i32,
    pub url: Option<String>,
    pub created: chrono::DateTime<chrono::Utc>,
    pub updated: chrono::DateTime<chrono::Utc>,
    pub signed: bool,
    pub signature: Option<Signature>,
    pub key_fingerprint: Option<String>,
}

impl RepositoryMetadata {
    pub fn new(name: String, channel: Channel) -> Self {
        let now = chrono::Utc::now();
        Self {
            name,
            description: String::new(),
            channel,
            priority: 0,
            url: None,
            created: now,
            updated: now,
            signed: false,
            signature: None,
            key_fingerprint: None,
        }
    }
}