//! Health monitor for periodic checks

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, RwLock};
use tokio::time::interval;
use tracing::{debug, error, info, warn};
use runit_core::{Error, Result, HealthCheck as CoreHealthCheck};
use crate::checker::{HealthChecker, HealthCheckResult, HealthStatus};

/// Health monitor configuration
#[derive(Debug, Clone)]
pub struct MonitorConfig {
    /// Default check interval
    pub default_interval: Duration,
    /// Maximum concurrent checks
    pub max_concurrent: usize,
    /// Enable monitoring by default
    pub enabled: bool,
    /// Jitter factor (0.0-1.0) to spread checks
    pub jitter_factor: f64,
}

impl Default for MonitorConfig {
    fn default() -> Self {
        Self {
            default_interval: Duration::from_secs(30),
            max_concurrent: 10,
            enabled: true,
            jitter_factor: 0.1,
        }
    }
}

/// Health monitor for managing periodic checks
pub struct HealthMonitor {
    config: MonitorConfig,
    checkers: Arc<RwLock<HashMap<String, Arc<HealthChecker>>>>,
    running: Arc<RwLock<bool>>,
    shutdown_tx: Option<mpsc::Sender<()>>,
    event_tx: mpsc::Sender<HealthEvent>,
}

/// Health monitor events
#[derive(Debug, Clone)]
pub enum HealthEvent {
    CheckStarted { service: String },
    CheckCompleted { service: String, result: HealthCheckResult },
    CheckFailed { service: String, error: String },
    ServiceUnhealthy { service: String, failures: u32 },
    ServiceRecovered { service: String },
    MonitoringStarted,
    MonitoringStopped,
}

impl HealthMonitor {
    /// Create a new health monitor
    pub fn new(config: MonitorConfig) -> Self {
        let (event_tx, _) = mpsc::channel(1000);
        Self {
            config,
            checkers: Arc::new(RwLock::new(HashMap::new())),
            running: Arc::new(RwLock::new(false)),
            shutdown_tx: None,
            event_tx,
        }
    }

    /// Get event receiver
    pub fn events(&self) -> mpsc::Receiver<HealthEvent> {
        self.event_tx.subscribe()
    }

    /// Register a service for monitoring
    pub fn register(&self, name: String, config: CoreHealthCheck) {
        let interval = if config.interval.is_zero() {
            self.config.default_interval
        } else {
            config.interval
        };

        let checker = Arc::new(HealthChecker::new(name.clone(), config));
        self.checkers.blocking_write().insert(name, checker);
    }

    /// Unregister a service
    pub fn unregister(&self, name: &str) {
        self.checkers.blocking_write().remove(name);
    }

    /// Start monitoring
    pub async fn start(&self) -> Result<()> {
        let mut running = self.running.write().await;
        if *running {
            return Ok(());
        }
        *running = true;

        let (shutdown_tx, mut shutdown_rx) = mpsc::channel(1);
        self.shutdown_tx = Some(shutdown_tx);

        let checkers = self.checkers.clone();
        let config = self.config.clone();
        let running = self.running.clone();
        let event_tx = self.event_tx.clone();

        tokio::spawn(async move {
            info!("Health monitoring started");
            let _ = event_tx.send(HealthEvent::MonitoringStarted).await;

            let mut check_interval = interval(config.default_interval);
            
            loop {
                tokio::select! {
                    _ = check_interval.tick() => {
                        if !*running.read().await {
                            break;
                        }
                        Self::run_checks(&checkers, &config, &event_tx).await;
                    }
                    _ = shutdown_rx.recv() => {
                        break;
                    }
                }
            }

            *running.write().await = false;
            info!("Health monitoring stopped");
            let _ = event_tx.send(HealthEvent::MonitoringStopped).await;
        });

        Ok(())
    }

    /// Stop monitoring
    pub async fn stop(&self) -> Result<()> {
        if let Some(tx) = &self.shutdown_tx {
            let _ = tx.send(()).await;
        }
        *self.running.write().await = false;
        Ok(())
    }

