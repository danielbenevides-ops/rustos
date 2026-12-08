//! RustOS Envoy - Pure Rust Envoy-compatible service proxy
//! xDS API, L3/L4/L7 proxy, service discovery, circuit breaking

mod config;
mod listener;
mod cluster;
mod route;
mod filter;
mod http;
mod tcp;
mod tls;
mod health;
mod circuit_breaker;
mod rate_limit;
mod tracing;
mod metrics;
mod xds;
mod runit;

pub use config::{EnvoyConfig, AdminConfig, StaticResourcesConfig, DynamicResourcesConfig};
pub use listener::{Listener, ListenerFilter, FilterChain, Filter};
pub use cluster::{Cluster, ClusterType, LoadAssignment, Endpoint, HealthCheck as ClusterHealthCheck};
pub use route::{RouteConfig, VirtualHost, Route, RouteMatch, RouteAction, RetryPolicy};
pub use filter::{HttpFilter, NetworkFilter, FilterConfig, FilterFactory};
pub use http::{HttpConnectionManager, HttpFilterConfig, RouterConfig, CorsConfig};
pub use tcp::{TcpProxy, TcpProxyConfig, AccessLog as TcpAccessLog};
pub use tls::{TlsContext, TlsCertificate, TlsValidationContext, AlpnProtocols};
pub use health::{HealthChecker, HealthCheckConfig, HealthStatus as EndpointHealthStatus};
pub use circuit_breaker::{CircuitBreaker, CircuitBreakerConfig, Thresholds};
pub use rate_limit::{RateLimitService, RateLimitConfig, RateLimitAction};
pub use tracing::{TracingConfig, TracingProvider, SpanContext};
pub use metrics::{MetricsConfig, StatsSink, StatsFlushInterval};
pub use xds::{XdsClient, XdsConfig, AdsConfig, LdsConfig, CdsConfig, EdsConfig, RdsConfig};
pub use error::{EnvoyError, Result};
pub use runit::{EnvoyRunitService, create_runit_service};

use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{info, error, warn};

/// Main Envoy service manager
pub struct EnvoyService {
    config: Arc<RwLock<EnvoyConfig>>,
    listeners: Arc<tokio::sync::RwLock<Vec<Listener>>>,
    clusters: Arc<tokio::sync::RwLock<Vec<Cluster>>>,
    xds_client: Option<XdsClient>,
    admin_server: Option<AdminServer>,
}

impl EnvoyService {
    pub fn new(config: EnvoyConfig) -> Result<Self> {
        let xds_client = if config.dynamic_resources.enabled {
            Some(XdsClient::new(config.dynamic_resources.clone())?)
        } else {
            None
        };

        let admin_server = if config.admin.enabled {
            Some(AdminServer::new(config.admin.clone())?)
        } else {
            None
        };

        Ok(Self {
            config: Arc::new(RwLock::new(config)),
            listeners: Arc::new(tokio::sync::RwLock::new(Vec::new())),
            clusters: Arc::new(tokio::sync::RwLock::new(Vec::new())),
            xds_client,
            admin_server,
        })
    }

    pub async fn start(&mut self) -> Result<()> {
        info!("Starting Envoy service");
        
        let config = self.config.read().await.clone();
        
        // Initialize static clusters
        for cluster_config in &config.static_resources.clusters {
            let cluster = Cluster::new(cluster_config.clone()).await?;
            self.clusters.write().await.push(cluster);
        }
        
        // Initialize static listeners
        for listener_config in &config.static_resources.listeners {
            let listener = Listener::new(listener_config.clone(), self.clusters.clone()).await?;
            self.listeners.write().await.push(listener);
        }

        // Start xDS client
        if let Some(xds) = &mut self.xds_client {
            xds.start().await?;
            info!("xDS client started");
        }

        // Start admin server
        if let Some(admin) = &mut self.admin_server {
            admin.start().await?;
            info!("Admin server started on {}", config.admin.address);
        }

        // Start listeners
        for listener in self.listeners.write().await.iter_mut() {
            listener.start().await?;
        }

        // Start clusters (health checking)
        for cluster in self.clusters.write().await.iter_mut() {
            cluster.start_health_checks().await?;
        }

        info!("Envoy service started with {} listeners, {} clusters", 
              self.listeners.read().await.len(), self.clusters.read().await.len());
        Ok(())
    }

