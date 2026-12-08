//! RustOS collectd - Pure Rust collectd-compatible system statistics collection
//! Plugin-based architecture, network transport, RRDtool/Graphite/InfluxDB output

mod config;
mod plugin;
mod cpu;
mod memory;
mod disk;
mod network;
mod load;
mod processes;
mod swap;
mod interface;
mod thermal;
mod battery;
mod cpu_freq;
mod df;
mod entropy;
mod irq;
mod memory_ps;
mod numa;
mod openvpn;
mod ping;
mod protocols;
mod rrdtool;
mod sensors;
mod smart;
mod table;
mod tail;
mod tcpconns;
mod unixsock;
mod uptime;
mod users;
mod vmem;
mod write;
mod network_client;
mod runit;

pub use config::{CollectdConfig, PluginConfig, GlobalConfig, IntervalConfig};
pub use plugin::{Plugin, PluginContext, PluginRegistration, Value, ValueList, DataSet};
pub use cpu::CpuPlugin;
pub use memory::MemoryPlugin;
pub use disk::DiskPlugin;
pub use network::NetworkPlugin;
pub use load::LoadPlugin;
pub use processes::ProcessesPlugin;
pub use swap::SwapPlugin;
pub use interface::InterfacePlugin;
pub use thermal::ThermalPlugin;
pub use battery::BatteryPlugin;
pub use cpu_freq::CpuFreqPlugin;
pub use df::DfPlugin;
pub use entropy::EntropyPlugin;
pub use irq::IrqPlugin;
pub use memory_ps::MemoryPsPlugin;
pub use numa::NumaPlugin;
pub use openvpn::OpenVpnPlugin;
pub use ping::PingPlugin;
pub use protocols::ProtocolsPlugin;
pub use rrdtool::RrdToolPlugin;
pub use sensors::SensorsPlugin;
pub use smart::SmartPlugin;
pub use table::TablePlugin;
pub use tail::TailPlugin;
pub use tcpconns::TcpConnsPlugin;
pub use unixsock::UnixSockPlugin;
pub use uptime::UptimePlugin;
pub use users::UsersPlugin;
pub use vmem::VmemPlugin;
pub use write::{WritePlugin, WriteHttp, WriteGraphite, WriteInfluxDB, WritePrometheus, WriteRiemann};
pub use network_client::NetworkClient;
pub use error::{CollectdError, Result};
pub use runit::{CollectdRunitService, create_runit_service};

use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{info, error, warn};

/// Main collectd service manager
pub struct CollectdService {
    config: Arc<RwLock<CollectdConfig>>,
    plugins: Arc<tokio::sync::RwLock<Vec<Box<dyn Plugin + Send + Sync>>>>,
    write_plugins: Arc<tokio::sync::RwLock<Vec<Box<dyn WritePlugin + Send + Sync>>>>,
    network_client: Option<NetworkClient>,
    unix_sock: Option<UnixSockPlugin>,
}

impl CollectdService {
    pub fn new(config: CollectdConfig) -> Result<Self> {
        let network_client = if config.network.enabled {
            Some(NetworkClient::new(config.network.clone())?)
        } else {
            None
        };
        
        let unix_sock = if config.unix_sock.enabled {
            Some(UnixSockPlugin::new(config.unix_sock.clone())?)
        } else {
            None
        };

        Ok(Self {
            config: Arc::new(RwLock::new(config)),
            plugins: Arc::new(tokio::sync::RwLock::new(Vec::new())),
            write_plugins: Arc::new(tokio::sync::RwLock::new(Vec::new())),
            network_client,
            unix_sock,
        })
    }

