//! Prometheus metrics definitions

use prometheus::{Counter, Gauge, Histogram, HistogramOpts, IntCounter, IntGauge, Opts, Registry};
use runit_core::{ServiceState, ServiceEvent};
use std::sync::Arc;
use lazy_static::lazy_static;

/// Runit metrics
pub struct RunitMetrics {
    /// Service up/down status
    pub service_up: IntGauge,
    /// Service state
    pub service_state: IntGauge,
    /// Service PID
    pub service_pid: IntGauge,
    /// Service restart count
    pub service_restarts: IntCounter,
    /// Service uptime seconds
    pub service_uptime_seconds: Gauge,
    /// Service start time
    pub service_start_time: Gauge,
    /// Service exit code
    pub service_exit_code: IntGauge,
    /// Service enabled
    pub service_enabled: IntGauge,
    /// Service supervised
    pub service_supervised: IntGauge,
    /// Service start total
    pub service_start_total: IntCounter,
    /// Service stop total
    pub service_stop_total: IntCounter,
    /// Service restart total
    pub service_restart_total: IntCounter,
    /// Health check total
    pub health_check_total: IntCounter,
    /// Health check failures
    pub health_check_failures: IntCounter,
    /// Health check duration
    pub health_check_duration: Histogram,
    /// Supervisor uptime
    pub supervisor_uptime_seconds: Gauge,
    /// Total services
    pub total_services: IntGauge,
    /// Running services
    pub running_services: IntGauge,
    /// Failed services
    pub failed_services: IntGauge,
    /// Stopped services
    pub stopped_services: IntGauge,
}

impl RunitMetrics {
    /// Create new metrics
    pub fn new(registry: &Registry) -> prometheus::Result<Self> {
        let service_up = IntGauge::new(
            "runit_service_up",
            "Service up status (1=up, 0=down)",
        )?;
        registry.register(Box::new(service_up.clone()))?;

        let service_state = IntGauge::new(
            "runit_service_state",
            "Service state (0=down, 1=starting, 2=running, 3=stopping, 4=failed, 5=paused, 6=restarting, 7=health_checking)",
        )?;
        registry.register(Box::new(service_state.clone()))?;

        let service_pid = IntGauge::new(
            "runit_service_pid",
            "Service process ID",
        )?;
        registry.register(Box::new(service_pid.clone()))?;

        let service_restarts = IntCounter::new(
            "runit_service_restarts_total",
            "Total number of service restarts",
        )?;
        registry.register(Box::new(service_restarts.clone()))?;

        let service_uptime_seconds = Gauge::new(
            "runit_service_uptime_seconds",
            "Service uptime in seconds",
        )?;
        registry.register(Box::new(service_uptime_seconds.clone()))?;

        let service_start_time = Gauge::new(
            "runit_service_start_time_seconds",
            "Service start time (unix timestamp)",
        )?;
        registry.register(Box::new(service_start_time.clone()))?;

        let service_exit_code = IntGauge::new(
            "runit_service_exit_code",
            "Service exit code",
        )?;
        registry.register(Box::new(service_exit_code.clone()))?;

        let service_enabled = IntGauge::new(
            "runit_service_enabled",
            "Service enabled status (1=enabled, 0=disabled)",
        )?;
        registry.register(Box::new(service_enabled.clone()))?;

        let service_supervised = IntGauge::new(
            "runit_service_supervised",
            "Service supervised status (1=supervised, 0=not supervised)",
        )?;
        registry.register(Box::new(service_supervised.clone()))?;

        let service_start_total = IntCounter::new(
            "runit_service_start_total",
            "Total number of service starts",
        )?;
        registry.register(Box::new(service_start_total.clone()))?;

        let service_stop_total = IntCounter::new(
            "runit_service_stop_total",
            "Total number of service stops",
        )?;
        registry.register(Box::new(service_stop_total.clone()))?;

        let service_restart_total = IntCounter::new(
            "runit_service_restart_total",
            "Total number of service restarts (explicit)",
        )?;
        registry.register(Box::new(service_restart_total.clone()))?;

        let health_check_total = IntCounter::new(
            "runit_health_check_total",
            "Total number of health checks",
        )?;
        registry.register(Box::new(health_check_total.clone()))?;

        let health_check_failures = IntCounter::new(
            "runit_health_check_failures_total",
            "Total number of health check failures",
        )?;
        registry.register(Box::new(health_check_failures.clone()))?;

        let health_check_duration = Histogram::with_opts(HistogramOpts::new(
            "runit_health_check_duration_seconds",
            "Health check duration in seconds",
        ).buckets(vec![0.001, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0]))?;
        registry.register(Box::new(health_check_duration.clone()))?;

        let supervisor_uptime_seconds = Gauge::new(
            "runit_supervisor_uptime_seconds",
            "Supervisor uptime in seconds",
        )?;
        registry.register(Box::new(supervisor_uptime_seconds.clone()))?;

        let total_services = IntGauge::new(
            "runit_total_services",
            "Total number of services",
        )?;
        registry.register(Box::new(total_services.clone()))?;

        let running_services = IntGauge::new(
            "runit_running_services",
            "Number of running services",
        )?;
        registry.register(Box::new(running_services.clone()))?;

        let failed_services = IntGauge::new(
            "runit_failed_services",
            "Number of failed services",
        )?;
        registry.register(Box::new(failed_services.clone()))?;

        let stopped_services = IntGauge::new(
            "runit_stopped_services",
            "Number of stopped services",
        )?;
        registry.register(Box::new(stopped_services.clone()))?;

        Ok(Self {
            service_up,
            service_state,
            service_pid,
            service_restarts,
            service_uptime_seconds,
            service_start_time,
            service_exit_code,
            service_enabled,
            service_supervised,
            service_start_total,
            service_stop_total,
            service_restart_total,
            health_check_total,
            health_check_failures,
            health_check_duration,
            supervisor_uptime_seconds,
            total_services,
            running_services,
            failed_services,
            stopped_services,
        })
    }
}

