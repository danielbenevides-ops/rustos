//! Health checker implementation

use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;
use tokio::process::Command;
use tokio::time::timeout;
use chrono::{DateTime, Utc};
use tracing::{debug, warn};
use runit_core::{Error, Result, HealthCheck as CoreHealthCheck};
use serde::{Serialize, Deserialize};

/// Health check result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthCheckResult {
    /// Check name
    pub check_name: String,
    /// Whether check passed
    pub healthy: bool,
    /// Error message if unhealthy
    pub message: Option<String>,
    /// Check duration
    pub duration: Duration,
    /// Timestamp
    pub timestamp: DateTime<Utc>,
    /// Consecutive failures
    pub consecutive_failures: u32,
    /// Consecutive successes
    pub consecutive_successes: u32,
}

impl HealthCheckResult {
    /// Create a healthy result
    pub fn healthy(name: String, duration: Duration) -> Self {
        Self {
            check_name: name,
            healthy: true,
            message: None,
            duration,
            timestamp: Utc::now(),
            consecutive_failures: 0,
            consecutive_successes: 1,
        }
    }

    /// Create an unhealthy result
    pub fn unhealthy(name: String, message: String, duration: Duration) -> Self {
        Self {
            check_name: name,
            healthy: false,
            message: Some(message),
            duration,
            timestamp: Utc::now(),
            consecutive_failures: 1,
            consecutive_successes: 0,
        }
    }
}

/// Health status
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HealthStatus {
    /// Health check passed
    Healthy,
    /// Health check failed
    Unhealthy,
    /// Health check in progress
    Checking,
    /// Health check not configured
    Unknown,
    /// Health check disabled
    Disabled,
}

impl std::fmt::Display for HealthStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HealthStatus::Healthy => write!(f, "healthy"),
            HealthStatus::Unhealthy => write!(f, "unhealthy"),
            HealthStatus::Checking => write!(f, "checking"),
            HealthStatus::Unknown => write!(f, "unknown"),
            HealthStatus::Disabled => write!(f, "disabled"),
        }
    }
}

/// Health checker for a single service
pub struct HealthChecker {
    /// Service name
    name: String,
    /// Health check configuration
    config: CoreHealthCheck,
    /// Current status
    status: Arc<RwLock<HealthStatus>>,
    /// Last result
    last_result: Arc<RwLock<Option<HealthCheckResult>>>,
    /// Consecutive failures
    failures: Arc<RwLock<u32>>,
    /// Consecutive successes
    successes: Arc<RwLock<u32>>,
    /// Last check time
    last_check: Arc<RwLock<Option<Instant>>>,
}

impl HealthChecker {
    /// Create a new health checker
    pub fn new(name: String, config: CoreHealthCheck) -> Self {
        Self {
            name,
            config,
            status: Arc::new(RwLock::new(HealthStatus::Unknown)),
            last_result: Arc::new(RwLock::new(None)),
            failures: Arc::new(RwLock::new(0)),
            successes: Arc::new(RwLock::new(0)),
            last_check: Arc::new(RwLock::new(None)),
        }
    }

    /// Run the health check
    pub async fn check(&self) -> Result<HealthCheckResult> {
        *self.status.write().await = HealthStatus::Checking;
        let start = Instant::now();

        let result = self.run_check().await;

        let duration = start.elapsed();
        let mut failures = self.failures.write().await;
        let mut successes = self.successes.write().await;

        let final_result = match result {
            Ok(healthy) => {
                if healthy {
                    *failures = 0;
                    *successes += 1;
                    *self.status.write().await = HealthStatus::Healthy;
                    HealthCheckResult::healthy(self.name.clone(), duration)
                } else {
                    *failures += 1;
                    *successes = 0;
                    *self.status.write().await = HealthStatus::Unhealthy;
                    HealthCheckResult::unhealthy(
                        self.name.clone(),
                        "Health check failed".to_string(),
                        duration,
                    )
                }
            }
            Err(e) => {
                *failures += 1;
                *successes = 0;
                *self.status.write().await = HealthStatus::Unhealthy;
                HealthCheckResult::unhealthy(
                    self.name.clone(),
                    e.to_string(),
                    duration,
                )
            }
        };

        // Update consecutive counts
        {
            let mut last = self.last_result.write().await;
            if let Some(ref mut prev) = *last {
                if final_result.healthy {
                    final_result.consecutive_successes = prev.consecutive_successes + 1;
                    final_result.consecutive_failures = 0;
                } else {
                    final_result.consecutive_failures = prev.consecutive_failures + 1;
                    final_result.consecutive_successes = 0;
                }
            }
            *last = Some(final_result.clone());
        }

        *self.last_check.write().await = Some(Instant::now());

        debug!("Health check for {}: {} ({:?})", self.name, final_result.healthy, duration);
        Ok(final_result)
    }

    /// Run the actual check based on configuration
    async fn run_check(&self) -> Result<bool> {
        if self.config.command.is_empty() {
            return Ok(true); // No check configured = healthy
        }

        let mut cmd = Command::new(&self.config.command);
        cmd.args(&self.config.args);

        let output = timeout(self.config.timeout, cmd.output()).await
            .map_err(|_| Error::Timeout("Health check timed out".to_string()))?;

        Ok(output.status.success())
    }

    /// Get current status
    pub fn status(&self) -> HealthStatus {
        // Use try_read to avoid blocking
        self.status.try_read().map(|s| *s).unwrap_or(HealthStatus::Unknown)
    }

