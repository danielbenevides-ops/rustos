//! RustOS Squid - Pure Rust Squid-compatible caching proxy
//! HTTP/HTTPS/FTP caching, access control, ICP/HTCP

mod config;
mod cache;
mod access;
mod http_proxy;
mod ftp_proxy;
mod icp;
mod htcp;
mod auth;
mod logging;
mod runit;

pub use config::{SquidConfig, CacheConfig, AccessConfig, AuthConfig, LoggingConfig};
pub use cache::{Cache, CacheDir, CachePolicy, ReplacementPolicy, MemCache};
pub use access::{AccessList, Acl, AclType, HttpAccess, AclOperator};
pub use http_proxy::{HttpProxy, ProxyRequest, ProxyResponse, ForwardConfig};
pub use ftp_proxy::{FtpProxy, FtpConfig, PassiveMode};
pub use icp::{IcpClient, IcpServer, IcpMessage, IcpOpcode};
pub use htcp::{HtcpClient, HtcpServer, HtcpMessage};
pub use auth::{Authenticator, AuthScheme, BasicAuth, DigestAuth, NtlmAuth, NegotiateAuth};
pub use logging::{AccessLog, CacheLog, LogFormat, LogRotation};
pub use error::{SquidError, Result};
pub use runit::{SquidRunitService, create_runit_service};

use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{info, error, warn};

/// Main Squid service manager
pub struct SquidService {
    config: Arc<RwLock<SquidConfig>>,
    cache: Arc<Cache>,
    http_proxy: Option<HttpProxy>,
    ftp_proxy: Option<FtpProxy>,
    icp_server: Option<IcpServer>,
    htcp_server: Option<HtcpServer>,
    access_control: Arc<AccessList>,
}

impl SquidService {
    pub fn new(config: SquidConfig) -> Result<Self> {
        let cache = Arc::new(Cache::new(config.cache.clone())?);
        let access_control = Arc::new(AccessList::new(config.access.clone())?);
        
        let http_proxy = if config.http_proxy.enabled {
            Some(HttpProxy::new(config.http_proxy.clone(), cache.clone(), access_control.clone())?)
        } else {
            None
        };
        
        let ftp_proxy = if config.ftp_proxy.enabled {
            Some(FtpProxy::new(config.ftp_proxy.clone(), cache.clone(), access_control.clone())?)
        } else {
            None
        };
        
        let icp_server = if config.icp.enabled {
            Some(IcpServer::new(config.icp.clone())?)
        } else {
            None
        };
        
        let htcp_server = if config.htcp.enabled {
            Some(HtcpServer::new(config.htcp.clone())?)
        } else {
            None
        };

        Ok(Self {
            config: Arc::new(RwLock::new(config)),
            cache,
            http_proxy,
            ftp_proxy,
            icp_server,
            htcp_server,
            access_control,
        })
    }

    pub async fn start(&mut self) -> Result<()> {
        info!("Starting Squid service");
        
        // Start cache
        self.cache.start().await?;
        
        // Start HTTP proxy
        if let Some(proxy) = &mut self.http_proxy {
            proxy.start().await?;
            info!("HTTP proxy listening on {}", proxy.address());
        }
        
        // Start FTP proxy
        if let Some(proxy) = &mut self.ftp_proxy {
            proxy.start().await?;
            info!("FTP proxy listening on {}", proxy.address());
        }
        
        // Start ICP server
        if let Some(icp) = &mut self.icp_server {
            icp.start().await?;
            info!("ICP server listening on {}", icp.address());
        }
        
        // Start HTCP server
        if let Some(htcp) = &mut self.htcp_server {
            htcp.start().await?;
            info!("HTCP server listening on {}", htcp.address());
        }

        info!("Squid service started");
        Ok(())
    }

    pub async fn stop(&mut self) -> Result<()> {
        info!("Stopping Squid service");
        
        if let Some(proxy) = &mut self.http_proxy {
            proxy.stop().await?;
        }
        
        if let Some(proxy) = &mut self.ftp_proxy {
            proxy.stop().await?;
        }
        
        if let Some(icp) = &mut self.icp_server {
            icp.stop().await?;
        }
        
        if let Some(htcp) = &mut self.htcp_server {
            htcp.stop().await?;
        }
        
        self.cache.stop().await?;

        Ok(())
    }

    pub async fn reload(&mut self) -> Result<()> {
        info!("Reloading Squid configuration");
        let config = self.config.read().await.clone();
        
        self.access_control.reload(config.access.clone()).await?;
        
        if let Some(proxy) = &mut self.http_proxy {
            proxy.reload(config.http_proxy.clone()).await?;
        }
        
        if let Some(proxy) = &mut self.ftp_proxy {
            proxy.reload(config.ftp_proxy.clone()).await?;
        }

        Ok(())
    }

    /// Get cache statistics
    pub async fn cache_stats(&self) -> CacheStats {
        self.cache.stats().await
    }

    /// Health check for runit supervision
    pub async fn health_check(&self) -> HealthStatus {
        let mut status = HealthStatus::healthy();
        
        // Check cache
        if let Err(e) = self.cache.health_check().await {
            status.add_check("cache", false, &format!("Cache error: {}", e));
        } else {
            let stats = self.cache.stats().await;
            status.add_check("cache", true, &format!("Cache: {}% hit rate, {} objects", stats.hit_rate, stats.object_count));
        }
        
        // Check HTTP proxy
        if let Some(proxy) = &self.http_proxy {
            if proxy.is_running().await {
                status.add_check("http_proxy", true, &format!("HTTP proxy running on {}", proxy.address()));
            } else {
                status.add_check("http_proxy", false, "HTTP proxy not running");
            }
        }
        
        // Check FTP proxy
        if let Some(proxy) = &self.ftp_proxy {
            if proxy.is_running().await {
                status.add_check("ftp_proxy", true, &format!("FTP proxy running on {}", proxy.address()));
            } else {
                status.add_check("ftp_proxy", false, "FTP proxy not running");
            }
        }

        status
    }
}

/// Cache statistics
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CacheStats {
    pub object_count: u64,
    pub memory_usage: u64,
    pub disk_usage: u64,
    pub hit_rate: f64,
    pub requests_total: u64,
    pub hits: u64,
    pub misses: u64,
}

/// Health status for runit supervision
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct HealthStatus {
    pub healthy: bool,
    pub checks: Vec<HealthCheck>,
    pub timestamp: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct HealthCheck {
    pub name: String,
    pub healthy: bool,
    pub message: String,
}

impl HealthStatus {
    pub fn healthy() -> Self {
        Self {
            healthy: true,
            checks: Vec::new(),
            timestamp: chrono::Utc::now(),
        }
    }

    pub fn add_check(&mut self, name: &str, healthy: bool, message: &str) {
        self.checks.push(HealthCheck {
            name: name.to_string(),
            healthy,
            message: message.to_string(),
        });
        if !healthy {
            self.healthy = false;
        }
    }
}