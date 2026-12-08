//! Prometheus metrics exporter for runit services

pub mod exporter;
pub mod metrics;
pub mod collector;

pub use exporter::{PrometheusExporter, ExporterConfig};
pub use metrics::{ServiceMetrics, CgroupMetrics, ProcessMetrics, SystemMetrics};
pub use collector::{MetricsCollector, CollectorConfig};

use runit_core::{ServiceStatus, ResourceUsage};
use runit_health::HealthStatus;
use runit_cgroups::CgroupManager;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;
use prometheus::{Registry, Counter, Gauge, Histogram, HistogramOpts, GaugeVec, CounterVec, HistogramVec};
use metrics::{Unit, Counter as MetricsCounter, Gauge as MetricsGauge, Histogram as MetricsHistogram};
use metrics_exporter_prometheus::PrometheusBuilder;
use axum::{Router, routing::get, response::IntoResponse};
use hyper::Server;
use std::net::SocketAddr;
use tracing::{debug, info, warn};
use chrono::{DateTime, Utc};

/// Prometheus exporter for runit
pub struct PrometheusExporter {
    /// Configuration
    config: ExporterConfig,
    /// Prometheus registry
    registry: Arc<Registry>,
    /// Metrics
    metrics: Arc<ExporterMetrics>,
    /// Metrics collector
    collector: Arc<MetricsCollector>,
    /// HTTP server handle
    server_handle: Option<tokio::task::JoinHandle<()>>,
}

/// Exporter configuration
#[derive(Debug, Clone)]
pub struct ExporterConfig {
    /// Listen address
    pub address: SocketAddr,
    /// Metrics path
    pub path: String,
    /// Enable process metrics
    pub process_metrics: bool,
    /// Enable service metrics
    pub service_metrics: bool,
    /// Enable cgroup metrics
    pub cgroup_metrics: bool,
    /// Enable system metrics
    pub system_metrics: bool,
    /// Scrape interval
    pub scrape_interval: std::time::Duration,
    /// Custom labels
    pub labels: std::collections::HashMap<String, String>,
}

impl Default for ExporterConfig {
    fn default() -> Self {
        Self {
            address: "127.0.0.1:9090".parse().unwrap(),
            path: "/metrics".to_string(),
            process_metrics: true,
            service_metrics: true,
            cgroup_metrics: true,
            system_metrics: true,
            scrape_interval: std::time::Duration::from_secs(15),
            labels: std::collections::HashMap::new(),
        }
    }
}

/// Exporter metrics
struct ExporterMetrics {
    // Service metrics
    service_up: GaugeVec,
    service_state: GaugeVec,
    service_pid: GaugeVec,
    service_restart_count: CounterVec,
    service_uptime: GaugeVec,
    service_start_time: GaugeVec,
    
    // Health metrics
    service_health: GaugeVec,
    service_health_failures: CounterVec,
    service_health_duration: HistogramVec,
    
    // Resource metrics
    service_cpu_percent: GaugeVec,
    service_memory_bytes: GaugeVec,
    service_memory_limit: GaugeVec,
    service_cpu_quota: GaugeVec,
    service_cpu_period: GaugeVec,
    service_threads: GaugeVec,
    service_open_fds: GaugeVec,
    
    // Cgroup metrics
    cgroup_memory_usage: GaugeVec,
    cgroup_memory_limit: GaugeVec,
    cgroup_cpu_usage: GaugeVec,
    cgroup_cpu_limit: GaugeVec,
    cgroup_pids: GaugeVec,
    cgroup_io_read: CounterVec,
    cgroup_io_write: CounterVec,
    
    // Process metrics
    process_cpu_seconds: CounterVec,
    process_memory_bytes: GaugeVec,
    process_fds: GaugeVec,
    process_threads: GaugeVec,
    process_start_time: GaugeVec,
    
    // System metrics
    system_cpu_usage: Gauge,
    system_memory_usage: Gauge,
    system_memory_total: Gauge,
    system_disk_usage: GaugeVec,
    system_network_rx: CounterVec,
    system_network_tx: CounterVec,
    
    // Exporter metrics
    exporter_scrapes_total: Counter,
    exporter_scrape_duration: Histogram,
    exporter_up: Gauge,
}