    /// Get last result
    pub async fn last_result(&self) -> Option<HealthCheckResult> {
        self.last_result.read().await.clone()
    }

    /// Get failure count
    pub async fn failure_count(&self) -> u32 {
        *self.failures.read().await
    }

    /// Get success count
    pub async fn success_count(&self) -> u32 {
        *self.successes.read().await
    }

    /// Check if service should be restarted based on failures
    pub async fn should_restart(&self) -> bool {
        let failures = *self.failures.read().await;
        failures >= self.config.retries && self.config.restart_on_failure
    }

    /// Reset failure count
    pub async fn reset_failures(&self) {
        *self.failures.write().await = 0;
    }

    /// Get check configuration
    pub fn config(&self) -> &CoreHealthCheck {
        &self.config
    }

    /// Update configuration
    pub fn update_config(&mut self, config: CoreHealthCheck) {
        self.config = config;
    }
}

/// Composite health checker for multiple checks
pub struct CompositeHealthChecker {
    name: String,
    checkers: Vec<Arc<HealthChecker>>,
    require_all: bool,
}

impl CompositeHealthChecker {
    /// Create a new composite checker
    pub fn new(name: String, require_all: bool) -> Self {
        Self {
            name,
            checkers: Vec::new(),
            require_all,
        }
    }

    /// Add a checker
    pub fn add_checker(&mut self, checker: Arc<HealthChecker>) {
        self.checkers.push(checker);
    }

    /// Run all checks
    pub async fn check(&self) -> Result<HealthCheckResult> {
        let start = Instant::now();
        let mut results = Vec::new();

        for checker in &self.checkers {
            let result = checker.check().await?;
            results.push(result);
        }

        let duration = start.elapsed();
        let healthy = if self.require_all {
            results.iter().all(|r| r.healthy)
        } else {
            results.iter().any(|r| r.healthy)
        };

        let message = if !healthy {
            Some(results.iter()
                .filter(|r| !r.healthy)
                .map(|r| r.message.as_deref().unwrap_or("failed"))
                .collect::<Vec<_>>()
                .join(", "))
        } else {
            None
        };

        let mut final_result = if healthy {
            HealthCheckResult::healthy(self.name.clone(), duration)
        } else {
            HealthCheckResult::unhealthy(self.name.clone(), message.unwrap(), duration)
        };

        // Aggregate consecutive counts
        final_result.consecutive_failures = results.iter().map(|r| r.consecutive_failures).max().unwrap_or(0);
        final_result.consecutive_successes = results.iter().map(|r| r.consecutive_successes).min().unwrap_or(0);

        Ok(final_result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use runit_core::HealthCheck;
    use std::time::Duration;

    #[tokio::test]
    async fn test_health_checker_success() {
        let mut config = HealthCheck::default();
        config.command = "echo".to_string();
        config.args = vec!["ok".to_string()];
        config.timeout = Duration::from_secs(5);
        config.retries = 3;

        let checker = HealthChecker::new("test".to_string(), config);
        let result = checker.check().await.unwrap();
        
        assert!(result.healthy);
        assert_eq!(result.check_name, "test");
        assert_eq!(checker.status(), HealthStatus::Healthy);
    }

    #[tokio::test]
    async fn test_health_checker_failure() {
        let mut config = HealthCheck::default();
        config.command = "false".to_string();
        config.timeout = Duration::from_secs(5);
        config.retries = 3;

        let checker = HealthChecker::new("fail".to_string(), config);
        let result = checker.check().await.unwrap();
        
        assert!(!result.healthy);
        assert_eq!(checker.status(), HealthStatus::Unhealthy);
    }

    #[tokio::test]
    async fn test_consecutive_failures() {
        let mut config = HealthCheck::default();
        config.command = "false".to_string();
        config.timeout = Duration::from_secs(5);
        config.retries = 3;

        let checker = HealthChecker::new("fail".to_string(), config);
        
        for i in 1..=3 {
            checker.check().await.unwrap();
            assert_eq!(checker.failure_count().await, i);
        }
        
        assert!(checker.should_restart().await);
    }

    #[tokio::test]
    async fn test_composite_checker_all() {
        let mut config1 = HealthCheck::default();
        config1.command = "echo".to_string();
        config1.args = vec!["ok".to_string()];

        let mut config2 = HealthCheck::default();
        config2.command = "false".to_string();

        let mut composite = CompositeHealthChecker::new("composite".to_string(), true);
        composite.add_checker(Arc::new(HealthChecker::new("check1".to_string(), config1)));
        composite.add_checker(Arc::new(HealthChecker::new("check2".to_string(), config2)));

        let result = composite.check().await.unwrap();
        assert!(!result.healthy);
    }

    #[tokio::test]
    async fn test_composite_checker_any() {
        let mut config1 = HealthCheck::default();
        config1.command = "echo".to_string();
        config1.args = vec!["ok".to_string()];

        let mut config2 = HealthCheck::default();
        config2.command = "false".to_string();

        let mut composite = CompositeHealthChecker::new("composite".to_string(), false);
        composite.add_checker(Arc::new(HealthChecker::new("check1".to_string(), config1)));
        composite.add_checker(Arc::new(HealthChecker::new("check2".to_string(), config2)));

        let result = composite.check().await.unwrap();
        assert!(result.healthy);
    }
}