/// Service-specific metrics
#[derive(Clone)]
pub struct ServiceMetrics {
    name: String,
    up: IntGauge,
    state: IntGauge,
    pid: IntGauge,
    restarts: IntCounter,
    uptime: Gauge,
    start_time: Gauge,
    exit_code: IntGauge,
    enabled: IntGauge,
    supervised: IntGauge,
    starts: IntCounter,
    stops: IntCounter,
    restarts: IntCounter,
}

impl ServiceMetrics {
    /// Create metrics for a service
    pub fn new(name: &str, registry: &Registry) -> prometheus::Result<Self> {
        let labels = [("service", name)];
        
        let up = IntGauge::with_labels(
            "runit_service_up",
            "Service up status",
            &["service"],
        )?;
        up.with_label_values(&[name]).set(0);
        registry.register(Box::new(up.clone()))?;

        let state = IntGauge::with_labels(
            "runit_service_state",
            "Service state",
            &["service"],
        )?;
        registry.register(Box::new(state.clone()))?;

        let pid = IntGauge::with_labels(
            "runit_service_pid",
            "Service PID",
            &["service"],
        )?;
        registry.register(Box::new(pid.clone()))?;

        let restarts = IntCounter::with_labels(
            "runit_service_restarts_total",
            "Total restarts",
            &["service"],
        )?;
        registry.register(Box::new(restarts.clone()))?;

        let uptime = Gauge::with_labels(
            "runit_service_uptime_seconds",
            "Service uptime",
            &["service"],
        )?;
        registry.register(Box::new(uptime.clone()))?;

        let start_time = Gauge::with_labels(
            "runit_service_start_time_seconds",
            "Service start time",
            &["service"],
        )?;
        registry.register(Box::new(start_time.clone()))?;

        let exit_code = IntGauge::with_labels(
            "runit_service_exit_code",
            "Service exit code",
            &["service"],
        )?;
        registry.register(Box::new(exit_code.clone()))?;

        let enabled = IntGauge::with_labels(
            "runit_service_enabled",
            "Service enabled",
            &["service"],
        )?;
        registry.register(Box::new(enabled.clone()))?;

        let supervised = IntGauge::with_labels(
            "runit_service_supervised",
            "Service supervised",
            &["service"],
        )?;
        registry.register(Box::new(supervised.clone()))?;

        let starts = IntCounter::with_labels(
            "runit_service_start_total",
            "Service starts",
            &["service"],
        )?;
        registry.register(Box::new(starts.clone()))?;

        let stops = IntCounter::with_labels(
            "runit_service_stop_total",
            "Service stops",
            &["service"],
        )?;
        registry.register(Box::new(stops.clone()))?;

        let restarts = IntCounter::with_labels(
            "runit_service_restart_total",
            "Service restarts",
            &["service"],
        )?;
        registry.register(Box::new(restarts.clone()))?;

        Ok(Self {
            name: name.to_string(),
            up,
            state,
            pid,
            restarts,
            uptime,
            start_time,
            exit_code,
            enabled,
            supervised,
            starts,
            stops,
            restarts,
        })
    }

    /// Update from service status
    pub fn update(&self, status: &runit_core::ServiceStatus) {
        self.up.with_label_values(&[&self.name]).set(if status.state.is_active() { 1 } else { 0 });
        self.state.with_label_values(&[&self.name]).set(status.state as i64);
        
        if let Some(pid) = status.pid {
            self.pid.with_label_values(&[&self.name]).set(pid as i64);
        }
        
        self.restarts.with_label_values(&[&self.name]).inc_by(status.restart_count as f64);
        
        if let Some(uptime) = status.uptime {
            self.uptime.with_label_values(&[&self.name]).set(uptime as f64);
        }
        
        if let Some(started) = status.started_at {
            self.start_time.with_label_values(&[&self.name]).set(started.timestamp() as f64);
        }
        
        if let Some(code) = status.exit_code {
            self.exit_code.with_label_values(&[&self.name]).set(code as i64);
        }
        
        self.enabled.with_label_values(&[&self.name]).set(if status.enabled { 1 } else { 0 });
        self.supervised.with_label_values(&[&self.name]).set(if status.supervised { 1 } else { 0 });
    }