impl ExporterMetrics {
    fn new(registry: &Registry) -> Result<Self, prometheus::Error> {
        Ok(Self {
            service_up: GaugeVec::new(
                prometheus::Opts::new("runit_service_up", "Whether the service is up (1) or down (0)"),
                &["service", "tree"],
            )?,
            service_state: GaugeVec::new(
                prometheus::Opts::new("runit_service_state", "Service state (0=down, 1=starting, 2=running, 3=stopping, 4=failed, 5=paused, 6=restarting, 7=health_checking)"),
                &["service", "tree"],
            )?,
            service_pid: GaugeVec::new(
                prometheus::Opts::new("runit_service_pid", "Process ID of the service"),
                &["service", "tree"],
            )?,
            service_restart_count: CounterVec::new(
                prometheus::Opts::new("runit_service_restart_count_total", "Total number of service restarts"),
                &["service", "tree"],
            )?,
            service_uptime: GaugeVec::new(
                prometheus::Opts::new("runit_service_uptime_seconds", "Service uptime in seconds"),
                &["service", "tree"],
            )?,
            service_start_time: GaugeVec::new(
                prometheus::Opts::new("runit_service_start_time_seconds", "Service start time (Unix timestamp)"),
                &["service", "tree"],
            )?,
            
            service_health: GaugeVec::new(
                prometheus::Opts::new("runit_service_health", "Service health status (1=healthy, 0=unhealthy)"),
                &["service", "tree"],
            )?,
            service_health_failures: CounterVec::new(
                prometheus::Opts::new("runit_service_health_failures_total", "Total health check failures"),
                &["service", "tree"],
            )?,
            service_health_duration: HistogramVec::new(
                HistogramOpts::new("runit_service_health_check_duration_seconds", "Health check duration"),
                &["service", "tree"],
            )?,
            
            service_cpu_percent: GaugeVec::new(
                prometheus::Opts::new("runit_service_cpu_percent", "Service CPU usage percentage"),
                &["service", "tree"],
            )?,
            service_memory_bytes: GaugeVec::new(
                prometheus::Opts::new("runit_service_memory_bytes", "Service memory usage in bytes"),
                &["service", "tree"],
            )?,
            service_memory_limit: GaugeVec::new(
                prometheus::Opts::new("runit_service_memory_limit_bytes", "Service memory limit in bytes"),
                &["service", "tree"],
            )?,
            service_cpu_quota: GaugeVec::new(
                prometheus::Opts::new("runit_service_cpu_quota_microseconds", "Service CPU quota in microseconds"),
                &["service", "tree"],
            )?,
            service_cpu_period: GaugeVec::new(
                prometheus::Opts::new("runit_service_cpu_period_microseconds", "Service CPU period in microseconds"),
                &["service", "tree"],
            )?,
            service_threads: GaugeVec::new(
                prometheus::Opts::new("runit_service_threads", "Number of threads in service"),
                &["service", "tree"],
            )?,
            service_open_fds: GaugeVec::new(
                prometheus::Opts::new("runit_service_open_fds", "Number of open file descriptors"),
                &["service", "tree"],
            )?,
            
            cgroup_memory_usage: GaugeVec::new(
                prometheus::Opts::new("runit_cgroup_memory_usage_bytes", "Cgroup memory usage"),
                &["service", "tree"],
            )?,
            cgroup_memory_limit: GaugeVec::new(
                prometheus::Opts::new("runit_cgroup_memory_limit_bytes", "Cgroup memory limit"),
                &["service", "tree"],
            )?,
            cgroup_cpu_usage: GaugeVec::new(
                prometheus::Opts::new("runit_cgroup_cpu_usage_microseconds", "Cgroup CPU usage"),
                &["service", "tree"],
            )?,
            cgroup_cpu_limit: GaugeVec::new(
                prometheus::Opts::new("runit_cgroup_cpu_limit_microseconds", "Cgroup CPU limit"),
                &["service", "tree"],
            )?,
            cgroup_pids: GaugeVec::new(
                prometheus::Opts::new("runit_cgroup_pids", "Cgroup process count"),
                &["service", "tree"],
            )?,
            cgroup_io_read: CounterVec::new(
                prometheus::Opts::new("runit_cgroup_io_read_bytes_total", "Cgroup I/O read bytes"),
                &["service", "tree"],
            )?,
            cgroup_io_write: CounterVec::new(
                prometheus::Opts::new("runit_cgroup_io_write_bytes_total", "Cgroup I/O write bytes"),
                &["service", "tree"],
            )?,
            
            process_cpu_seconds: CounterVec::new(
                prometheus::Opts::new("runit_process_cpu_seconds_total", "Process CPU time"),
                &["service", "tree"],
            )?,
            process_memory_bytes: GaugeVec::new(
                prometheus::Opts::new("runit_process_memory_bytes", "Process memory usage"),
                &["service", "tree"],
            )?,
            process_fds: GaugeVec::new(
                prometheus::Opts::new("runit_process_open_fds", "Process open file descriptors"),
                &["service", "tree"],
            )?,
            process_threads: GaugeVec::new(
                prometheus::Opts::new("runit_process_threads", "Process thread count"),
                &["service", "tree"],
            )?,
            process_start_time: GaugeVec::new(
                prometheus::Opts::new("runit_process_start_time_seconds", "Process start time"),
                &["service", "tree"],
            )?,
            
            system_cpu_usage: Gauge::new(
                prometheus::Opts::new("runit_system_cpu_usage_percent", "System CPU usage percentage"),
                )?,
            system_memory_usage: Gauge::new(
                prometheus::Opts::new("runit_system_memory_usage_bytes", "System memory usage"),
                )?,
            system_memory_total: Gauge::new(
                prometheus::Opts::new("runit_system_memory_total_bytes", "System total memory"),
                )?,
            system_disk_usage: GaugeVec::new(
                prometheus::Opts::new("runit_system_disk_usage_bytes", "System disk usage"),
                &["device", "mountpoint"],
            )?,
            system_network_rx: CounterVec::new(
                prometheus::Opts::new("runit_system_network_receive_bytes_total", "Network receive bytes"),
                &["interface"],
            )?,
            system_network_tx: CounterVec::new(
                prometheus::Opts::new("runit_system_network_transmit_bytes_total", "Network transmit bytes"),
                &["interface"],
            )?,
            
            exporter_scrapes_total: Counter::new(
                prometheus::Opts::new("runit_exporter_scrapes_total", "Total number of scrapes"),
            )?,
            exporter_scrape_duration: Histogram::new(
                HistogramOpts::new("runit_exporter_scrape_duration_seconds", "Scrape duration"),
            )?,
            exporter_up: Gauge::new(
                prometheus::Opts::new("runit_exporter_up", "Whether the exporter is up"),
            )?,
        })
    }
}

