//! Restart management for failed services

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, RwLock};
use tokio::time::interval;
use tracing::{debug, error, info, warn};
use runit_core::{Error, Result, RestartPolicy as CoreRestartPolicy, ServiceState};
use chrono::{DateTime, Utc};

/// Restart configuration
#[derive(Debug, Clone)]
pub struct RestartConfig {
    /// Maximum restart attempts per window
    pub max_restarts: u32,
    /// Time window for restart counting
    pub window: Duration,
    /// Minimum delay between restarts
    pub min_delay: Duration,
    /// Maximum delay between restarts
    pub max_delay: Duration,
    /// Exponential backoff factor
    pub backoff_factor: f64,
    /// Jitter factor (0.0-1.0)
    pub jitter: f64,
    /// Enable restart on OOM
    pub restart_on_oom: bool,
    /// Enable restart on crash
    pub restart_on_crash: bool,
}

impl Default for RestartConfig {
    fn default() -> Self {
        Self {
            max_restarts: 5,
            window: Duration::from_secs(60),
            min_delay: Duration::from_secs(1),
            max_delay: Duration::from_secs(300),
            backoff_factor: 2.0,
            jitter: 0.1,
            restart_on_oom: true,
            restart_on_crash: true,
        }
    }
}

/// Restart attempt record
#[derive(Debug, Clone)]
struct RestartAttempt {
    timestamp: Instant,
    reason: String,
}

/// Restart manager
pub struct RestartManager {
    config: RestartConfig,
    attempts: Arc<RwLock<HashMap<String, Vec<RestartAttempt>>>>,
    delays: Arc<RwLock<HashMap<String, Duration>>>,
    event_tx: mpsc::Sender<RestartEvent>,
}

/// Restart events
#[derive(Debug, Clone)]
pub enum RestartEvent {
    RestartScheduled { service: String, delay: Duration, attempt: u32 },
    RestartStarted { service: String, attempt: u32 },
    RestartSucceeded { service: String, attempt: u32 },
    RestartFailed { service: String, attempt: u32, error: String },
    RestartAborted { service: String, reason: String },
    MaxRestartsExceeded { service: String },
    RestartWindowReset { service: String },
}

impl RestartManager {
    /// Create a new restart manager
    pub fn new(config: RestartConfig) -> Self {
        let (event_tx, _) = mpsc::channel(1000);
        Self {
            config,
            attempts: Arc::new(RwLock::new(HashMap::new())),
            delays: Arc::new(RwLock::new(HashMap::new())),
            event_tx,
        }
    }

    /// Get event receiver
    pub fn events(&self) -> mpsc::Receiver<RestartEvent> {
        self.event_tx.subscribe()
    }

    /// Handle a service failure
    pub async fn handle_failure(&self, service: &str, reason: String) -> Result<()> {
        info!("Handling failure for service {}: {}", service, reason);
        
        // Record attempt
        let attempt = RestartAttempt {
            timestamp: Instant::now(),
            reason,
        };
        
        let mut attempts = self.attempts.write().await;
        let service_attempts = attempts.entry(service.to_string()).or_default();
        service_attempts.push(attempt);
        
        // Clean old attempts outside window
        let window_start = Instant::now() - self.config.window;
        service_attempts.retain(|a| a.timestamp > window_start);
        
        let attempt_count = service_attempts.len() as u32;
        
        // Check if we should restart
        if attempt_count >= self.config.max_restarts {
            warn!("Max restarts exceeded for service {} ({} in {:?})", 
                  service, attempt_count, self.config.window);
            let _ = self.event_tx.send(RestartEvent::MaxRestartsExceeded { 
                service: service.to_string() 
            }).await;
            return Err(Error::Other(format!("Max restarts exceeded for {}", service)));
        }

        // Calculate delay with exponential backoff
        let mut delays = self.delays.write().await;
        let current_delay = delays.get(service).copied().unwrap_or(self.config.min_delay);
        
        // Add jitter
        let jitter = current_delay.as_secs_f64() * self.config.jitter * (rand::random::<f64>() * 2.0 - 1.0);
        let delay = Duration::from_secs_f64((current_delay.as_secs_f64() + jitter).max(self.config.min_delay.as_secs_f64()));
        
        // Update delay for next time (exponential backoff)
        let next_delay = Duration::from_secs_f64(
            (current_delay.as_secs_f64() * self.config.backoff_factor)
                .min(self.config.max_delay.as_secs_f64())
        );
        delays.insert(service.to_string(), next_delay);

        info!("Scheduling restart for {} in {:?} (attempt {})", service, delay, attempt_count);
        let _ = self.event_tx.send(RestartEvent::RestartScheduled { 
            service: service.to_string(), 
            delay,
            attempt: attempt_count,
        }).await;

        Ok(())
    }