    /// Record start
    pub fn record_start(&self) {
        self.starts.with_label_values(&[&self.name]).inc();
    }

    /// Record stop
    pub fn record_stop(&self) {
        self.stops.with_label_values(&[&self.name]).inc();
    }

    /// Record restart
    pub fn record_restart(&self) {
        self.restarts.with_label_values(&[&self.name]).inc();
    }
}

/// System metrics
pub struct SystemMetrics {
    /// Supervisor uptime
    pub supervisor_uptime: Gauge,
    /// Total services
    pub total_services: IntGauge,
    /// Running services
    pub running_services: IntGauge,
    /// Failed services
    pub failed_services: IntGauge,
    /// Stopped services
    pub stopped_services: IntGauge,
    /// Health checks total
    pub health_checks_total: IntCounter,
    /// Health check failures
    pub health_check_failures: IntCounter,
    /// Health check duration
    pub health_check_duration: Histogram,
}

impl SystemMetrics {
    /// Create system metrics
    pub fn new(registry: &Registry) -> prometheus::Result<Self> {
        let supervisor_uptime = Gauge::new(
            "runit_supervisor_uptime_seconds",
            "Supervisor uptime",
        )?;
        registry.register(Box::new(supervisor_uptime.clone()))?;

        let total_services = IntGauge::new(
            "runit_total_services",
            "Total services",
        )?;
        registry.register(Box::new(total_services.clone()))?;

        let running_services = IntGauge::new(
            "runit_running_services",
            "Running services",
        )?;
        registry.register(Box::new(running_services.clone()))?;

        let failed_services = IntGauge::new(
            "runit_failed_services",
            "Failed services",
        )?;
        registry.register(Box::new(failed_services.clone()))?;

        let stopped_services = IntGauge::new(
            "runit_stopped_services",
            "Stopped services",
        )?;
        registry.register(Box::new(stopped_services.clone()))?;

        let health_checks_total = IntCounter::new(
            "runit_health_checks_total",
            "Health checks total",
        )?;
        registry.register(Box::new(health_checks_total.clone()))?;

        let health_check_failures = IntCounter::new(
            "runit_health_check_failures_total",
            "Health check failures",
        )?;
        registry.register(Box::new(health_check_failures.clone()))?;

        let health_check_duration = Histogram::with_opts(HistogramOpts::new(
            "runit_health_check_duration_seconds",
            "Health check duration",
        ).buckets(vec![0.001, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0]))?;
        registry.register(Box::new(health_check_duration.clone()))?;

        Ok(Self {
            supervisor_uptime,
            total_services,
            running_services,
            failed_services,
            stopped_services,
            health_checks_total,
            health_check_failures,
            health_check_duration,
        })
    }

    /// Update system metrics
    pub fn update(&self, services: &[runit_core::ServiceStatus], uptime: f64) {
        self.supervisor_uptime.set(uptime);
        self.total_services.set(services.len() as i64);
        
        let running = services.iter().filter(|s| s.state.is_active()).count() as i64;
        let failed = services.iter().filter(|s| s.state == runit_core::ServiceState::Failed).count() as i64;
        let stopped = services.iter().filter(|s| s.state == runit_core::ServiceState::Down).count() as i64;
        
        self.running_services.set(running);
        self.failed_services.set(failed);
        self.stopped_services.set(stopped);
    }

    /// Record health check
    pub fn record_health_check(&self, duration: f64, success: bool) {
        self.health_checks_total.inc();
        self.health_check_duration.observe(duration);
        if !success {
            self.health_check_failures.inc();
        }
    }
}

/// All metrics combined
pub struct AllMetrics {
    pub runit: RunitMetrics,
    pub system: SystemMetrics,
    pub services: dashmap::DashMap<String, ServiceMetrics>,
}

impl AllMetrics {
    /// Create all metrics
    pub fn new(registry: &Registry) -> prometheus::Result<Self> {
        Ok(Self {
            runit: RunitMetrics::new(registry)?,
            system: SystemMetrics::new(registry)?,
            services: dashmap::DashMap::new(),
        })
    }

    /// Get or create service metrics
    pub fn service(&self, name: &str, registry: &Registry) -> prometheus::Result<ServiceMetrics> {
        if let Some(metrics) = self.services.get(name) {
            Ok(metrics.clone())
        } else {
            let metrics = ServiceMetrics::new(name, registry)?;
            self.services.insert(name.to_string(), metrics.clone());
            Ok(metrics)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prometheus::Registry;

    #[test]
    fn test_metrics_creation() {
        let registry = Registry::new();
        let metrics = RunitMetrics::new(&registry).unwrap();
        
        metrics.service_up.inc();
        assert_eq!(metrics.service_up.get(), 1);
    }

    #[test]
    fn test_service_metrics() {
        let registry = Registry::new();
        let metrics = ServiceMetrics::new("test", &registry).unwrap();
        
        metrics.up.with_label_values(&["test"]).set(1);
        metrics.record_start();
        
        assert_eq!(metrics.up.with_label_values(&["test"]).get(), 1);
    }
}