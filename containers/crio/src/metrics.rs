//! CRI-O Metrics

use std::sync::Arc;
use tokio::sync::RwLock;
use prometheus::{Counter, Gauge, Histogram, HistogramVec, Registry, Encoder, TextEncoder};
use anyhow::Result;
use tracing::info;

/// Metrics collector for CRI-O
pub struct MetricsCollector {
    registry: Registry,
    // Container metrics
    containers_created: Counter,
    containers_started: Counter,
    containers_stopped: Counter,
    containers_removed: Counter,
    // Sandbox metrics
    sandboxes_created: Counter,
    sandboxes_removed: Counter,
    // Image metrics
    images_pulled: Counter,
    images_removed: Counter,
    // Operation latency
    operation_duration: HistogramVec,
    // Resource usage
    container_cpu_usage: Gauge,
    container_memory_usage: Gauge,
    // Active counts
    active_containers: Gauge,
    active_sandboxes: Gauge,
}

impl MetricsCollector {
    pub fn new() -> Result<Self> {
        let registry = Registry::new();

        let containers_created = Counter::new(
            "crio_containers_created_total",
            "Total number of containers created",
        )?;
        
        let containers_started = Counter::new(
            "crio_containers_started_total",
            "Total number of containers started",
        )?;
        
        let containers_stopped = Counter::new(
            "crio_containers_stopped_total",
            "Total number of containers stopped",
        )?;
        
        let containers_removed = Counter::new(
            "crio_containers_removed_total",
            "Total number of containers removed",
        )?;

        let sandboxes_created = Counter::new(
            "crio_sandboxes_created_total",
            "Total number of sandboxes created",
        )?;
        
        let sandboxes_removed = Counter::new(
            "crio_sandboxes_removed_total",
            "Total number of sandboxes removed",
        )?;

        let images_pulled = Counter::new(
            "crio_images_pulled_total",
            "Total number of images pulled",
        )?;
        
        let images_removed = Counter::new(
            "crio_images_removed_total",
            "Total number of images removed",
        )?;

        let operation_duration = HistogramVec::new(
            prometheus::HistogramOpts::new(
                "crio_operation_duration_seconds",
                "Duration of CRI-O operations",
            ),
            &["operation", "runtime"],
        )?;

        let container_cpu_usage = Gauge::new(
            "crio_container_cpu_usage_cores",
            "Container CPU usage in cores",
        )?;
        
        let container_memory_usage = Gauge::new(
            "crio_container_memory_usage_bytes",
            "Container memory usage in bytes",
        )?;

        let active_containers = Gauge::new(
            "crio_active_containers",
            "Number of active containers",
        )?;
        
        let active_sandboxes = Gauge::new(
            "crio_active_sandboxes",
            "Number of active sandboxes",
        )?;

        // Register all metrics
        registry.register(Box::new(containers_created.clone()))?;
        registry.register(Box::new(containers_started.clone()))?;
        registry.register(Box::new(containers_stopped.clone()))?;
        registry.register(Box::new(containers_removed.clone()))?;
        registry.register(Box::new(sandboxes_created.clone()))?;
        registry.register(Box::new(sandboxes_removed.clone()))?;
        registry.register(Box::new(images_pulled.clone()))?;
        registry.register(Box::new(images_removed.clone()))?;
        registry.register(Box::new(operation_duration.clone()))?;
        registry.register(Box::new(container_cpu_usage.clone()))?;
        registry.register(Box::new(container_memory_usage.clone()))?;
        registry.register(Box::new(active_containers.clone()))?;
        registry.register(Box::new(active_sandboxes.clone()))?;

        Ok(Self {
            registry,
            containers_created,
            containers_started,
            containers_stopped,
            containers_removed,
            sandboxes_created,
            sandboxes_removed,
            images_pulled,
            images_removed,
            operation_duration,
            container_cpu_usage,
            container_memory_usage,
            active_containers,
            active_sandboxes,
        })
    }

    /// Record container created
    pub fn record_container_created(&self) {
        self.containers_created.inc();
        self.active_containers.inc();
    }

    /// Record container started
    pub fn record_container_started(&self) {
        self.containers_started.inc();
    }

    /// Record container stopped
    pub fn record_container_stopped(&self) {
        self.containers_stopped.inc();
    }

    /// Record container removed
    pub fn record_container_removed(&self) {
        self.containers_removed.inc();
        self.active_containers.dec();
    }

    /// Record sandbox created
    pub fn record_sandbox_created(&self) {
        self.sandboxes_created.inc();
        self.active_sandboxes.inc();
    }

    /// Record sandbox removed
    pub fn record_sandbox_removed(&self) {
        self.sandboxes_removed.inc();
        self.active_sandboxes.dec();
    }

    /// Record image pulled
    pub fn record_image_pulled(&self) {
        self.images_pulled.inc();
    }

    /// Record image removed
    pub fn record_image_removed(&self) {
        self.images_removed.inc();
    }

    /// Record operation duration
    pub fn record_operation_duration(&self, operation: &str, runtime: &str, duration_seconds: f64) {
        self.operation_duration
            .with_label_values(&[operation, runtime])
            .observe(duration_seconds);
    }

    /// Set container CPU usage
    pub fn set_container_cpu_usage(&self, cores: f64) {
        self.container_cpu_usage.set(cores);
    }

    /// Set container memory usage
    pub fn set_container_memory_usage(&self, bytes: f64) {
        self.container_memory_usage.set(bytes);
    }

    /// Get metrics as Prometheus text format
    pub fn gather(&self) -> Result<String> {
        let encoder = TextEncoder::new();
        let metric_families = self.registry.gather();
        let mut buffer = Vec::new();
        encoder.encode(&metric_families, &mut buffer)?;
        Ok(String::from_utf8(buffer)?)
    }

    /// Get registry for external use
    pub fn registry(&self) -> &Registry {
        &self.registry
    }
}

/// Metrics server
pub struct MetricsServer {
    collector: Arc<RwLock<MetricsCollector>>,
    port: u16,
    path: String,
}

impl MetricsServer {
    pub fn new(collector: MetricsCollector, port: u16, path: String) -> Self {
        Self {
            collector: Arc::new(RwLock::new(collector)),
            port,
            path,
        }
    }

    /// Start metrics HTTP server
    pub async fn start(&self) -> Result<()> {
        info!("Starting metrics server on port {} path {}", self.port, self.path);

        let collector = self.collector.clone();
        let path = self.path.clone();

        // This would typically use axum or warp to serve metrics
        // For now, just log
        tokio::spawn(async move {
            // HTTP server implementation would go here
            // axum::serve(...)
            info!("Metrics server running (placeholder)");
        });

        Ok(())
    }

    /// Get metrics handler for integration with existing HTTP server
    pub async fn metrics_handler(&self) -> Result<String> {
        let collector = self.collector.read().await;
        collector.gather()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_metrics_collector() {
        let collector = MetricsCollector::new().unwrap();
        
        collector.record_container_created();
        collector.record_container_started();
        collector.record_sandbox_created();
        
        let metrics = collector.gather().unwrap();
        assert!(metrics.contains("crio_containers_created_total"));
        assert!(metrics.contains("crio_sandboxes_created_total"));
    }
}