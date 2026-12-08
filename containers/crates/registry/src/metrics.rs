//! Prometheus metrics for registry

use prometheus::{Counter, Histogram, Gauge, Registry, Encoder, TextEncoder};
use std::sync::Arc;
use lazy_static::lazy_static;

lazy_static! {
    static ref REGISTRY: Registry = Registry::new();
    
    static ref REQUESTS_TOTAL: Counter = Counter::new(
        "registry_requests_total",
        "Total number of requests"
    ).unwrap();
    
    static ref REQUEST_DURATION: Histogram = Histogram::with_opts(
        prometheus::HistogramOpts::new(
            "registry_request_duration_seconds",
            "Request duration in seconds"
        ).buckets(vec![0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0])
    ).unwrap();
    
    static ref BLOBS_PULLED: Counter = Counter::new(
        "registry_blobs_pulled_total",
        "Total blobs pulled"
    ).unwrap();
    
    static ref BLOBS_PUSHED: Counter = Counter::new(
        "registry_blobs_pushed_total",
        "Total blobs pushed"
    ).unwrap();
    
    static ref MANIFESTS_PULLED: Counter = Counter::new(
        "registry_manifests_pulled_total",
        "Total manifests pulled"
    ).unwrap();
    
    static ref MANIFESTS_PUSHED: Counter = Counter::new(
        "registry_manifests_pushed_total",
        "Total manifests pushed"
    ).unwrap();
    
    static ref ACTIVE_UPLOADS: Gauge = Gauge::new(
        "registry_active_uploads",
        "Number of active uploads"
    ).unwrap();
    
    static ref STORAGE_SIZE: Gauge = Gauge::new(
        "registry_storage_size_bytes",
        "Total storage size in bytes"
    ).unwrap();
}

/// Initialize metrics
pub fn init_metrics() -> Result<(), prometheus::Error> {
    REGISTRY.register(Box::new(REQUESTS_TOTAL.clone()))?;
    REGISTRY.register(Box::new(REQUEST_DURATION.clone()))?;
    REGISTRY.register(Box::new(BLOBS_PULLED.clone()))?;
    REGISTRY.register(Box::new(BLOBS_PUSHED.clone()))?;
    REGISTRY.register(Box::new(MANIFESTS_PULLED.clone()))?;
    REGISTRY.register(Box::new(MANIFESTS_PUSHED.clone()))?;
    REGISTRY.register(Box::new(ACTIVE_UPLOADS.clone()))?;
    REGISTRY.register(Box::new(STORAGE_SIZE.clone()))?;
    Ok(())
}

/// Record request
pub fn record_request(method: &str, endpoint: &str, status: u16, duration: f64) {
    REQUESTS_TOTAL.inc();
    REQUEST_DURATION.observe(duration);
}

/// Record blob pull
pub fn record_blob_pull(size: u64) {
    BLOBS_PULLED.inc();
    STORAGE_SIZE.sub(size as f64);
}

/// Record blob push
pub fn record_blob_push(size: u64) {
    BLOBS_PUSHED.inc();
    STORAGE_SIZE.add(size as f64);
}

/// Record manifest pull
pub fn record_manifest_pull() {
    MANIFESTS_PULLED.inc();
}

/// Record manifest push
pub fn record_manifest_push() {
    MANIFESTS_PUSHED.inc();
}

/// Increment active uploads
pub fn inc_active_uploads() {
    ACTIVE_UPLOADS.inc();
}

/// Decrement active uploads
pub fn dec_active_uploads() {
    ACTIVE_UPLOADS.dec();
}

/// Update storage size
pub fn set_storage_size(bytes: u64) {
    STORAGE_SIZE.set(bytes as f64);
}

/// Gather metrics as text
pub fn gather_metrics() -> String {
    let encoder = TextEncoder::new();
    let metric_families = REGISTRY.gather();
    let mut buffer = Vec::new();
    encoder.encode(&metric_families, &mut buffer).unwrap();
    String::from_utf8(buffer).unwrap()
}

/// Metrics middleware for axum
pub mod middleware {
    use axum::{
        extract::Request,
        middleware::Next,
        response::Response,
    };
    use std::time::Instant;
    use super::*;

    pub async fn metrics_middleware(req: Request, next: Next) -> Response {
        let start = Instant::now();
        let method = req.method().to_string();
        let path = req.uri().path().to_string();
        
        let response = next.run(req).await;
        
        let duration = start.elapsed().as_secs_f64();
        let status = response.status().as_u16();
        
        record_request(&method, &path, status, duration);
        
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_metrics_init() {
        init_metrics().unwrap();
    }

    #[test]
    fn test_record_request() {
        init_metrics().unwrap();
        record_request("GET", "/v2/", 200, 0.01);
    }
}