    /// Execute restart with delay
    pub async fn execute_restart<F, Fut>(&self, service: &str, restart_fn: F) -> Result<()>
    where
        F: FnOnce() -> Fut,
        Fut: std::future::Future<Output = Result<()>>,
    {
        // Get current delay
        let delay = {
            let delays = self.delays.read().await;
            delays.get(service).copied().unwrap_or(self.config.min_delay)
        };

        let attempt = {
            let attempts = self.attempts.read().await;
            attempts.get(service).map(|a| a.len() as u32).unwrap_or(0)
        };

        let _ = self.event_tx.send(RestartEvent::RestartStarted { 
            service: service.to_string(), 
            attempt 
        }).await;

        // Wait for delay
        tokio::time::sleep(delay).await;

        // Execute restart
        match restart_fn().await {
            Ok(_) => {
                info!("Restart succeeded for {}", service);
                let _ = self.event_tx.send(RestartEvent::RestartSucceeded { 
                    service: service.to_string(), 
                    attempt 
                }).await;
                
                // Reset delay on success
                self.delays.write().await.insert(service.to_string(), self.config.min_delay);
                Ok(())
            }
            Err(e) => {
                error!("Restart failed for {}: {}", service, e);
                let _ = self.event_tx.send(RestartEvent::RestartFailed { 
                    service: service.to_string(), 
                    attempt,
                    error: e.to_string(),
                }).await;
                Err(e)
            }
        }
    }

    /// Check if service can be restarted
    pub async fn can_restart(&self, service: &str) -> bool {
        let attempts = self.attempts.read().await;
        if let Some(service_attempts) = attempts.get(service) {
            let window_start = Instant::now() - self.config.window;
            let recent = service_attempts.iter().filter(|a| a.timestamp > window_start).count();
            recent < self.config.max_restarts as usize
        } else {
            true
        }
    }

    /// Get restart count in current window
    pub async fn restart_count(&self, service: &str) -> u32 {
        let attempts = self.attempts.read().await;
        if let Some(service_attempts) = attempts.get(service) {
            let window_start = Instant::now() - self.config.window;
            service_attempts.iter().filter(|a| a.timestamp > window_start).count() as u32
        } else {
            0
        }
    }

    /// Reset restart history for a service
    pub async fn reset(&self, service: &str) {
        self.attempts.write().await.remove(service);
        self.delays.write().await.remove(service);
        let _ = self.event_tx.send(RestartEvent::RestartWindowReset { 
            service: service.to_string() 
        }).await;
    }

    /// Get current delay for a service
    pub async fn current_delay(&self, service: &str) -> Duration {
        self.delays.read().await
            .get(service)
            .copied()
            .unwrap_or(self.config.min_delay)
    }

    /// Get all restart histories
    pub async fn all_histories(&self) -> HashMap<String, Vec<RestartAttempt>> {
        self.attempts.read().await.clone()
    }
}

/// Restart policy wrapper for integration with service definitions
#[derive(Debug, Clone)]
pub struct RestartPolicy {
    core_policy: CoreRestartPolicy,
    manager: Arc<RestartManager>,
}

impl RestartPolicy {
    /// Create from core policy
    pub fn new(core_policy: CoreRestartPolicy, manager: Arc<RestartManager>) -> Self {
        Self {
            core_policy,
            manager,
        }
    }

    /// Check if should restart based on exit code and signal
    pub fn should_restart(&self, exit_code: Option<i32>, signal: Option<i32>) -> bool {
        self.core_policy.should_restart(exit_code, signal)
    }