impl PrometheusExporter {
    /// Create a new Prometheus exporter
    pub fn new(config: ExporterConfig) -> Result<Self> {
        let registry = Arc::new(Registry::new());
        let metrics = Arc::new(ExporterMetrics::new(&registry)?);
        let collector = Arc::new(MetricsCollector::new(CollectorConfig::default()));
        
        // Register metrics
        registry.register(metrics.service_up.clone())?;
        registry.register(metrics.service_state.clone())?;
        registry.register(metrics.service_pid.clone())?;
        registry.register(metrics.service_restart_count.clone())?;
        registry.register(metrics.service_uptime.clone())?;
        registry.register(metrics.service_start_time.clone())?;
        registry.register(metrics.service_health.clone())?;
        registry.register(metrics.service_health_failures.clone())?;
        registry.register(metrics.service_health_duration.clone())?;
        registry.register(metrics.service_cpu_percent.clone())?;
        registry.register(metrics.service_memory_bytes.clone())?;
        registry.register(metrics.service_memory_limit.clone())?;
        registry.register(metrics.service_cpu_quota.clone())?;
        registry.register(metrics.service_cpu_period.clone())?;
        registry.register(metrics.service_threads.clone())?;
        registry.register(metrics.service_open_fds.clone())?;
        registry.register(metrics.cgroup_memory_usage.clone())?;
        registry.register(metrics.cgroup_memory_limit.clone())?;
        registry.register(metrics.cgroup_cpu_usage.clone())?;
        registry.register(metrics.cgroup_cpu_limit.clone())?;
        registry.register(metrics.cgroup_pids.clone())?;
        registry.register(metrics.cgroup_io_read.clone())?;
        registry.register(metrics.cgroup_io_write.clone())?;
        registry.register(metrics.process_cpu_seconds.clone())?;
        registry.register(metrics.process_memory_bytes.clone())?;
        registry.register(metrics.process_fds.clone())?;
        registry.register(metrics.process_threads.clone())?;
        registry.register(metrics.process_start_time.clone())?;
        registry.register(metrics.system_cpu_usage.clone())?;
        registry.register(metrics.system_memory_usage.clone())?;
        registry.register(metrics.system_memory_total.clone())?;
        registry.register(metrics.system_disk_usage.clone())?;
        registry.register(metrics.system_network_rx.clone())?;
        registry.register(metrics.system_network_tx.clone())?;
        registry.register(metrics.exporter_scrapes_total.clone())?;
        registry.register(metrics.exporter_scrape_duration.clone())?;
        registry.register(metrics.exporter_up.clone())?;

        Ok(Self {
            config,
            registry,
            metrics,
            collector,
            server_handle: None,
        })
    }

