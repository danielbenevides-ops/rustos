//! RustOS NTP Service - Pure Rust NTP implementation
//! Supports chrony, ntpsec, openntpd compatible configurations

mod server;
mod client;
mod config;
mod protocol;
mod sources;
mod filtering;
mod runit;

pub use server::NtpServer;
pub use client::NtpClient;
pub use config::{NtpConfig, ServerConfig, ClientConfig, SourceConfig, AllowConfig};
pub use protocol::{NtpPacket, NtpMode, LeapIndicator, Stratum};
pub use sources::{TimeSource, SourceState, SourceSelection};
pub use filtering::{FilterAlgorithm, FilterState};
pub use error::{NtpError, Result};
pub use runit::{NtpRunitService, create_runit_service};

use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{info, error, warn};

/// Main NTP service manager
pub struct NtpService {
    config: Arc<RwLock<NtpConfig>>,
    server: Option<NtpServer>,
    client: Option<NtpClient>,
    sources: Arc<tokio::sync::Mutex<Vec<TimeSource>>>,
}

impl NtpService {
    pub fn new(config: NtpConfig) -> Result<Self> {
        let server = if config.server.enabled {
            Some(NtpServer::new(config.server.clone())?)
        } else {
            None
        };
        
        let client = if config.client.enabled {
            Some(NtpClient::new(config.client.clone())?)
        } else {
            None
        };

        Ok(Self {
            config: Arc::new(RwLock::new(config)),
            server,
            client,
            sources: Arc::new(tokio::sync::Mutex::new(Vec::new())),
        })
    }

    pub async fn start(&mut self) -> Result<()> {
        info!("Starting NTP service");
        
        if let Some(server) = &mut self.server {
            server.start().await?;
            info!("NTP server started on {}", server.bind_address());
        }
        
        if let Some(client) = &mut self.client {
            client.start().await?;
            info!("NTP client started, tracking {} sources", client.source_count());
            
            // Initialize sources
            let mut sources = self.sources.lock().await;
            *sources = client.sources().await;
        }

        Ok(())
    }

    pub async fn stop(&mut self) -> Result<()> {
        info!("Stopping NTP service");
        
        if let Some(server) = &mut self.server {
            server.stop().await?;
        }
        
        if let Some(client) = &mut self.client {
            client.stop().await?;
        }

        Ok(())
    }

    pub async fn reload(&mut self) -> Result<()> {
        info!("Reloading NTP configuration");
        let config = self.config.read().await.clone();
        
        if let Some(server) = &mut self.server {
            server.reload(config.server.clone()).await?;
        }
        
        if let Some(client) = &mut self.client {
            client.reload(config.client.clone()).await?;
            
            let mut sources = self.sources.lock().await;
            *sources = client.sources().await;
        }

        Ok(())
    }

    /// Get current time offset from system clock
    pub async fn time_offset(&self) -> Result<chrono::Duration> {
        if let Some(client) = &self.client {
            client.time_offset().await
        } else {
            Err(NtpError::NotRunning("NTP client not running".into()))
        }
    }

    /// Get synchronization status
    pub async fn sync_status(&self) -> SyncStatus {
        if let Some(client) = &self.client {
            client.sync_status().await
        } else {
            SyncStatus::NotRunning
        }
    }

    /// Health check for runit supervision
    pub async fn health_check(&self) -> HealthStatus {
        let mut status = HealthStatus::healthy();
        
        if let Some(server) = &self.server {
            if !server.is_running().await {
                status.add_check("server", false, "NTP server not running");
            } else {
                status.add_check("server", true, "NTP server running");
            }
        }
        
        if let Some(client) = &self.client {
            let sync_status = client.sync_status().await;
            match sync_status {
                SyncStatus::Synchronized => {
                    status.add_check("client", true, "NTP synchronized");
                }
                SyncStatus::NotSynchronized => {
                    status.add_check("client", false, "NTP not synchronized");
                }
                SyncStatus::NotRunning => {
                    status.add_check("client", false, "NTP client not running");
                }
            }
        }

        // Check sources
        let sources = self.sources.lock().await;
        let reachable = sources.iter().filter(|s| s.reachable).count();
        if reachable == 0 && !sources.is_empty() {
            status.add_check("sources", false, "No reachable time sources");
        } else {
            status.add_check("sources", true, &format!("{}/{} sources reachable", reachable, sources.len()));
        }

        status
    }
}

/// Synchronization status
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SyncStatus {
    Synchronized,
    NotSynchronized,
    NotRunning,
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