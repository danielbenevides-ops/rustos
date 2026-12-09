//! Metrics collector for runit services

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;
use tokio::time::interval;
use tracing::{debug, error, info, warn};
use runit_core::{Error, Result, ServiceStatus, ServiceEvent, ServiceState};
use prometheus::Registry;
use crate::metrics::{AllMetrics, ServiceMetrics, SystemMetrics};

/// Collector configuration
#[derive(Debug, Clone)]
pub struct CollectorConfig {
    /// Collection interval
    pub interval: Duration,
    /// Enable process metrics
    pub process_metrics: bool,
    /// Enable service metrics
    pub service_metrics: bool,
    /// Enable cgroup metrics
    pub cgroup_metrics: bool,
}

impl Default for CollectorConfig {
    fn default() -> Self {
        Self {
            interval: Duration::from_secs(15),
            process_metrics: true,
            service_metrics: true,
            cgroup_metrics: true,
        }
    }
}

/// Metrics collector
pub struct MetricsCollector {
    config: CollectorConfig,
    metrics: Arc<AllMetrics>,
    registry: Arc<Registry>,
    services: Arc<RwLock<HashMap<String, ServiceStatus>>>,
    system_metrics: SystemMetrics,
    running: Arc<RwLock<bool>>,
    shutdown_tx: Option<tokio::sync::mpsc::Sender<()>>,
}

impl MetricsCollector {
    /// Create a new collector
    pub fn new(registry: Arc<Registry>) -> Self {
        let system_metrics = SystemMetrics::new(&registry).unwrap();
        let metrics = Arc::new(AllMetrics::new(&registry).unwrap());
        
        Self {
            config: CollectorConfig::default(),
            metrics,
            registry,
            services: Arc::new(RwLock::new(HashMap::new())),
            system_metrics,
            running: Arc::new(RwLock::new(false)),
            shutdown_tx: None,
        }
    }

    /// Set configuration
    pub fn with_config(mut self, config: CollectorConfig) -> Self {
        self.config = config;
        self
    }

    /// Start collecting
    pub async fn start(&self) -> Result<()> {
        let mut running = self.running.write().await;
        if *running {
            return Ok(());
        }
        *running = true;

        let (shutdown_tx, mut shutdown_rx) = tokio::sync::mpsc::channel(1);
        self.shutdown_tx = Some(shutdown_tx);

        let metrics = self.metrics.clone();
        let services = self.services.clone();
        let system_metrics = self.system_metrics.clone();
        let config = self.config.clone();
        let running = self.running.clone();

        tokio::spawn(async move {
            info!("Metrics collector started");
            
            let mut interval = interval(config.interval);
            let start_time = Instant::now();
            
            loop {
                tokio::select! {
                    _ = interval.tick() => {
                        if !*running.read().await {
                            break;
                        }
                        Self::collect(&metrics, &services, &system_metrics, start_time.elapsed().as_secs_f64()).await;
                    }
                    _ = shutdown_rx.recv() => {
                        break;
                    }
                }
            }
            
            info!("Metrics collector stopped");
        });

        Ok(())
    }

    /// Stop collecting
    pub async fn stop(&self) -> Result<()> {
        if let Some(tx) = &self.shutdown_tx {
            let _ = tx.send(()).await;
        }
        
        let mut running = self.running.write().await;
        *running = false;
        Ok(())
    }

    /// Record service status
    pub fn record_service_status(&self, status: &ServiceStatus) {
        let mut services = self.services.blocking_write();
        services.insert(status.name.clone(), status.clone());
        
        // Update metrics immediately
        if let Ok(svc_metrics) = self.metrics.service(&status.name, &self.registry) {
            svc_metrics.update(status);
        }
    }

    /// Record service event
    pub fn record_service_event(&self, event: &ServiceEvent) {
        match event {
            ServiceEvent::Started { name, .. } => {
                if let Ok(m) = self.metrics.service(name, &self.registry) {
                    m.record_start();
                }
            }
            ServiceEvent::Stopped { name, .. } => {
                if let Ok(m) = self.metrics.service(name, &self.registry) {
                    m.record_stop();
                }
            }
            ServiceEvent::Restarted { name, .. } => {
                if let Ok(m) = self.metrics.service(name, &self.registry) {
                    m.record_restart();
                }
            }
            ServiceEvent::HealthCheckFailed { .. } => {
                self.system_metrics.health_check_failures.inc();
            }
            _ => {}
        }
    }