    pub async fn start(&mut self) -> Result<()> {
        info!("Starting collectd service");
        
        let config = self.config.read().await.clone();
        
        // Load read plugins
        self.load_read_plugins(&config).await?;
        
        // Load write plugins
        self.load_write_plugins(&config).await?;
        
        // Start network client
        if let Some(client) = &mut self.network_client {
            client.start().await?;
            info!("Network client started");
        }
        
        // Start unix socket
        if let Some(sock) = &mut self.unix_sock {
            sock.start().await?;
            info!("Unix socket started on {}", sock.path());
        }

        // Start all plugins
        for plugin in self.plugins.write().await.iter_mut() {
            plugin.start().await?;
        }
        
        for plugin in self.write_plugins.write().await.iter_mut() {
            plugin.start().await?;
        }

        info!("collectd service started with {} read plugins, {} write plugins", 
              self.plugins.read().await.len(), self.write_plugins.read().await.len());
        Ok(())
    }

    pub async fn stop(&mut self) -> Result<()> {
        info!("Stopping collectd service");
        
        for plugin in self.plugins.write().await.iter_mut() {
            plugin.stop().await?;
        }
        
        for plugin in self.write_plugins.write().await.iter_mut() {
            plugin.stop().await?;
        }
        
        if let Some(client) = &mut self.network_client {
            client.stop().await?;
        }
        
        if let Some(sock) = &mut self.unix_sock {
            sock.stop().await?;
        }

        Ok(())
    }

    pub async fn reload(&mut self) -> Result<()> {
        info!("Reloading collectd configuration");
        
        // Stop all plugins
        self.stop().await?;
        
        // Clear and reload
        self.plugins.write().await.clear();
        self.write_plugins.write().await.clear();
        
        let config = self.config.read().await.clone();
        self.load_read_plugins(&config).await?;
        self.load_write_plugins(&config).await?;
        
        // Restart plugins
        for plugin in self.plugins.write().await.iter_mut() {
            plugin.start().await?;
        }
        
        for plugin in self.write_plugins.write().await.iter_mut() {
            plugin.start().await?;
        }

        Ok(())
    }

    async fn load_read_plugins(&mut self, config: &CollectdConfig) -> Result<()> {
        let mut plugins = self.plugins.write().await;
        
        // Built-in plugins based on config
        if config.plugins.cpu { plugins.push(Box::new(CpuPlugin::new(config.plugins.cpu_config.clone())?)); }
        if config.plugins.memory { plugins.push(Box::new(MemoryPlugin::new(config.plugins.memory_config.clone())?)); }
        if config.plugins.disk { plugins.push(Box::new(DiskPlugin::new(config.plugins.disk_config.clone())?)); }
        if config.plugins.network { plugins.push(Box::new(NetworkPlugin::new(config.plugins.network_config.clone())?)); }
        if config.plugins.load { plugins.push(Box::new(LoadPlugin::new(config.plugins.load_config.clone())?)); }
        if config.plugins.processes { plugins.push(Box::new(ProcessesPlugin::new(config.plugins.processes_config.clone())?)); }
        if config.plugins.swap { plugins.push(Box::new(SwapPlugin::new(config.plugins.swap_config.clone())?)); }
        if config.plugins.interface { plugins.push(Box::new(InterfacePlugin::new(config.plugins.interface_config.clone())?)); }
        if config.plugins.thermal { plugins.push(Box::new(ThermalPlugin::new(config.plugins.thermal_config.clone())?)); }
        if config.plugins.battery { plugins.push(Box::new(BatteryPlugin::new(config.plugins.battery_config.clone())?)); }
        if config.plugins.cpu_freq { plugins.push(Box::new(CpuFreqPlugin::new(config.plugins.cpu_freq_config.clone())?)); }
        if config.plugins.df { plugins.push(Box::new(DfPlugin::new(config.plugins.df_config.clone())?)); }
        if config.plugins.entropy { plugins.push(Box::new(EntropyPlugin::new(config.plugins.entropy_config.clone())?)); }
        if config.plugins.irq { plugins.push(Box::new(IrqPlugin::new(config.plugins.irq_config.clone())?)); }
        if config.plugins.memory_ps { plugins.push(Box::new(MemoryPsPlugin::new(config.plugins.memory_ps_config.clone())?)); }
        if config.plugins.numa { plugins.push(Box::new(NumaPlugin::new(config.plugins.numa_config.clone())?)); }
        if config.plugins.openvpn { plugins.push(Box::new(OpenVpnPlugin::new(config.plugins.openvpn_config.clone())?)); }
        if config.plugins.ping { plugins.push(Box::new(PingPlugin::new(config.plugins.ping_config.clone())?)); }
        if config.plugins.protocols { plugins.push(Box::new(ProtocolsPlugin::new(config.plugins.protocols_config.clone())?)); }
        if config.plugins.sensors { plugins.push(Box::new(SensorsPlugin::new(config.plugins.sensors_config.clone())?)); }
        if config.plugins.smart { plugins.push(Box::new(SmartPlugin::new(config.plugins.smart_config.clone())?)); }
        if config.plugins.table { plugins.push(Box::new(TablePlugin::new(config.plugins.table_config.clone())?)); }
        if config.plugins.tail { plugins.push(Box::new(TailPlugin::new(config.plugins.tail_config.clone())?)); }
        if config.plugins.tcpconns { plugins.push(Box::new(TcpConnsPlugin::new(config.plugins.tcpconns_config.clone())?)); }
        if config.plugins.uptime { plugins.push(Box::new(UptimePlugin::new(config.plugins.uptime_config.clone())?)); }
        if config.plugins.users { plugins.push(Box::new(UsersPlugin::new(config.plugins.users_config.clone())?)); }
        if config.plugins.vmem { plugins.push(Box::new(VmemPlugin::new(config.plugins.vmem_config.clone())?)); }

        Ok(())
    }