    /// Start the exporter HTTP server
    pub async fn start(&mut self) -> Result<()> {
        let registry = self.registry.clone();
        let config = self.config.clone();
        let metrics = self.metrics.clone();
        
        let app = Router::new()
            .route(&config.path, get(move || {
                let registry = registry.clone();
                async move {
                    let encoder = prometheus::TextEncoder::new();
                    let metric_families = registry.gather();
                    let mut buffer = Vec::new();
                    encoder.encode(&metric_families, &mut buffer).unwrap();
                    String::from_utf8(buffer).unwrap().into_response()
                }
            }))
            .route("/health", get(|| async { "OK".into_response() }));

        let addr = config.address;
        let server = Server::bind(&addr).serve(app.into_make_service());
        
        let handle = tokio::spawn(async move {
            if let Err(e) = server.await {
                warn!("Prometheus exporter server error: {}", e);
            }
        });
        
        self.server_handle = Some(handle);
        self.metrics.exporter_up.set(1);
        
        info!("Prometheus exporter started on http://{}{}", addr, config.path);
        Ok(())
    }

    /// Stop the exporter
    pub async fn stop(&mut self) -> Result<()> {
        self.metrics.exporter_up.set(0);
        if let Some(handle) = self.server_handle.take() {
            handle.abort();
        }
        info!("Prometheus exporter stopped");
        Ok(())
    }

    /// Update service metrics
    pub fn update_service(&self, status: &ServiceStatus, tree: &str, health: Option<HealthStatus>, resource: Option<&ResourceUsage>) {
        let labels = &[status.name.as_str(), tree];
        
        // Service up/down
        self.metrics.service_up.with_label_values(labels).set(if status.state.is_active() { 1.0 } else { 0.0 });
        
        // Service state
        self.metrics.service_state.with_label_values(labels).set(status.state as i64 as f64);
        
        // PID
        if let Some(pid) = status.pid {
            self.metrics.service_pid.with_label_values(labels).set(pid as f64);
        }
        
        // Restart count
        self.metrics.service_restart_count.with_label_values(labels).inc_by(status.restart_count as f64);
        
        // Uptime
        if let Some(uptime) = status.uptime {
            self.metrics.service_uptime.with_label_values(labels).set(uptime as f64);
        }
        
        // Start time
        if let Some(started) = status.started_at {
            self.metrics.service_start_time.with_label_values(labels).set(started.timestamp() as f64);
        }
        
        // Health
        if let Some(health) = health {
            self.metrics.service_health.with_label_values(labels).set(if health == HealthStatus::Healthy { 1.0 } else { 0.0 });
        }
        
        // Resource usage
        if let Some(resource) = resource {
            self.metrics.service_cpu_percent.with_label_values(labels).set(resource.cpu_percent);
            self.metrics.service_memory_bytes.with_label_values(labels).set(resource.memory_bytes as f64);
            if let Some(limit) = resource.memory_limit {
                self.metrics.service_memory_limit.with_label_values(labels).set(limit as f64);
            }
            if let Some(quota) = resource.cpu_quota {
                self.metrics.service_cpu_quota.with_label_values(labels).set(quota as f64);
            }
            if let Some(period) = resource.cpu_period {
                self.metrics.service_cpu_period.with_label_values(labels).set(period as f64);
            }
            self.metrics.service_threads.with_label_values(labels).set(resource.num_threads as f64);
            self.metrics.service_open_fds.with_label_values(labels).set(resource.open_fds as f64);
        }
    }

    /// Update cgroup metrics
    pub fn update_cgroup(&self, service: &str, tree: &str, usage: &cgroups::v2::Cgroup) {
        let labels = &[service, tree];
        
        if let Ok(stat) = usage.memory_stat() {
            self.metrics.cgroup_memory_usage.with_label_values(labels).set(stat.current as f64);
            if let Some(limit) = stat.max {
                self.metrics.cgroup_memory_limit.with_label_values(labels).set(limit as f64);
            }
        }
        
        if let Ok(stat) = usage.cpu_stat() {
            self.metrics.cgroup_cpu_usage.with_label_values(labels).set(stat.usage_usec as f64);
        }
        
        if let Ok(pids) = usage.pids_current() {
            self.metrics.cgroup_pids.with_label_values(labels).set(pids as f64);
        }
        
        // I/O stats would need to be collected differently
    }

    /// Record health check
    pub fn record_health_check(&self, service: &str, tree: &str, healthy: bool, duration: std::time::Duration) {
        let labels = &[service, tree];
        
        self.metrics.service_health.with_label_values(labels).set(if healthy { 1.0 } else { 0.0 });
        if !healthy {
            self.metrics.service_health_failures.with_label_values(labels).inc();
        }
        self.metrics.service_health_duration.with_label_values(labels).observe(duration.as_secs_f64());
    }

