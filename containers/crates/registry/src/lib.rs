//! Container Registry Server
//! OCI Distribution Specification compliant registry

pub mod server;
pub mod storage;
pub mod auth;
pub mod api;
pub mod metrics;
pub mod runit_integration;

use std::path::PathBuf;
use anyhow::Result;
use tracing::info;

/// Registry server
pub struct RegistryServer {
    config: RegistryConfig,
    storage: storage::StorageBackend,
    auth_manager: auth::AuthManager,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct RegistryConfig {
    pub address: String,
    pub port: u16,
    pub data_dir: PathBuf,
    pub tls: Option<TlsConfig>,
    pub auth: AuthConfig,
    pub storage: StorageConfig,
    pub api: ApiConfig,
    pub metrics: MetricsConfig,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct TlsConfig {
    pub cert_file: PathBuf,
    pub key_file: PathBuf,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct AuthConfig {
    pub enabled: bool,
    pub realm: String,
    pub issuer: String,
    pub jwt_secret: String,
    pub token_expiry: u64,
    pub allow_anonymous: bool,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct StorageConfig {
    pub backend: StorageBackend,
    pub max_blob_size: u64,
    pub max_manifest_size: u64,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub enum StorageBackend {
    Filesystem,
    S3(S3Config),
    Azure(AzureConfig),
    GCS(GCSConfig),
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct S3Config {
    pub bucket: String,
    pub region: String,
    pub access_key: String,
    pub secret_key: String,
    pub endpoint: Option<String>,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct AzureConfig {
    pub account: String,
    pub container: String,
    pub key: String,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct GCSConfig {
    pub bucket: String,
    pub credentials: String,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct ApiConfig {
    pub enable_delete: bool,
    pub enable_catalog: bool,
    pub max_page_size: usize,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct MetricsConfig {
    pub enabled: bool,
    pub path: String,
}

impl Default for RegistryConfig {
    fn default() -> Self {
        Self {
            address: "0.0.0.0".to_string(),
            port: 5000,
            data_dir: "/var/lib/rustos-registry".into(),
            tls: None,
            auth: AuthConfig {
                enabled: false,
                realm: "rustos-registry".to_string(),
                issuer: "rustos-registry".to_string(),
                jwt_secret: "change-me".to_string(),
                token_expiry: 3600,
                allow_anonymous: true,
            },
            storage: StorageConfig {
                backend: StorageBackend::Filesystem,
                max_blob_size: 10 * 1024 * 1024 * 1024, // 10GB
                max_manifest_size: 10 * 1024 * 1024, // 10MB
            },
            api: ApiConfig {
                enable_delete: true,
                enable_catalog: true,
                max_page_size: 100,
            },
            metrics: MetricsConfig {
                enabled: true,
                path: "/metrics".to_string(),
            },
        }
    }
}

impl RegistryServer {
    pub async fn new(config: RegistryConfig) -> Result<Self> {
        let storage = storage::StorageBackend::new(&config).await?;
        let auth_manager = auth::AuthManager::new(&config.auth)?;
        
        Ok(Self {
            config,
            storage,
            auth_manager,
        })
    }

    pub async fn run(&self) -> Result<()> {
        info!("Starting registry server on {}:{}", self.config.address, self.config.port);
        
        let app = server::create_router(self).await?;
        
        let addr = format!("{}:{}", self.config.address, self.config.port);
        let listener = tokio::net::TcpListener::bind(&addr).await?;
        
        info!("Registry listening on {}", addr);
        
        axum::serve(listener, app).await?;
        
        Ok(())
    }

    /// Generate runit service for registry
    pub fn generate_runit_service(&self) -> runit_integration::RunitService {
        runit_integration::create_registry_service(&self.config)
    }
}

/// Re-export types
pub use storage::StorageBackend as Storage;
pub use auth::AuthManager;
pub use api::{ManifestApi, BlobApi, TagApi, CatalogApi};

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_config_default() {
        let config = RegistryConfig::default();
        assert_eq!(config.port, 5000);
        assert!(!config.auth.enabled);
    }
}