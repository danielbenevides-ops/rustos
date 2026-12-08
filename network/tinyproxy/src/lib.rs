//! RustOS tinyproxy - Pure Rust tinyproxy-compatible lightweight HTTP/HTTPS proxy
//! Minimal resource usage, basic filtering, upstream proxy support

mod config;
mod proxy;
mod filter;
mod auth;
mod upstream;
mod logging;
mod runit;

pub use config::{TinyproxyConfig, ProxyConfig, FilterConfig, AuthConfig, UpstreamConfig, LoggingConfig};
pub use proxy::{TinyProxy, ProxyConnection, RequestHandler, ResponseHandler};
pub use filter::{Filter, FilterRule, FilterType, FilterAction, HeaderFilter, UrlFilter};
pub use auth::{Authenticator, BasicAuth, AuthRealm};
pub use upstream::{UpstreamProxy, UpstreamConfig as UpstreamProxyConfig, ProxyProtocol};
pub use logging::{AccessLog, LogFormat, SyslogFacility};
pub use error::{TinyproxyError, Result};
pub use runit::{TinyproxyRunitService, create_runit_service};

use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{info, error, warn};

/// Main tinyproxy service manager
pub struct TinyproxyService {
    config: Arc<RwLock<TinyproxyConfig>>,
    proxy: Option<TinyProxy>,
    upstream: Option<UpstreamProxy>,
}

impl TinyproxyService {
    pub fn new(config: TinyproxyConfig) -> Result<Self> {
        let upstream = if config.upstream.enabled {
            Some(UpstreamProxy::new(config.upstream.clone())?)
        } else {
            None
        };

        let proxy = TinyProxy::new(config.proxy.clone(), upstream.clone())?;

        Ok(Self {
            config: Arc::new(RwLock::new(config)),
            proxy: Some(proxy),
            upstream,
        })
    }

    pub async fn start(&mut self) -> Result<()> {
        info!("Starting tinyproxy service");
        
        if let Some(upstream) = &mut self.upstream {
            upstream.connect().await?;
            info!("Upstream proxy connected: {}", upstream.address());
        }
        
        if let Some(proxy) = &mut self.proxy {
            proxy.start().await?;
            info!("tinyproxy listening on {}", proxy.address());
        }

        Ok(())
    }

    pub async fn stop(&mut self) -> Result<()> {
        info!("Stopping tinyproxy service");
        
        if let Some(proxy) = &mut self.proxy {
            proxy.stop().await?;
        }
        
        if let Some(upstream) = &mut self.upstream {
            upstream.disconnect().await?;
        }

        Ok(())
    }

    pub async fn reload(&mut self) -> Result<()> {
        info!("Reloading tinyproxy configuration");
        let config = self.config.read().await.clone();
        
        if let Some(proxy) = &mut self.proxy {
            proxy.reload(config.proxy.clone()).await?;
        }

        Ok(())
    }

    /// Get proxy statistics
    pub async fn stats(&self) -> ProxyStats {
        if let Some(proxy) = &self.proxy {
            proxy.stats().await
        } else {
            ProxyStats::default()
        }
    }

    /// Health check for runit supervision
    pub async fn health_check(&self) -> HealthStatus {
        let mut status = HealthStatus::healthy();
        
        if let Some(proxy) = &self.proxy {
            if proxy.is_running().await {
                let stats = proxy.stats().await;
                status.add_check("proxy", true, &format!("Proxy running, {} connections", stats.active_connections));
            } else {
                status.add_check("proxy", false, "Proxy not running");
            }
        }
        
        if let Some(upstream) = &self.upstream {
            if upstream.is_connected().await {
                status.add_check("upstream", true, &format!("Upstream connected: {}", upstream.address()));
            } else {
                status.add_check("upstream", false, "Upstream disconnected");
            }
        }

        status
    }
}

/// Proxy statistics
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct ProxyStats {
    pub active_connections: u64,
    pub total_connections: u64,
    pub bytes_received: u64,
    pub bytes_sent: u64,
    pub requests_total: u64,
    pub requests_filtered: u64,
    pub errors: u64,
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