    /// Record scrape
    pub fn record_scrape(&self, duration: std::time::Duration) {
        self.metrics.exporter_scrapes_total.inc();
        self.metrics.exporter_scrape_duration.observe(duration.as_secs_f64());
    }

    /// Get registry for custom metrics
    pub fn registry(&self) -> &Registry {
        &self.registry
    }
}

/// Metrics collector configuration
#[derive(Debug, Clone)]
pub struct CollectorConfig {
    /// Collection interval
    pub interval: std::time::Duration,
    /// Enable process metrics collection
    pub process_metrics: bool,
    /// Enable cgroup metrics collection
    pub cgroup_metrics: bool,
    /// Enable system metrics collection
    pub system_metrics: bool,
}

impl Default for CollectorConfig {
    fn default() -> Self {
        Self {
            interval: std::time::Duration::from_secs(15),
            process_metrics: true,
            cgroup_metrics: true,
            system_metrics: true,
        }
    }
}

/// Metrics collector
pub struct MetricsCollector {
    config: CollectorConfig,
    cgroup_manager: Option<Arc<CgroupManager>>,
}

impl MetricsCollector {
    pub fn new(config: CollectorConfig) -> Self {
        Self {
            config,
            cgroup_manager: None,
        }
    }

    pub fn with_cgroup_manager(mut self, mgr: Arc<CgroupManager>) -> Self {
        self.cgroup_manager = Some(mgr);
        self
    }

    pub async fn collect(&self) -> Result<CollectedMetrics> {
        let mut metrics = CollectedMetrics::default();
        
        if self.config.process_metrics {
            metrics.process = self.collect_process_metrics().await?;
        }
        
        if self.config.cgroup_metrics {
            metrics.cgroup = self.collect_cgroup_metrics().await?;
        }
        
        if self.config.system_metrics {
            metrics.system = self.collect_system_metrics().await?;
        }
        
        Ok(metrics)
    }

    async fn collect_process_metrics(&self) -> Result<ProcessMetrics> {
        // Collect process metrics from /proc
        Ok(ProcessMetrics::default())
    }

    async fn collect_cgroup_metrics(&self) -> Result<CgroupMetrics> {
        // Collect cgroup metrics
        Ok(CgroupMetrics::default())
    }

    async fn collect_system_metrics(&self) -> Result<SystemMetrics> {
        // Collect system metrics
        Ok(SystemMetrics::default())
    }
}

/// Collected metrics
#[derive(Debug, Default)]
pub struct CollectedMetrics {
    pub process: ProcessMetrics,
    pub cgroup: CgroupMetrics,
    pub system: SystemMetrics,
}

/// Service metrics
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct ServiceMetrics {
    pub name: String,
    pub state: String,
    pub pid: Option<u32>,
    pub uptime: Option<u64>,
    pub restart_count: u32,
    pub cpu_percent: f64,
    pub memory_bytes: u64,
    pub memory_limit: Option<u64>,
    pub health: String,
}

/// Cgroup metrics
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct CgroupMetrics {
    pub memory_usage: u64,
    pub memory_limit: Option<u64>,
    pub cpu_usage: u64,
    pub cpu_limit: Option<u64>,
    pub pids: u64,
    pub io_read: u64,
    pub io_write: u64,
}

/// Process metrics
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct ProcessMetrics {
    pub cpu_time: u64,
    pub memory: u64,
    pub fds: u32,
    pub threads: u32,
    pub start_time: Option<DateTime<Utc>>,
}

/// System metrics
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct SystemMetrics {
    pub cpu_percent: f64,
    pub memory_used: u64,
    pub memory_total: u64,
    pub disk_usage: Vec<DiskUsage>,
    pub network: NetworkMetrics,
}

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct DiskUsage {
    pub device: String,
    pub mountpoint: String,
    pub total: u64,
    pub used: u64,
    pub free: u64,
}

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct NetworkMetrics {
    pub rx_bytes: u64,
    pub tx_bytes: u64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::SocketAddr;

    #[test]
    fn test_exporter_config_default() {
        let config = ExporterConfig::default();
        assert_eq!(config.address, "127.0.0.1:9090".parse::<SocketAddr>().unwrap());
        assert_eq!(config.path, "/metrics");
        assert!(config.process_metrics);
        assert!(config.service_metrics);
    }

    #[tokio::test]
    async fn test_exporter_creation() {
        let config = ExporterConfig::default();
        let exporter = PrometheusExporter::new(config);
        assert!(exporter.is_ok());
    }
}