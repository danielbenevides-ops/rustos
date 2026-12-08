//! RustOS autossh - Pure Rust autossh implementation
//! Automatic SSH tunnel restart with health monitoring and connection pooling

mod config;
mod monitor;
mod pool;
mod supervisor;
mod runit;

pub use config::{AutosshConfig, TunnelConfig, MonitorConfig, PoolConfig, RestartPolicy};
pub use monitor::{ConnectionMonitor, MonitorConfig as MonitorConfigInner, HealthCheck, CheckResult};
pub use pool::{ConnectionPool, PoolConfig as PoolConfigInner, PooledConnection};
pub use supervisor::{TunnelSupervisor, SupervisorConfig, SupervisionStrategy};
pub use error::{AutosshError, Result};
pub use runit::{AutosshRunitService, create_runit_service};

use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{info, error, warn};

/// Main autossh service manager
pub struct AutosshService {
    config: Arc<RwLock<AutosshConfig>>,
    supervisor: Option<TunnelSupervisor>,
    monitor: Arc<ConnectionMonitor>,
    pool: Option<ConnectionPool>,
}

impl AutosshService {
    pub fn new(config: AutosshConfig) -> Result<Self> {
        let monitor = Arc::new(ConnectionMonitor::new(config.monitor.clone())?);
        let pool = if config.pool.enabled {
            Some(ConnectionPool::new(config.pool.clone(), monitor.clone())?)
        } else {
            None
        };
        
        let supervisor = TunnelSupervisor::new(config.clone(), monitor.clone(), pool.clone())?;

        Ok(Self {
            config: Arc::new(RwLock::new(config)),
            supervisor: Some(supervisor),
            monitor,
            pool,
        })
    }

    pub async fn start(&mut self) -> Result<()> {
        info!("Starting autossh service");
        
        // Start connection monitor
        self.monitor.start().await?;
        
        // Start connection pool
        if let Some(pool) = &mut self.pool {
            pool.start().await?;
        }
        
        // Start tunnel supervisor (manages tunnel lifecycle)
        if let Some(supervisor) = &mut self.supervisor {
            supervisor.start().await?;
        }

        info!("autossh service started with {} tunnels", 
              self.config.read().await.tunnels.len());
        Ok(())
    }

    pub async fn stop(&mut self) -> Result<()> {
        info!("Stopping autossh service");
        
        if let Some(supervisor) = &mut self.supervisor {
            supervisor.stop().await?;
        }
        
        if let Some(pool) = &mut self.pool {
            pool.stop().await?;
        }
        
        self.monitor.stop().await?;

        Ok(())
    }

    pub async fn reload(&mut self) -> Result<()> {
        info!("Reloading autossh configuration");
        
        let config = self.config.read().await.clone();
        
        if let Some(supervisor) = &mut self.supervisor {
            supervisor.reload(config.clone()).await?;
        }
        
        if let Some(pool) = &mut self.pool {
            pool.reload(config.pool.clone()).await?;
        }

        self.monitor.reload(config.monitor.clone()).await?;

        Ok(())
    }

    /// Get tunnel statuses
    pub async fn tunnel_statuses(&self) -> Vec<TunnelStatus> {
        if let Some(supervisor) = &self.supervisor {
            supervisor.tunnel_statuses().await
        } else {
            Vec::new()
        }
    }

    /// Health check for runit supervision
    pub async fn health_check(&self) -> HealthStatus {
        let mut status = HealthStatus::healthy();
        
        if let Some(supervisor) = &self.supervisor {
            let tunnel_statuses = supervisor.tunnel_statuses().await;
            let healthy_tunnels = tunnel_statuses.iter().filter(|s| s.healthy).count();
            let total_tunnels = tunnel_statuses.len();
            
            if healthy_tunnels == total_tunnels && total_tunnels > 0 {
                status.add_check("tunnels", true, &format!("{}/{} tunnels healthy", healthy_tunnels, total_tunnels));
            } else if total_tunnels == 0 {
                status.add_check("tunnels", false, "No tunnels configured");
            } else {
                status.add_check("tunnels", false, &format!("{}/{} tunnels healthy", healthy_tunnels, total_tunnels));
            }
        }
        
        // Check monitor
        if self.monitor.is_running().await {
            status.add_check("monitor", true, "Connection monitor running");
        } else {
            status.add_check("monitor", false, "Connection monitor stopped");
        }
        
        // Check pool
        if let Some(pool) = &self.pool {
            let pool_stats = pool.stats().await;
            if pool_stats.available > 0 {
                status.add_check("pool", true, &format!("Pool: {}/{} connections available", pool_stats.available, pool_stats.total));
            } else {
                status.add_check("pool", false, "Connection pool exhausted");
            }
        }

        status
    }
}

/// Tunnel status
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct TunnelStatus {
    pub name: String,
    pub healthy: bool,
    pub state: TunnelState,
    pub last_check: chrono::DateTime<chrono::Utc>,
    pub restarts: u64,
    pub uptime: chrono::Duration,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TunnelState {
    Starting,
    Running,
    Degraded,
    Failed,
    Stopping,
    Stopped,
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