    /// Collect metrics
    async fn collect(
        metrics: &AllMetrics,
        services: &Arc<RwLock<HashMap<String, ServiceStatus>>>,
        system_metrics: &SystemMetrics,
        uptime: f64,
    ) {
        let services = services.read().await;
        let service_list: Vec<_> = services.values().cloned().collect();
        
        system_metrics.update(&service_list, uptime);

        for status in &service_list {
            if let Ok(svc_metrics) = metrics.service(&status.name, &Registry::new()) {
                svc_metrics.update(status);
            }
        }
    }

    /// Get current services
    pub async fn services(&self) -> Vec<ServiceStatus> {
        self.services.read().await.values().cloned().collect()
    }

    /// Get service status
    pub async fn service_status(&self, name: &str) -> Option<ServiceStatus> {
        self.services.read().await.get(name).cloned()
    }

    /// Record health check
    pub fn record_health_check(&self, duration: Duration, success: bool) {
        self.system_metrics.record_health_check(duration.as_secs_f64(), success);
    }

    /// Remove a service
    pub async fn remove_service(&self, name: &str) {
        self.services.write().await.remove(name);
    }
}

/// Service discovery for Prometheus
pub mod discovery {
    use super::*;
    use serde::{Deserialize, Serialize};

    /// Service discovery target
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct Target {
        pub targets: Vec<String>,
        pub labels: HashMap<String, String>,
    }

    /// Discover runit services for Prometheus
    pub fn discover_services(services: &[ServiceStatus], base_url: &str) -> Vec<Target> {
        let mut targets = Vec::new();
        
        // Group by host
        let mut by_host: HashMap<String, Vec<&ServiceStatus>> = HashMap::new();
        
        for service in services {
            if service.state.is_active() {
                let host = service.name.split('@').next().unwrap_or(&service.name);
                by_host.entry(host.to_string()).or_default().push(service);
            }
        }

        for (host, services) in by_host {
            let target_strings: Vec<String> = services.iter()
                .map(|s| format!("{}:{}", base_url, s.pid.unwrap_or(0)))
                .collect();
            
            if !target_strings.is_empty() {
                let mut labels = HashMap::new();
                labels.insert("host".to_string(), host);
                
                targets.push(Target {
                    targets: target_strings,
                    labels,
                });
            }
        }

        targets
    }

    /// Generate Prometheus service discovery file
    pub fn generate_sd_file(services: &[ServiceStatus], base_url: &str) -> Result<String> {
        let targets = discover_services(services, base_url);
        serde_json::to_string_pretty(&targets)
            .map_err(|e| Error::Other(format!("Failed to generate SD file: {}", e)))
    }
}

/// Cgroup metrics collector
#[cfg(feature = "cgroups")]
pub mod cgroup {
    use super::*;
    use crate::runit_cgroups::stats::{CgroupStats, CpuStats, MemoryStats, IoStats, PidStats};

    /// Collect cgroup metrics
    pub fn collect_cgroup_metrics(stats: &CgroupStats, registry: &Registry) -> Result<()> {
        // CPU metrics
        if let Some(cpu) = &stats.cpu {
            // Would create gauges for CPU usage
        }
        
        // Memory metrics
        if let Some(memory) = &stats.memory {
            // Would create gauges for memory usage
        }
        
        // I/O metrics
        if let Some(io) = &stats.io {
            // Would create gauges for I/O
        }
        
        // PID metrics
        if let Some(pids) = &stats.pids {
            // Would create gauges for PIDs
        }
        
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use runit_core::ServiceStatus;
    use std::time::Duration;

    #[test]
    fn test_collector() {
        let registry = Arc::new(Registry::new());
        let collector = MetricsCollector::new(registry);
        
        let status = ServiceStatus {
            name: "test".to_string(),
            state: ServiceState::Running,
            pid: Some(1234),
            exit_code: None,
            started_at: Some(chrono::Utc::now()),
            uptime: Some(100),
            restart_count: 0,
            enabled: true,
            supervised: true,
            dependencies: vec![],
            resource_usage: None,
        };
        
        collector.record_service_status(&status);
    }
}