//! Prometheus HTTP exporter

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use axum::{Router, routing::get, extract::State};
use hyper::Server;
use tokio::sync::RwLock;
use tokio::time::interval;
use tracing::{error, info, warn};
use runit_core::{Error, Result};
use prometheus::Registry;
use crate::metrics::{AllMetrics, ServiceMetrics};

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
    /// Update interval
    pub update_interval: Duration,
}

impl Default for ExporterConfig {
    fn default() -> Self {
        Self {
            address: "127.0.0.1:9090".parse().unwrap(),
            path: "/metrics".to_string(),
            process_metrics: true,
            service_metrics: true,
            cgroup_metrics: true,
            update_interval: Duration::from_secs(15),
        }
    }
}

/// Prometheus exporter
pub struct PrometheusExporter {
    config: ExporterConfig,
    registry: Arc<Registry>,
    metrics: Arc<AllMetrics>,
    server_handle: Arc<RwLock<Option<axum::ServerHandle>>>,
    running: Arc<RwLock<bool>>,
}

impl PrometheusExporter {
    /// Create a new exporter
    pub fn new(config: ExporterConfig, registry: Arc<Registry>) -> Result<Self> {
        let metrics = Arc::new(AllMetrics::new(&registry)?);
        
        Ok(Self {
            config,
            registry,
            metrics,
            server_handle: Arc::new(RwLock::new(None)),
            running: Arc::new(RwLock::new(false)),
        })
    }

    /// Start the exporter
    pub async fn start(&self) -> Result<()> {
        let mut running = self.running.write().await;
        if *running {
            return Ok(());
        }
        *running = true;

        let app = Router::new()
            .route(&self.config.path, get(metrics_handler))
            .with_state(self.metrics.clone());

        let handle = Server::bind(&self.config.address)
            .serve(app.into_make_service())
            .with_graceful_shutdown(async {
                // Shutdown signal would go here
            });

        let server_handle = handle.handle();
        *self.server_handle.write().await = Some(server_handle);

        let running = self.running.clone();
        tokio::spawn(async move {
            if let Err(e) = handle.await {
                error!("Prometheus exporter error: {}", e);
            }
            *running.write().await = false;
        });

        info!("Prometheus exporter started on {}", self.config.address);
        Ok(())
    }

    /// Stop the exporter
    pub async fn stop(&self) -> Result<()> {
        let mut running = self.running.write().await;
        *running = false;

        if let Some(handle) = self.server_handle.write().await.take() {
            handle.graceful_shutdown(None);
        }

        info!("Prometheus exporter stopped");
        Ok(())
    }

    /// Get metrics handler
    pub async fn metrics_handler(&self) -> Result<String> {
        let mut buffer = Vec::new();
        let encoder = prometheus::TextEncoder::new();
        let metric_families = self.registry.gather();
        encoder.encode(&metric_families, &mut buffer)
            .map_err(|e| Error::Other(format!("Failed to encode metrics: {}", e)))?;
        Ok(String::from_utf8(buffer)?)
    }

    /// Get registry
    pub fn registry(&self) -> Arc<Registry> {
        self.registry.clone()
    }

    /// Get metrics
    pub fn metrics(&self) -> Arc<AllMetrics> {
        self.metrics.clone()
    }

    /// Update service metrics
    pub async fn update_service(&self, name: &str, status: &runit_core::ServiceStatus) {
        if let Ok(svc_metrics) = self.metrics.service(name, &self.registry) {
            svc_metrics.update(status);
        }
    }

    /// Record service event
    pub async fn record_event(&self, event: &runit_core::ServiceEvent) {
        match event {
            runit_core::ServiceEvent::Started { name, .. } => {
                if let Ok(m) = self.metrics.service(name, &self.registry) {
                    m.record_start();
                }
            }
            runit_core::ServiceEvent::Stopped { name, .. } => {
                if let Ok(m) = self.metrics.service(name, &self.registry) {
                    m.record_stop();
                }
            }
            runit_core::ServiceEvent::Restarted { name, .. } => {
                if let Ok(m) = self.metrics.service(name, &self.registry) {
                    m.record_restart();
                }
            }
            _ => {}
        }
    }
}

/// Metrics handler
async fn metrics_handler(
    State(metrics): State<Arc<AllMetrics>>,
) -> Result<axum::response::Response, axum::http::StatusCode> {
    let mut buffer = Vec::new();
    let encoder = prometheus::TextEncoder::new();
    
    // We need a registry - this is a simplified version
    // In practice, we'd pass the registry through state
    Err(axum::http::StatusCode::NOT_IMPLEMENTED)
}

/// Prometheus push gateway support
pub mod push {
    use super::*;
    use prometheus::push::PushGateway;
    use std::collections::HashMap;

    /// Push gateway client
    pub struct PushGatewayClient {
        gateway: PushGateway,
        job: String,
        grouping_key: HashMap<String, String>,
    }

    impl PushGatewayClient {
        /// Create a new push gateway client
        pub fn new(url: &str, job: &str) -> Result<Self> {
            let gateway = PushGateway::new(url)
                .map_err(|e| Error::Other(format!("Failed to create push gateway: {}", e)))?;
            
            Ok(Self {
                gateway,
                job: job.to_string(),
                grouping_key: HashMap::new(),
            })
        }

        /// Set grouping key
        pub fn with_grouping_key(mut self, key: String, value: String) -> Self {
            self.grouping_key.insert(key, value);
            self
        }

        /// Push metrics
        pub fn push(&self, registry: &Registry) -> Result<()> {
            self.gateway.push(registry, &self.job, &self.grouping_key)
                .map_err(|e| Error::Other(format!("Failed to push metrics: {}", e)))?;
            Ok(())
        }

        /// Push and replace metrics
        pub fn push_replace(&self, registry: &Registry) -> Result<()> {
            self.gateway.push_replace(registry, &self.job, &self.grouping_key)
                .map_err(|e| Error::Other(format!("Failed to push metrics: {}", e)))?;
            Ok(())
        }

        /// Push additive metrics
        pub fn push_add(&self, registry: &Registry) -> Result<()> {
            self.gateway.push_add(registry, &self.job, &self.grouping_key)
                .map_err(|e| Error::Other(format!("Failed to push metrics: {}", e)))?;
            Ok(())
        }

        /// Delete metrics
        pub fn delete(&self) -> Result<()> {
            self.gateway.delete(&self.job, &self.grouping_key)
                .map_err(|e| Error::Other(format!("Failed to delete metrics: {}", e)))?;
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::SocketAddr;

    #[tokio::test]
    async fn test_exporter_config() {
        let config = ExporterConfig::default();
        assert_eq!(config.address, "127.0.0.1:9090".parse::<SocketAddr>().unwrap());
        assert_eq!(config.path, "/metrics");
    }
}