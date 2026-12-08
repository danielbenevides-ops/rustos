//! Prometheus exporter implementation

use crate::{PrometheusExporter, ExporterConfig, ExporterMetrics};
use prometheus::{Registry, Counter, Gauge, Histogram, HistogramOpts, GaugeVec, CounterVec, HistogramVec};
use anyhow::Result;
use std::sync::Arc;

impl PrometheusExporter {
    /// Create metrics
    pub fn create_metrics(registry: &Registry) -> Result<ExporterMetrics> {
        ExporterMetrics::new(registry)
    }
}