    /// Handle service failure
    pub async fn handle_failure(&self, service: &str, reason: String) -> Result<()> {
        self.manager.handle_failure(service, reason).await
    }

    /// Execute restart
    pub async fn execute_restart<F, Fut>(&self, service: &str, restart_fn: F) -> Result<()>
    where
        F: FnOnce() -> Fut,
        Fut: std::future::Future<Output = Result<()>>,
    {
        self.manager.execute_restart(service, restart_fn).await
    }
}

/// Restart limiter for global limits
pub struct RestartLimiter {
    global_max: u32,
    global_window: Duration,
    attempts: Arc<RwLock<Vec<Instant>>>,
}

impl RestartLimiter {
    /// Create a new restart limiter
    pub fn new(global_max: u32, window: Duration) -> Self {
        Self {
            global_max,
            global_window: window,
            attempts: Arc::new(RwLock::new(Vec::new())),
        }
    }

    /// Check if a restart is allowed globally
    pub async fn allow_restart(&self) -> bool {
        let mut attempts = self.attempts.write().await;
        let window_start = Instant::now() - self.global_window;
        attempts.retain(|t| *t > window_start);
        
        if attempts.len() >= self.global_max as usize {
            false
        } else {
            attempts.push(Instant::now());
            true
        }
    }

    /// Get current global restart count
    pub async fn count(&self) -> usize {
        let attempts = self.attempts.read().await;
        let window_start = Instant::now() - self.global_window;
        attempts.iter().filter(|t| **t > window_start).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[tokio::test]
    async fn test_restart_manager() {
        let config = RestartConfig {
            max_restarts: 3,
            window: Duration::from_secs(60),
            min_delay: Duration::from_millis(10),
            max_delay: Duration::from_secs(1),
            backoff_factor: 2.0,
            jitter: 0.0,
            restart_on_oom: true,
            restart_on_crash: true,
        };
        
        let manager = RestartManager::new(config);
        
        // First failure - should allow restart
        manager.handle_failure("test", "crashed".to_string()).await.unwrap();
        assert!(manager.can_restart("test").await);
        assert_eq!(manager.restart_count("test").await, 1);
        
        // Second failure
        manager.handle_failure("test", "crashed".to_string()).await.unwrap();
        assert_eq!(manager.restart_count("test").await, 2);
        
        // Third failure - max reached
        manager.handle_failure("test", "crashed".to_string()).await.unwrap();
        assert!(!manager.can_restart("test").await);
        assert_eq!(manager.restart_count("test").await, 3);
    }

    #[tokio::test]
    async fn test_restart_backoff() {
        let config = RestartConfig {
            max_restarts: 5,
            window: Duration::from_secs(60),
            min_delay: Duration::from_millis(10),
            max_delay: Duration::from_secs(10),
            backoff_factor: 2.0,
            jitter: 0.0,
            restart_on_oom: true,
            restart_on_crash: true,
        };
        
        let manager = RestartManager::new(config);
        
        manager.handle_failure("test", "fail".to_string()).await.unwrap();
        let d1 = manager.current_delay("test").await;
        
        manager.handle_failure("test", "fail".to_string()).await.unwrap();
        let d2 = manager.current_delay("test").await;
        
        // Delay should increase (exponential backoff)
        assert!(d2 >= d1);
    }

    #[tokio::test]
    async fn test_restart_reset() {
        let config = RestartConfig::default();
        let manager = RestartManager::new(config);
        
        manager.handle_failure("test", "fail".to_string()).await.unwrap();
        assert_eq!(manager.restart_count("test").await, 1);
        
        manager.reset("test").await;
        assert_eq!(manager.restart_count("test").await, 0);
        assert_eq!(manager.current_delay("test").await, config.min_delay);
    }

    #[tokio::test]
    async fn test_restart_limiter() {
        let limiter = RestartLimiter::new(3, Duration::from_secs(60));
        
        assert!(limiter.allow_restart().await);
        assert!(limiter.allow_restart().await);
        assert!(limiter.allow_restart().await);
        assert!(!limiter.allow_restart().await);
        
        assert_eq!(limiter.count().await, 3);
    }
}