    async fn load_write_plugins(&mut self, config: &CollectdConfig) -> Result<()> {
        let mut plugins = self.write_plugins.write().await;
        
        if config.plugins.rrdtool { plugins.push(Box::new(RrdToolPlugin::new(config.plugins.rrdtool_config.clone())?)); }
        if config.plugins.write_http { plugins.push(Box::new(WriteHttp::new(config.plugins.write_http_config.clone())?)); }
        if config.plugins.write_graphite { plugins.push(Box::new(WriteGraphite::new(config.plugins.write_graphite_config.clone())?)); }
        if config.plugins.write_influxdb { plugins.push(Box::new(WriteInfluxDB::new(config.plugins.write_influxdb_config.clone())?)); }
        if config.plugins.write_prometheus { plugins.push(Box::new(WritePrometheus::new(config.plugins.write_prometheus_config.clone())?)); }
        if config.plugins.write_riemann { plugins.push(Box::new(WriteRiemann::new(config.plugins.write_riemann_config.clone())?)); }

        Ok(())
    }

    /// Health check for runit supervision
    pub async fn health_check(&self) -> HealthStatus {
        let mut status = HealthStatus::healthy();
        
        // Check read plugins
        let plugins = self.plugins.read().await;
        let mut running_plugins = 0;
        for plugin in plugins.iter() {
            if plugin.is_running().await {
                running_plugins += 1;
            }
        }
        if running_plugins == plugins.len() && !plugins.is_empty() {
            status.add_check("read_plugins", true, &format!("{}/{} read plugins running", running_plugins, plugins.len()));
        } else if plugins.is_empty() {
            status.add_check("read_plugins", false, "No read plugins loaded");
        } else {
            status.add_check("read_plugins", false, &format!("{}/{} read plugins running", running_plugins, plugins.len()));
        }
        
        // Check write plugins
        let write_plugins = self.write_plugins.read().await;
        let mut running_write = 0;
        for plugin in write_plugins.iter() {
            if plugin.is_running().await {
                running_write += 1;
            }
        }
        if running_write == write_plugins.len() && !write_plugins.is_empty() {
            status.add_check("write_plugins", true, &format!("{}/{} write plugins running", running_write, write_plugins.len()));
        } else if write_plugins.is_empty() {
            status.add_check("write_plugins", false, "No write plugins loaded");
        } else {
            status.add_check("write_plugins", false, &format!("{}/{} write plugins running", running_write, write_plugins.len()));
        }

        // Check network
        if let Some(client) = &self.network_client {
            if client.is_connected().await {
                status.add_check("network", true, "Network client connected");
            } else {
                status.add_check("network", false, "Network client disconnected");
            }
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