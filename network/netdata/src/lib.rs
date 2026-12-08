//! RustOS Netdata - Pure Rust Netdata-compatible real-time monitoring
//! Per-second metrics, web dashboard, streaming, alarms

mod config;
mod collector;
mod chart;
mod alarm;
mod stream;
mod web;
mod db;
mod plugin;
mod system;
mod runit;

pub use config::{NetdataConfig, WebConfig, StreamConfig, DbConfig, AlarmConfig, PluginConfig};
pub use collector::{Collector, CollectorContext, MetricCollector, CollectionResult};
pub use chart::{Chart, ChartType, Dimension, Family, Context, Units};
pub use alarm::{Alarm, AlarmTemplate, Notification, Recipient, Silence};
pub use stream::{StreamClient, StreamServer, StreamConfig as StreamClientConfig, Replication};
pub use web::{WebServer, ApiRouter, StaticFiles, WebSocketHandler, Badges};
pub use db::{MetricDb, Engine, Retention, Compression, TieredStorage};
pub use plugin::{Plugin, PluginManager, PythonPlugin, GoPlugin, NodejsPlugin, BashPlugin};
pub use system::{SystemCollector, CpuCollector, MemCollector, DiskCollector, NetCollector, 
                  ProcessCollector, AppCollector, ContainerCollector};
pub use error::{NetdataError, Result};
pub use runit::{NetdataRunitService, create_runit_service};

use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{info, error, warn};

/// Main Netdata service manager
pub struct NetdataService {
    config: Arc<RwLock<NetdataConfig>>,
    collectors: Arc<tokio::sync::RwLock<Vec<Box<dyn MetricCollector + Send + Sync>>>>,
    web_server: Option<WebServer>,
    stream_client: Option<StreamClient>,
    stream_server: Option<StreamServer>,
    db: Arc<MetricDb>,
    alarm_manager: Arc<AlarmManager>,
    plugin_manager: Option<PluginManager>,
}

impl NetdataService {
    pub fn new(config: NetdataConfig) -> Result<Self> {
        let db = Arc::new(MetricDb::new(config.db.clone())?);
        let alarm_manager = Arc::new(AlarmManager::new(config.alarm.clone(), db.clone())?);
        
        let web_server = if config.web.enabled {
            Some(WebServer::new(config.web.clone(), db.clone(), alarm_manager.clone())?)
        } else {
            None
        };
        
        let stream_client = if config.stream.client_enabled {
            Some(StreamClient::new(config.stream.client.clone())?)
        } else {
            None
        };
        
        let stream_server = if config.stream.server_enabled {
            Some(StreamServer::new(config.stream.server.clone(), db.clone())?)
        } else {
            None
        };
        
        let plugin_manager = if config.plugins.enabled {
            Some(PluginManager::new(config.plugins.clone())?)
        } else {
            None
        };

        Ok(Self {
            config: Arc::new(RwLock::new(config)),
            collectors: Arc::new(tokio::sync::RwLock::new(Vec::new())),
            web_server,
            stream_client,
            stream_server,
            db,
            alarm_manager,
            plugin_manager,
        })
    }

    pub async fn start(&mut self) -> Result<()> {
        info!("Starting Netdata service");
        
        let config = self.config.read().await.clone();
        
        // Load system collectors
        self.load_system_collectors(&config).await?;
        
        // Load external plugins
        if let Some(pm) = &mut self.plugin_manager {
            pm.load_plugins().await?;
            for plugin in pm.plugins() {
                self.collectors.write().await.push(plugin.clone());
            }
        }

        // Start database
        self.db.start().await?;
        
        // Start alarm manager
        self.alarm_manager.start().await?;
        
        // Start web server
        if let Some(web) = &mut self.web_server {
            web.start().await?;
            info!("Web server started on {}", config.web.bind_to);
        }
        
        // Start stream client
        if let Some(client) = &mut self.stream_client {
            client.connect().await?;
            info!("Stream client connected to {}", client.destination());
        }
        
        // Start stream server
        if let Some(server) = &mut self.stream_server {
            server.start().await?;
            info!("Stream server listening on {}", server.address());
        }

        // Start all collectors
        for collector in self.collectors.write().await.iter_mut() {
            collector.start().await?;
        }

        info!("Netdata service started with {} collectors", self.collectors.read().await.len());
        Ok(())
    }

    pub async fn stop(&mut self) -> Result<()> {
        info!("Stopping Netdata service");
        
        for collector in self.collectors.write().await.iter_mut() {
            collector.stop().await?;
        }
        
        if let Some(web) = &mut self.web_server {
            web.stop().await?;
        }
        
        if let Some(client) = &mut self.stream_client {
            client.disconnect().await?;
        }
        
        if let Some(server) = &mut self.stream_server {
            server.stop().await?;
        }
        
        self.alarm_manager.stop().await?;
        self.db.stop().await?;

        if let Some(pm) = &mut self.plugin_manager {
            pm.unload_plugins().await?;
        }

        Ok(())
    }