    /// Run checks for all registered services
    async fn run_checks(
        checkers: &Arc<RwLock<HashMap<String, Arc<HealthChecker>>>>,
        config: &MonitorConfig,
        event_tx: &mpsc::Sender<HealthEvent>,
    ) {
        let checkers = checkers.read().await;
        let semaphore = Arc::new(tokio::sync::Semaphore::new(config.max_concurrent));

        for (name, checker) in checkers.iter() {
            let checker = checker.clone();
            let name = name.clone();
            let permit = semaphore.clone().acquire_owned().await;
            let event_tx = event_tx.clone();

            tokio::spawn(async move {
                let _permit = permit;
                
                let _ = event_tx.send(HealthEvent::CheckStarted { 
                    service: name.clone() 
                }).await;

                match checker.check().await {
                    Ok(result) => {
                        let failures = result.consecutive_failures;
                        let _ = event_tx.send(HealthEvent::CheckCompleted { 
                            service: name.clone(), 
                            result 
                        }).await;

                        if failures > 0 && failures % 3 == 0 {
                            let _ = event_tx.send(HealthEvent::ServiceUnhealthy { 
                                service: name, 
                                failures 
                            }).await;
                        } else if failures == 0 {
                            let _ = event_tx.send(HealthEvent::ServiceRecovered { 
                                service: name 
                            }).await;
                        }
                    }
                    Err(e) => {
                        let _ = event_tx.send(HealthEvent::CheckFailed { 
                            service: name, 
                            error: e.to_string() 
                        }).await;
                    }
                }
            });
        }
    }

    /// Run a single check manually
    pub async fn check_now(&self, name: &str) -> Result<HealthCheckResult> {
        let checkers = self.checkers.read().await;
        if let Some(checker) = checkers.get(name) {
            checker.check().await
        } else {
            Err(Error::ServiceNotFound(name.to_string()))
        }
    }

    /// Get status of a service
    pub async fn status(&self, name: &str) -> Option<HealthStatus> {
        let checkers = self.checkers.read().await;
        checkers.get(name).map(|c| c.status())
    }

    /// Get all statuses
    pub async fn all_statuses(&self) -> HashMap<String, HealthStatus> {
        let checkers = self.checkers.read().await;
        checkers.iter()
            .map(|(k, v)| (k.clone(), v.status()))
            .collect()
    }

    /// Check if monitoring is running
    pub async fn is_running(&self) -> bool {
        *self.running.read().await
    }

    /// Get number of registered services
    pub fn service_count(&self) -> usize {
        self.checkers.blocking_read().len()
    }
}

/// Health check scheduler for advanced scheduling
pub struct HealthScheduler {
    monitor: Arc<HealthMonitor>,
    schedules: Arc<RwLock<HashMap<String, Schedule>>>,
}

/// Schedule for a health check
#[derive(Debug, Clone)]
pub struct Schedule {
    /// Cron-like expression (simplified)
    pub expression: String,
    /// Next run time
    pub next_run: chrono::DateTime<chrono::Utc>,
    /// Enabled
    pub enabled: bool,
}

impl HealthScheduler {
    /// Create a new scheduler
    pub fn new(monitor: Arc<HealthMonitor>) -> Self {
        Self {
            monitor,
            schedules: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Add a schedule
    pub async fn add_schedule(&self, service: String, schedule: Schedule) {
        self.schedules.write().await.insert(service, schedule);
    }

    /// Remove a schedule
    pub async fn remove_schedule(&self, service: &str) {
        self.schedules.write().await.remove(service);
    }

    /// Start scheduler
    pub async fn start(&self) {
        // TODO: Implement cron-like scheduling
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use runit_core::HealthCheck;
    use std::time::Duration;

    #[tokio::test]
    async fn test_monitor_start_stop() {
        let config = MonitorConfig::default();
        let monitor = HealthMonitor::new(config);
        
        assert!(!monitor.is_running().await);
        
        monitor.start().await.unwrap();
        assert!(monitor.is_running().await);
        
        monitor.stop().await.unwrap();
        assert!(!monitor.is_running().await);
    }

    #[tokio::test]
    async fn test_monitor_register() {
        let config = MonitorConfig::default();
        let monitor = HealthMonitor::new(config);
        
        let mut hc = HealthCheck::default();
        hc.command = "echo".to_string();
        hc.args = vec!["ok".to_string()];
        
        monitor.register("test".to_string(), hc);
        assert_eq!(monitor.service_count(), 1);
        
        monitor.unregister("test");
        assert_eq!(monitor.service_count(), 0);
    }

    #[tokio::test]
    async fn test_monitor_check_now() {
        let config = MonitorConfig::default();
        let monitor = HealthMonitor::new(config);
        
        let mut hc = HealthCheck::default();
        hc.command = "echo".to_string();
        hc.args = vec!["ok".to_string()];
        
        monitor.register("test".to_string(), hc);
        
        let result = monitor.check_now("test").await.unwrap();
        assert!(result.healthy);
    }
}