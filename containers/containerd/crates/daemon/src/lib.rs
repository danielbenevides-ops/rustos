//! Container daemon core for rustos-containerd
//! gRPC server, plugin management, lifecycle management

pub mod config;
pub mod server;
pub mod plugins;
pub mod lifecycle;
pub mod metrics;
pub mod health;

use tonic::transport::Server;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{info, error, warn};
use anyhow::Result;
use rustos_containerd_cri::CriService;
use rustos_containerd_cni::CniService;
use rustos_containerd_csi::CsiService;
use rustos_containerd_images::ImageService;
use rustos_containerd_snapshots::SnapshotService;
use rustos_containerd_content::ContentService;
use rustos_containerd_metadata::MetadataService;

/// Daemon configuration
#[derive(Debug, Clone)]
pub struct DaemonConfig {
    pub root: PathBuf,
    pub state: PathBuf,
    pub grpc_address: String,
    pub grpc_tls: Option<TlsConfig>,
    pub metrics_address: Option<String>,
    pub plugins: PluginConfig,
    pub runtime: RuntimeConfig,
    pub cni: CniConfig,
    pub csi: CsiConfig,
}

#[derive(Debug, Clone)]
pub struct TlsConfig {
    pub cert_file: PathBuf,
    pub key_file: PathBuf,
    pub ca_file: Option<PathBuf>,
}

#[derive(Debug, Clone, Default)]
pub struct PluginConfig {
    pub cri: bool,
    pub cni: bool,
    pub csi: bool,
    pub snapshotters: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct RuntimeConfig {
    pub default_runtime: String,
    pub runtimes: std::collections::HashMap<String, RuntimeOptions>,
}

#[derive(Debug, Clone)]
pub struct RuntimeOptions {
    pub runtime_type: String,
    pub options: serde_json::Value,
}

#[derive(Debug, Clone)]
pub struct CniConfig {
    pub bin_dir: PathBuf,
    pub conf_dir: PathBuf,
    pub conf_template: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CsiConfig {
    pub plugin_dir: PathBuf,
    pub registration_dir: PathBuf,
}

/// Main daemon struct
pub struct Daemon {
    config: DaemonConfig,
    services: Arc<RwLock<DaemonServices>>,
    shutdown: Arc<tokio::sync::Notify>,
}

struct DaemonServices {
    cri: Option<CriService>,
    cni: Option<CniService>,
    csi: Option<CsiService>,
    images: Option<ImageService>,
    snapshots: Option<SnapshotService>,
    content: Option<ContentService>,
    metadata: Option<MetadataService>,
}

impl Daemon {
    pub fn new(config: DaemonConfig) -> Self {
        Self {
            config,
            services: Arc::new(RwLock::new(DaemonServices::default())),
            shutdown: Arc::new(tokio::sync::Notify::new()),
        }
    }
    
    /// Initialize all services
    pub async fn initialize(&self) -> Result<()> {
        info!("Initializing rustos-containerd daemon");
        
        // Initialize metadata store
        let metadata = MetadataService::new(&self.config.state).await?;
        
        // Initialize content store
        let content = ContentService::new(&self.config.root.join("content")).await?;
        
        // Initialize snapshotters
        let snapshots = SnapshotService::new(&self.config.root.join("snapshots"), &self.config.plugins.snapshotters).await?;
        
        // Initialize image service
        let images = ImageService::new(content.clone(), snapshots.clone(), metadata.clone()).await?;
        
        // Initialize CNI
        let cni = if self.config.plugins.cni {
            Some(CniService::new(&self.config.cni).await?)
        } else {
            None
        };
        
        // Initialize CSI
        let csi = if self.config.plugins.csi {
            Some(CsiService::new(&self.config.csi).await?)
        } else {
            None
        };
        
        // Initialize CRI
        let cri = if self.config.plugins.cri {
            Some(CriService::new(images.clone(), snapshots.clone(), cni.clone()).await?)
        } else {
            None
        };
        
        // Store services
        let mut services = self.services.write().await;
        services.metadata = Some(metadata);
        services.content = Some(content);
        services.snapshots = Some(snapshots);
        services.images = Some(images);
        services.cni = cni;
        services.csi = csi;
        services.cri = cri;
        
        info!("All services initialized");
        Ok(())
    }
    
