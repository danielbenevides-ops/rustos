//! Prometheus metrics exporter for runit

pub mod metrics;
pub mod exporter;
pub mod collector;

pub use metrics::{RunitMetrics, ServiceMetrics, SystemMetrics};
pub use exporter::{PrometheusExporter, ExporterConfig};
pub use collector::{MetricsCollector, CollectorConfig};

use runit_core::{Error, Result, ServiceStatus, ServiceState};
use std::sync::Arc;
use tokio::sync::RwLock;
use prometheus::{Registry, Encoder, TextEncoder};

/// Prometheus metrics manager
pub struct PrometheusManager {
    exporter: Arc<PrometheusExporter>,
    collector: Arc<MetricsCollector>,
    registry: Arc<Registry>,
}

impl PrometheusManager {
    /// Create a new metrics manager
    pub fn new(config: ExporterConfig) -> Result<Self> {
        let registry = Arc::new(Registry::new());
        let exporter = Arc::new(PrometheusExporter::new(config, registry.clone())?);
        let collector = Arc::new(MetricsCollector::new(registry.clone()));
        
        Ok(Self {
            exporter,
            collector,
            registry,
        })
    }

    /// Start the exporter
    pub async fn start(&self) -> Result<()> {
        self.exporter.start().await?;
        self.collector.start().await?;
        Ok(())
    }

    /// Stop the exporter
    pub async fn stop(&self) -> Result<()> {
        self.exporter.stop().await?;
        self.collector.stop().await?;
        Ok(())
    }

    /// Record service status
    pub fn record_service_status(&self, status: &ServiceStatus) {
        self.collector.record_service_status(status);
    }

    /// Record service event
    pub fn record_service_event(&self, event: &runit_core::ServiceEvent) {
        self.collector.record_service_event(event);
    }

    /// Get metrics as text
    pub fn metrics_text(&self) -> Result<String> {
        let mut buffer = Vec::new();
        let encoder = TextEncoder::new();
        let metric_families = self.registry.gather();
        encoder.encode(&metric_families, &mut buffer)
            .map_err(|e| Error::Other(format!("Failed to encode metrics: {}", e)))?;
        Ok(String::from_utf8(buffer)?)
    }

    /// Get registry
    pub fn registry(&self) -> Arc<Registry> {
        self.registry.clone()
    }
}

/// Metrics handler for HTTP endpoint
pub async fn metrics_handler(
    axum::extract::State(manager): axum::extract::State<Arc<PrometheusManager>>,
) -> Result<axum::response::Response, axum::http::StatusCode> {
    match manager.metrics_text() {
        Ok(text) => Ok(axum::response::Response::builder()
            .header("Content-Type", "text/plain; version=0.0.4")
            .body(text.into())
            .unwrap()),
        Err(_) => Err(axum::http::StatusCode::INTERNAL_SERVER_ERROR),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use runit_core::ServiceStatus;

    #[tokio::test]
    async fn test_prometheus_manager() {
        let config = ExporterConfig::default();
        let manager = PrometheusManager::new(config).unwrap();
        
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
        
        manager.record_service_status(&status);
        
        let metrics = manager.metrics_text().unwrap();
        assert!(metrics.contains("runit_service_up"));
    }
}