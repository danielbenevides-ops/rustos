//! RustOS HAProxy - Pure Rust HAProxy-compatible load balancer
//! Layer 4/7 load balancing with health checks, SSL termination

mod config;
mod frontend;
mod backend;
mod server;
mod health;
mod acl;
mod stick;
mod stats;
mod runit;

pub use config::{HaproxyConfig, GlobalConfig, DefaultsConfig, FrontendConfig, BackendConfig, ServerConfig};
pub use frontend::{Frontend, FrontendMode, BindConfig, SslConfig};
pub use backend::{Backend, BalanceAlgorithm, LoadBalancer};
pub use server::{Server, ServerState, HealthCheckConfig};
pub use health::{HealthCheck, HealthCheckType, HealthStatus as BackendHealthStatus};
pub use acl::{Acl, AclCriterion, AclType};
pub use stick::{StickTable, StickTableType, StickMatch};
pub use stats::{Stats, StatsSocket, Metrics};
pub use error::{HaproxyError, Result};
pub use runit::{HaproxyRunitService, create_runit_service};

use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{info, error, warn};

/// Main HAProxy service manager
pub struct HaproxyService {
    config: Arc<RwLock<HaproxyConfig>>,
    frontends: Arc<tokio::sync::RwLock<Vec<Frontend>>>,
    backends: Arc<tokio::sync::RwLock<Vec<Backend>>>,
    stats: Arc<Stats>,
}

impl HaproxyService {
    pub fn new(config: HaproxyConfig) -> Result<Self> {
        let stats = Arc::new(Stats::new(config.stats.clone()));
        
        Ok(Self {
            config: Arc::new(RwLock::new(config)),
            frontends: Arc::new(tokio::sync::RwLock::new(Vec::new())),
            backends: Arc::new(tokio::sync::RwLock::new(Vec::new())),
            stats,
        })
    }

    pub async fn start(&mut self) -> Result<()> {
        info!("Starting HAProxy service");
        
        let config = self.config.read().await.clone();
        
        // Initialize backends
        for backend_config in &config.backends {
            let backend = Backend::new(backend_config.clone(), self.stats.clone()).await?;
            self.backends.write().await.push(backend);
        }
        
        // Initialize frontends
        for frontend_config in &config.frontends {
            let backend_refs = self.get_backend_refs(&frontend_config.backend_names).await;
            let frontend = Frontend::new(frontend_config.clone(), backend_refs, self.stats.clone()).await?;
            self.frontends.write().await.push(frontend);
        }
        
        // Start stats socket
        if config.stats.enabled {
            self.stats.start().await?;
            info!("HAProxy stats socket started on {}", config.stats.socket_path);
        }

        // Start health checks
        self.start_health_checks().await?;

        info!("HAProxy service started with {} frontends, {} backends", 
              self.frontends.read().await.len(), self.backends.read().await.len());
        Ok(())
    }

    pub async fn stop(&mut self) -> Result<()> {
        info!("Stopping HAProxy service");
        
        // Stop frontends
        for frontend in self.frontends.write().await.iter_mut() {
            frontend.stop().await?;
        }
        
        // Stop backends
        for backend in self.backends.write().await.iter_mut() {
            backend.stop().await?;
        }
        
        // Stop stats
        self.stats.stop().await?;

        Ok(())
    }

    pub async fn reload(&mut self) -> Result<()> {
        info!("Reloading HAProxy configuration");
        
        // Graceful reload - start new workers, drain old
        let config = self.config.read().await.clone();
        
        // Create new frontends/backends
        let new_frontends = Arc::new(tokio::sync::RwLock::new(Vec::new()));
        let new_backends = Arc::new(tokio::sync::RwLock::new(Vec::new()));
        
        for backend_config in &config.backends {
            let backend = Backend::new(backend_config.clone(), self.stats.clone()).await?;
            new_backends.write().await.push(backend);
        }
        
        for frontend_config in &config.frontends {
            let backend_refs = self.get_backend_refs_from(&new_backends, &frontend_config.backend_names).await;
            let frontend = Frontend::new(frontend_config.clone(), backend_refs, self.stats.clone()).await?;
            new_frontends.write().await.push(frontend);
        }
        
        // Swap atomically
        *self.frontends.write().await = Arc::try_unwrap(new_frontends).unwrap().into_inner();
        *self.backends.write().await = Arc::try_unwrap(new_backends).unwrap().into_inner();
        
        // Restart health checks
        self.start_health_checks().await?;

        Ok(())
    }

    async fn get_backend_refs(&self, names: &[String]) -> Vec<Arc<Backend>> {
        let backends = self.backends.read().await;
        names.iter()
            .filter_map(|name| backends.iter().find(|b| b.name() == name).map(Arc::new))
            .collect()
    }

    async fn get_backend_refs_from(&self, backends: &Arc<tokio::sync::RwLock<Vec<Backend>>>, names: &[String]) -> Vec<Arc<Backend>> {
        let backends = backends.read().await;
        names.iter()
            .filter_map(|name| backends.iter().find(|b| b.name() == name).map(Arc::new))
            .collect()
    }

    async fn start_health_checks(&self) -> Result<()> {
        for backend in self.backends.read().await.iter() {
            backend.start_health_checks().await?;
        }
        Ok(())
    }

    /// Get statistics
    pub async fn stats(&self) -> StatsSnapshot {
        self.stats.snapshot().await
    }

    /// Health check for runit supervision
    pub async fn health_check(&self) -> HealthStatus {
        let mut status = HealthStatus::healthy();
        
        // Check frontends
        let frontends = self.frontends.read().await;
        let mut running_frontends = 0;
        for frontend in frontends.iter() {
            if frontend.is_running().await {
                running_frontends += 1;
            }
        }
        if running_frontends == frontends.len() && !frontends.is_empty() {
            status.add_check("frontends", true, &format!("{}/{} frontends running", running_frontends, frontends.len()));
        } else if frontends.is_empty() {
            status.add_check("frontends", false, "No frontends configured");
        } else {
            status.add_check("frontends", false, &format!("{}/{} frontends running", running_frontends, frontends.len()));
        }
        
        // Check backends
        let backends = self.backends.read().await;
        let mut healthy_backends = 0;
        for backend in backends.iter() {
            if backend.healthy_servers() > 0 {
                healthy_backends += 1;
            }
        }
        if healthy_backends == backends.len() && !backends.is_empty() {
            status.add_check("backends", true, &format!("{}/{} backends healthy", healthy_backends, backends.len()));
        } else if backends.is_empty() {
            status.add_check("backends", false, "No backends configured");
        } else {
            status.add_check("backends", false, &format!("{}/{} backends healthy", healthy_backends, backends.len()));
        }

        status
    }
}

/// Statistics snapshot
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct StatsSnapshot {
    pub frontends: Vec<FrontendStats>,
    pub backends: Vec<BackendStats>,
    pub timestamp: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct FrontendStats {
    pub name: String,
    pub sessions_current: u64,
    pub sessions_total: u64,
    pub bytes_in: u64,
    pub bytes_out: u64,
    pub request_rate: f64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct BackendStats {
    pub name: String,
    pub servers_total: usize,
    pub servers_healthy: usize,
    pub sessions_current: u64,
    pub sessions_total: u64,
    pub bytes_in: u64,
    pub bytes_out: u64,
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