    /// Start the gRPC server
    pub async fn serve(&self) -> Result<()> {
        let addr = self.config.grpc_address.parse()?;
        
        info!("Starting gRPC server on {}", addr);
        
        let services = self.services.read().await;
        
        let mut builder = Server::builder();
        
        // Add CRI service if enabled
        if let Some(cri) = &services.cri {
            builder = builder.add_service(cri.into_server());
        }
        
        // Add CNI service if enabled
        if let Some(cni) = &services.cni {
            builder = builder.add_service(cni.into_server());
        }
        
        // Add CSI service if enabled
        if let Some(csi) = &services.csi {
            builder = builder.add_service(csi.into_server());
        }
        
        // Add image service
        if let Some(images) = &services.images {
            builder = builder.add_service(images.into_server());
        }
        
        // Add snapshot service
        if let Some(snapshots) = &services.snapshots {
            builder = builder.add_service(snapshots.into_server());
        }
        
        // Add content service
        if let Some(content) = &services.content {
            builder = builder.add_service(content.into_server());
        }
        
        // Add metadata service
        if let Some(metadata) = &services.metadata {
            builder = builder.add_service(metadata.into_server());
        }
        
        // Configure TLS if needed
        if let Some(tls) = &self.config.grpc_tls {
            let identity = tonic::transport::Identity::from_pem(
                tokio::fs::read(&tls.cert_file).await?,
                tokio::fs::read(&tls.key_file).await?,
            );
            builder = builder.tls_config(tonic::transport::ServerTlsConfig::new().identity(identity))?;
        }
        
        // Start server with graceful shutdown
        let shutdown = self.shutdown.clone();
        let server = builder.serve_with_shutdown(addr, async move {
            shutdown.notified().await;
            info!("Shutdown signal received, stopping server");
        });
        
        server.await?;
        
        Ok(())
    }
    
    /// Trigger graceful shutdown
    pub fn shutdown(&self) {
        self.shutdown.notify_waiters();
    }
    
    /// Get daemon config
    pub fn config(&self) -> &DaemonConfig {
        &self.config
    }
}

impl Default for DaemonServices {
    fn default() -> Self {
        Self {
            cri: None,
            cni: None,
            csi: None,
            images: None,
            snapshots: None,
            content: None,
            metadata: None,
        }
    }
}

/// Load configuration from file
pub fn load_config(path: &Path) -> Result<DaemonConfig> {
    let content = std::fs::read_to_string(path)?;
    let config: DaemonConfig = toml::from_str(&content)?;
    Ok(config)
}

/// Default configuration
impl Default for DaemonConfig {
    fn default() -> Self {
        Self {
            root: PathBuf::from("/var/lib/rustos-containerd"),
            state: PathBuf::from("/run/rustos-containerd"),
            grpc_address: "127.0.0.1:2345".to_string(),
            grpc_tls: None,
            metrics_address: Some("127.0.0.1:9090".to_string()),
            plugins: PluginConfig::default(),
            runtime: RuntimeConfig {
                default_runtime: "rustos-runc".to_string(),
                runtimes: std::collections::HashMap::new(),
            },
            cni: CniConfig {
                bin_dir: PathBuf::from("/opt/cni/bin"),
                conf_dir: PathBuf::from("/etc/cni/net.d"),
                conf_template: None,
            },
            csi: CsiConfig {
                plugin_dir: PathBuf::from("/var/lib/rustos-containerd/plugins"),
                registration_dir: PathBuf::from("/run/rustos-containerd/csi"),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    
    #[tokio::test]
    async fn test_daemon_creation() {
        let temp_dir = TempDir::new().unwrap();
        let config = DaemonConfig {
            root: temp_dir.path().join("root"),
            state: temp_dir.path().join("state"),
            ..Default::default()
        };
        
        let daemon = Daemon::new(config);
        assert_eq!(daemon.config().grpc_address, "127.0.0.1:2345");
    }
}