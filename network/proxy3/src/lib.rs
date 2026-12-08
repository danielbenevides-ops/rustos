//! RustOS 3proxy - Pure Rust 3proxy-compatible multi-protocol proxy
//! HTTP, HTTPS, SOCKS4/5, FTP, POP3, SMTP, TCP/UDP tunneling

mod config;
mod http_proxy;
mod socks_proxy;
mod ftp_proxy;
mod pop3_proxy;
mod smtp_proxy;
mod tunnel;
mod auth;
mod bandwidth;
mod logging;
mod runit;

pub use config::{Proxy3Config, ServiceConfig, HttpConfig, SocksConfig, FtpConfig, Pop3Config, SmtpConfig, TunnelConfig};
pub use http_proxy::{HttpProxy, HttpProxyConfig};
pub use socks_proxy::{SocksProxy, SocksVersion, SocksAuthMethod};
pub use ftp_proxy::{FtpProxy, FtpProxyConfig};
pub use pop3_proxy::{Pop3Proxy, Pop3ProxyConfig};
pub use smtp_proxy::{SmtpProxy, SmtpProxyConfig};
pub use tunnel::{TcpTunnel, UdpTunnel, TunnelConfig as TunnelServiceConfig};
pub use auth::{Authenticator, AuthMethod, User, Group, Acl};
pub use bandwidth::{BandwidthLimiter, RateLimit, BandwidthClass};
pub use logging::{AccessLog, LogFormat, LogRotation, SyslogConfig};
pub use error::{Proxy3Error, Result};
pub use runit::{Proxy3RunitService, create_runit_service};

use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{info, error, warn};

/// Main 3proxy service manager
pub struct Proxy3Service {
    config: Arc<RwLock<Proxy3Config>>,
    services: Arc<tokio::sync::RwLock<Vec<Box<dyn ProxyService + Send + Sync>>>>,
    auth: Arc<Authenticator>,
    bandwidth: Arc<BandwidthLimiter>,
}

impl Proxy3Service {
    pub fn new(config: Proxy3Config) -> Result<Self> {
        let auth = Arc::new(Authenticator::new(config.auth.clone())?);
        let bandwidth = Arc::new(BandwidthLimiter::new(config.bandwidth.clone())?);
        
        Ok(Self {
            config: Arc::new(RwLock::new(config)),
            services: Arc::new(tokio::sync::RwLock::new(Vec::new())),
            auth,
            bandwidth,
        })
    }

    pub async fn start(&mut self) -> Result<()> {
        info!("Starting 3proxy service");
        
        let config = self.config.read().await.clone();
        
        // Initialize services based on config
        if config.http.enabled {
            let http = HttpProxy::new(config.http.clone(), self.auth.clone(), self.bandwidth.clone()).await?;
            self.services.write().await.push(Box::new(http));
        }
        
        if config.socks.enabled {
            let socks = SocksProxy::new(config.socks.clone(), self.auth.clone(), self.bandwidth.clone()).await?;
            self.services.write().await.push(Box::new(socks));
        }
        
        if config.ftp.enabled {
            let ftp = FtpProxy::new(config.ftp.clone(), self.auth.clone(), self.bandwidth.clone()).await?;
            self.services.write().await.push(Box::new(ftp));
        }
        
        if config.pop3.enabled {
            let pop3 = Pop3Proxy::new(config.pop3.clone(), self.auth.clone(), self.bandwidth.clone()).await?;
            self.services.write().await.push(Box::new(pop3));
        }
        
        if config.smtp.enabled {
            let smtp = SmtpProxy::new(config.smtp.clone(), self.auth.clone(), self.bandwidth.clone()).await?;
            self.services.write().await.push(Box::new(smtp));
        }
        
        if config.tunnel.tcp_enabled {
            let tcp_tunnel = TcpTunnel::new(config.tunnel.clone(), self.auth.clone(), self.bandwidth.clone()).await?;
            self.services.write().await.push(Box::new(tcp_tunnel));
        }
        
        if config.tunnel.udp_enabled {
            let udp_tunnel = UdpTunnel::new(config.tunnel.clone(), self.auth.clone(), self.bandwidth.clone()).await?;
            self.services.write().await.push(Box::new(udp_tunnel));
        }

        // Start all services
        for service in self.services.write().await.iter_mut() {
            service.start().await?;
        }

        info!("3proxy service started with {} services", self.services.read().await.len());
        Ok(())
    }

    pub async fn stop(&mut self) -> Result<()> {
        info!("Stopping 3proxy service");
        
        for service in self.services.write().await.iter_mut() {
            service.stop().await?;
        }

        Ok(())
    }

    pub async fn reload(&mut self) -> Result<()> {
        info!("Reloading 3proxy configuration");
        // Stop all services and restart with new config
        self.stop().await?;
        self.start().await?;
        Ok(())
    }

    /// Health check for runit supervision
    pub async fn health_check(&self) -> HealthStatus {
        let mut status = HealthStatus::healthy();
        
        let services = self.services.read().await;
        for service in services.iter() {
            let name = service.name();
            if service.is_running().await {
                status.add_check(name, true, &format!("{} running", name));
            } else {
                status.add_check(name, false, &format!("{} not running", name));
            }
        }

        status
    }
}

/// Trait for proxy services
#[async_trait::async_trait]
pub trait ProxyService {
    fn name(&self) -> &str;
    async fn start(&mut self) -> Result<()>;
    async fn stop(&mut self) -> Result<()>;
    async fn is_running(&self) -> bool;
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