    pub async fn stop(&mut self) -> Result<()> {
        info!("Stopping Envoy service");
        
        for listener in self.listeners.write().await.iter_mut() {
            listener.stop().await?;
        }
        
        for cluster in self.clusters.write().await.iter_mut() {
            cluster.stop().await?;
        }
        
        if let Some(xds) = &mut self.xds_client {
            xds.stop().await?;
        }
        
        if let Some(admin) = &mut self.admin_server {
            admin.stop().await?;
        }

        Ok(())
    }

    pub async fn reload(&mut self) -> Result<()> {
        info!("Reloading Envoy configuration");
        
        // Hot restart via xDS or static config reload
        let config = self.config.read().await.clone();
        
        // Create new clusters
        let new_clusters = Arc::new(tokio::sync::RwLock::new(Vec::new()));
        for cluster_config in &config.static_resources.clusters {
            let cluster = Cluster::new(cluster_config.clone()).await?;
            new_clusters.write().await.push(cluster);
        }
        
        // Create new listeners
        let new_listeners = Arc::new(tokio::sync::RwLock::new(Vec::new()));
        for listener_config in &config.static_resources.listeners {
            let listener = Listener::new(listener_config.clone(), new_clusters.clone()).await?;
            new_listeners.write().await.push(listener);
        }

        // Start new listeners
        for listener in new_listeners.write().await.iter_mut() {
            listener.start().await?;
        }

        // Start new cluster health checks
        for cluster in new_clusters.write().await.iter_mut() {
            cluster.start_health_checks().await?;
        }

        // Swap atomically
        *self.clusters.write().await = Arc::try_unwrap(new_clusters).unwrap().into_inner();
        *self.listeners.write().await = Arc::try_unwrap(new_listeners).unwrap().into_inner();

        Ok(())
    }

    /// Health check for runit supervision
    pub async fn health_check(&self) -> HealthStatus {
        let mut status = HealthStatus::healthy();
        
        // Check listeners
        let listeners = self.listeners.read().await;
        let mut running_listeners = 0;
        for listener in listeners.iter() {
            if listener.is_running().await {
                running_listeners += 1;
            }
        }
        if running_listeners == listeners.len() && !listeners.is_empty() {
            status.add_check("listeners", true, &format!("{}/{} listeners running", running_listeners, listeners.len()));
        } else if listeners.is_empty() {
            status.add_check("listeners", false, "No listeners configured");
        } else {
            status.add_check("listeners", false, &format!("{}/{} listeners running", running_listeners, listeners.len()));
        }
        
        // Check clusters
        let clusters = self.clusters.read().await;
        let mut healthy_clusters = 0;
        for cluster in clusters.iter() {
            if cluster.healthy_endpoints() > 0 {
                healthy_clusters += 1;
            }
        }
        if healthy_clusters == clusters.len() && !clusters.is_empty() {
            status.add_check("clusters", true, &format!("{}/{} clusters healthy", healthy_clusters, clusters.len()));
        } else if clusters.is_empty() {
            status.add_check("clusters", false, "No clusters configured");
        } else {
            status.add_check("clusters", false, &format!("{}/{} clusters healthy", healthy_clusters, clusters.len()));
        }

        // Check xDS
        if let Some(xds) = &self.xds_client {
            if xds.is_connected().await {
                status.add_check("xds", true, "xDS connected");
            } else {
                status.add_check("xds", false, "xDS disconnected");
            }
        }

        status
    }
}

/// Admin server for stats/health
struct AdminServer {
    config: AdminConfig,
    handle: Option<tokio::task::JoinHandle<()>>,
}

impl AdminServer {
    fn new(config: AdminConfig) -> Result<Self> {
        Ok(Self { config, handle: None })
    }

    async fn start(&mut self) -> Result<()> {
        // Start HTTP server on admin address
        Ok(())
    }

    async fn stop(&mut self) -> Result<()> {
        if let Some(handle) = self.handle.take() {
            handle.abort();
        }
        Ok(())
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