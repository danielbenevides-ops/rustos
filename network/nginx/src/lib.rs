//! RustOS nginx - Pure Rust nginx-compatible web server and reverse proxy
//! HTTP/1.1, HTTP/2, WebSocket, SSL/TLS, load balancing

mod config;
mod server;
mod location;
mod upstream;
mod proxy;
mod ssl;
mod rewrite;
mod cache;
mod rate_limit;
mod auth;
mod logging;
mod runit;

pub use config::{NginxConfig, MainConfig, HttpConfig, ServerConfig, LocationConfig, UpstreamConfig};
pub use server::{HttpServer, VirtualHost, ServerBlock};
pub use location::{Location, LocationMatch, LocationModifier};
pub use upstream::{Upstream, UpstreamServer, LoadBalanceMethod, HealthCheck as UpstreamHealthCheck};
pub use proxy::{ProxyPass, ProxyConfig, ProxyHeaders, ProxyBuffering};
pub use ssl::{SslConfig, SslCertificate, SslProtocol, SslCipher};
pub use rewrite::{RewriteRule, RewriteFlags, ReturnCode};
pub use cache::{CacheConfig, CacheKey, CacheZone, CacheControl};
pub use rate_limit::{RateLimit, RateLimitZone, RateLimitKey};
pub use auth::{AuthConfig, AuthBasic, AuthRequest, AuthJwt};
pub use logging::{AccessLog, ErrorLog, LogFormat, LogLevel};
pub use error::{NginxError, Result};
pub use runit::{NginxRunitService, create_runit_service};

use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{info, error, warn};

/// Main nginx service manager
pub struct NginxService {
    config: Arc<RwLock<NginxConfig>>,
    servers: Arc<tokio::sync::RwLock<Vec<HttpServer>>>,
    upstreams: Arc<tokio::sync::RwLock<Vec<Upstream>>>,
}

impl NginxService {
    pub fn new(config: NginxConfig) -> Result<Self> {
        Ok(Self {
            config: Arc::new(RwLock::new(config)),
            servers: Arc::new(tokio::sync::RwLock::new(Vec::new())),
            upstreams: Arc::new(tokio::sync::RwLock::new(Vec::new())),
        })
    }

    pub async fn start(&mut self) -> Result<()> {
        info!("Starting nginx service");
        
        let config = self.config.read().await.clone();
        
        // Initialize upstreams
        for upstream_config in &config.http.upstreams {
            let upstream = Upstream::new(upstream_config.clone()).await?;
            self.upstreams.write().await.push(upstream);
        }
        
        // Initialize servers
        for server_config in &config.http.servers {
            let upstream_refs = self.get_upstream_refs(&server_config.upstream_names).await;
            let server = HttpServer::new(server_config.clone(), upstream_refs).await?;
            self.servers.write().await.push(server);
        }

        // Start all servers
        for server in self.servers.write().await.iter_mut() {
            server.start().await?;
        }

        info!("nginx service started with {} servers, {} upstreams", 
              self.servers.read().await.len(), self.upstreams.read().await.len());
        Ok(())
    }

    pub async fn stop(&mut self) -> Result<()> {
        info!("Stopping nginx service");
        
        for server in self.servers.write().await.iter_mut() {
            server.stop().await?;
        }

        Ok(())
    }

    pub async fn reload(&mut self) -> Result<()> {
        info!("Reloading nginx configuration");
        
        // Graceful reload - start new workers, drain old connections
        let config = self.config.read().await.clone();
        
        // Create new upstreams
        let new_upstreams = Arc::new(tokio::sync::RwLock::new(Vec::new()));
        for upstream_config in &config.http.upstreams {
            let upstream = Upstream::new(upstream_config.clone()).await?;
            new_upstreams.write().await.push(upstream);
        }
        
        // Create new servers
        let new_servers = Arc::new(tokio::sync::RwLock::new(Vec::new()));
        for server_config in &config.http.servers {
            let upstream_refs = self.get_upstream_refs_from(&new_upstreams, &server_config.upstream_names).await;
            let server = HttpServer::new(server_config.clone(), upstream_refs).await?;
            new_servers.write().await.push(server);
        }
        
        // Start new servers
        for server in new_servers.write().await.iter_mut() {
            server.start().await?;
        }
        
        // Swap atomically
        *self.servers.write().await = Arc::try_unwrap(new_servers).unwrap().into_inner();
        *self.upstreams.write().await = Arc::try_unwrap(new_upstreams).unwrap().into_inner();
        
        // Stop old servers gracefully
        // (handled by HttpServer drop impl with drain timeout)

        Ok(())
    }

    async fn get_upstream_refs(&self, names: &[String]) -> Vec<Arc<Upstream>> {
        let upstreams = self.upstreams.read().await;
        names.iter()
            .filter_map(|name| upstreams.iter().find(|u| u.name() == name).map(Arc::new))
            .collect()
    }

    async fn get_upstream_refs_from(&self, upstreams: &Arc<tokio::sync::RwLock<Vec<Upstream>>>, names: &[String]) -> Vec<Arc<Upstream>> {
        let upstreams = upstreams.read().await;
        names.iter()
            .filter_map(|name| upstreams.iter().find(|u| u.name() == name).map(Arc::new))
            .collect()
    }

    /// Health check for runit supervision
    pub async fn health_check(&self) -> HealthStatus {
        let mut status = HealthStatus::healthy();
        
        // Check servers
        let servers = self.servers.read().await;
        let mut running_servers = 0;
        for server in servers.iter() {
            if server.is_running().await {
                running_servers += 1;
            }
        }
        if running_servers == servers.len() && !servers.is_empty() {
            status.add_check("servers", true, &format!("{}/{} servers running", running_servers, servers.len()));
        } else if servers.is_empty() {
            status.add_check("servers", false, "No servers configured");
        } else {
            status.add_check("servers", false, &format!("{}/{} servers running", running_servers, servers.len()));
        }
        
        // Check upstreams
        let upstreams = self.upstreams.read().await;
        let mut healthy_upstreams = 0;
        for upstream in upstreams.iter() {
            if upstream.healthy_servers() > 0 {
                healthy_upstreams += 1;
            }
        }
        if healthy_upstreams == upstreams.len() && !upstreams.is_empty() {
            status.add_check("upstreams", true, &format!("{}/{} upstreams healthy", healthy_upstreams, upstreams.len()));
        } else if upstreams.is_empty() {
            status.add_check("upstreams", false, "No upstreams configured");
        } else {
            status.add_check("upstreams", false, &format!("{}/{} upstreams healthy", healthy_upstreams, upstreams.len()));
        }

        status
    }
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