    pub async fn reload(&mut self) -> Result<()> {
        info!("Reloading Netdata configuration");
        
        // Stop collectors
        for collector in self.collectors.write().await.iter_mut() {
            collector.stop().await?;
        }
        self.collectors.write().await.clear();
        
        let config = self.config.read().await.clone();
        self.load_system_collectors(&config).await?;
        
        if let Some(pm) = &mut self.plugin_manager {
            pm.reload(&config.plugins).await?;
            for plugin in pm.plugins() {
                self.collectors.write().await.push(plugin.clone());
            }
        }
        
        // Restart collectors
        for collector in self.collectors.write().await.iter_mut() {
            collector.start().await?;
        }

        // Reload web, stream, alarms
        if let Some(web) = &mut self.web_server {
            web.reload(config.web.clone()).await?;
        }
        self.alarm_manager.reload(config.alarm.clone()).await?;

        Ok(())
    }

    async fn load_system_collectors(&mut self, config: &NetdataConfig) -> Result<()> {
        let mut collectors = self.collectors.write().await;
        
        // Core system collectors
        collectors.push(Box::new(CpuCollector::new(config.collectors.cpu.clone())?));
        collectors.push(Box::new(MemCollector::new(config.collectors.memory.clone())?));
        collectors.push(Box::new(DiskCollector::new(config.collectors.disk.clone())?));
        collectors.push(Box::new(NetCollector::new(config.collectors.network.clone())?));
        collectors.push(Box::new(ProcessCollector::new(config.collectors.processes.clone())?));
        
        // Application collectors
        if config.collectors.apps.enabled {
            collectors.push(Box::new(AppCollector::new(config.collectors.apps.clone())?));
        }
        
        // Container collectors
        if config.collectors.containers.enabled {
            collectors.push(Box::new(ContainerCollector::new(config.collectors.containers.clone())?));
        }

        Ok(())
    }

    /// Get database reference for queries
    pub fn database(&self) -> Arc<MetricDb> {
        self.db.clone()
    }

    /// Get alarm manager
    pub fn alarms(&self) -> Arc<AlarmManager> {
        self.alarm_manager.clone()
    }

    /// Health check for runit supervision
    pub async fn health_check(&self) -> HealthStatus {
        let mut status = HealthStatus::healthy();
        
        // Check collectors
        let collectors = self.collectors.read().await;
        let mut running = 0;
        for c in collectors.iter() {
            if c.is_running().await {
                running += 1;
            }
        }
        if running == collectors.len() && !collectors.is_empty() {
            status.add_check("collectors", true, &format!("{}/{} collectors running", running, collectors.len()));
        } else if collectors.is_empty() {
            status.add_check("collectors", false, "No collectors loaded");
        } else {
            status.add_check("collectors", false, &format!("{}/{} collectors running", running, collectors.len()));
        }
        
        // Check database
        if let Err(e) = self.db.health_check().await {
            status.add_check("database", false, &format!("DB error: {}", e));
        } else {
            status.add_check("database", true, "Database healthy");
        }
        
        // Check web server
        if let Some(web) = &self.web_server {
            if web.is_running().await {
                status.add_check("web", true, "Web server running");
            } else {
                status.add_check("web", false, "Web server stopped");
            }
        }
        
        // Check streaming
        if let Some(client) = &self.stream_client {
            if client.is_connected().await {
                status.add_check("stream_client", true, "Stream client connected");
            } else {
                status.add_check("stream_client", false, "Stream client disconnected");
            }
        }

        status
    }
}

/// Alarm manager
pub struct AlarmManager {
    config: AlarmConfig,
    db: Arc<MetricDb>,
    running: Arc<parking_lot::RwLock<bool>>,
}

impl AlarmManager {
    pub fn new(config: AlarmConfig, db: Arc<MetricDb>) -> Result<Self> {
        Ok(Self { config, db, running: Arc::new(parking_lot::RwLock::new(false)) })
    }

    pub async fn start(&self) -> Result<()> {
        *self.running.write() = true;
        Ok(())
    }

    pub async fn stop(&self) -> Result<()> {
        *self.running.write() = false;
        Ok(())
    }

    pub async fn reload(&self, config: AlarmConfig) -> Result<()> {
        // Reload alarm templates
        Ok(())
    }

    pub fn is_running(&self) -> bool {
        *self.running.read()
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