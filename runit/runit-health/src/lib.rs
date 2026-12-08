//! Health checks and automatic restart for runit services

pub mod checker;
pub mod monitor;
pub mod restart;

pub use checker::{HealthChecker, HealthCheck, HealthCheckResult, HealthStatus};
pub use monitor::{HealthMonitor, MonitorConfig};
pub use restart::{RestartPolicy, RestartManager, RestartConfig};

use runit_core::{Error, Result, Service, HealthCheck as CoreHealthCheck};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::RwLock;
use chrono::{DateTime, Utc};
use dashmap::DashMap;

/// Health check manager for all services
pub struct HealthManager {
    /// Checkers per service
    checkers: DashMap<String, Arc<HealthChecker>>,
    /// Monitor
    monitor: Arc<HealthMonitor>,
    /// Restart manager
    restart_mgr: Arc<RestartManager>,
}

impl HealthManager {
    /// Create a new health manager
    pub fn new(monitor_config: MonitorConfig, restart_config: RestartConfig) -> Self {
        Self {
            checkers: DashMap::new(),
            monitor: Arc::new(HealthMonitor::new(monitor_config)),
            restart_mgr: Arc::new(RestartManager::new(restart_config)),
        }
    }

    /// Register a service for health checking
    pub fn register(&self, service: &Service) -> Result<()> {
        if let Some(hc) = &service.run.health_check {
            let checker = HealthChecker::new(service.name.clone(), hc.clone());
            self.checkers.insert(service.name.clone(), Arc::new(checker));
            
            // Register with monitor
            self.monitor.register(service.name.clone(), hc.clone());
        }
        Ok(())
    }

    /// Unregister a service
    pub fn unregister(&self, name: &str) {
        self.checkers.remove(name);
        self.monitor.unregister(name);
    }

    /// Run health check for a service
    pub async fn check(&self, name: &str) -> Result<HealthCheckResult> {
        if let Some(checker) = self.checkers.get(name) {
            checker.check().await
        } else {
            Err(Error::ServiceNotFound(name.to_string()))
        }
    }

    /// Get health status for a service
    pub fn status(&self, name: &str) -> Option<HealthStatus> {
        self.checkers.get(name).map(|c| c.status())
    }

    /// Get all health statuses
    pub fn all_statuses(&self) -> Vec<(String, HealthStatus)> {
        self.checkers.iter()
            .map(|entry| (entry.key().clone(), entry.value().status()))
            .collect()
    }

    /// Start monitoring
    pub async fn start_monitoring(&self) -> Result<()> {
        self.monitor.start().await
    }

    /// Stop monitoring
    pub async fn stop_monitoring(&self) -> Result<()> {
        self.monitor.stop().await
    }

    /// Handle service failure
    pub async fn handle_failure(&self, name: &str, reason: String) -> Result<()> {
        self.restart_mgr.handle_failure(name, reason).await
    }
}

/// Health check trait for custom checks
#[async_trait::async_trait]
pub trait HealthCheck: Send + Sync {
    /// Run the health check
    async fn check(&self) -> Result<HealthCheckResult>;
    
    /// Get check name
    fn name(&self) -> &str;
    
    /// Get check timeout
    fn timeout(&self) -> Duration;
    
    /// Get check interval
    fn interval(&self) -> Duration;
}

/// Built-in health check types
pub mod builtin {
    use super::*;
    use std::process::Command;
    use tokio::process::Command as TokioCommand;
    use tokio::time::timeout;
    use std::net::{TcpStream, ToSocketAddrs};
    use std::time::Duration;

    /// HTTP health check
    pub struct HttpHealthCheck {
        name: String,
        url: String,
        expected_status: u16,
        timeout: Duration,
        interval: Duration,
    }

    impl HttpHealthCheck {
        pub fn new(name: String, url: String) -> Self {
            Self {
                name,
                url,
                expected_status: 200,
                timeout: Duration::from_secs(10),
                interval: Duration::from_secs(30),
            }
        }

        pub fn with_status(mut self, status: u16) -> Self {
            self.expected_status = status;
            self
        }

        pub fn with_timeout(mut self, timeout: Duration) -> Self {
            self.timeout = timeout;
            self
        }

        pub fn with_interval(mut self, interval: Duration) -> Self {
            self.interval = interval;
            self
        }
    }

    #[async_trait::async_trait]
    impl HealthCheck for HttpHealthCheck {
        async fn check(&self) -> Result<HealthCheckResult> {
            let client = reqwest::Client::builder()
                .timeout(self.timeout)
                .build()
                .map_err(|e| Error::Other(e.to_string()))?;

            let start = std::time::Instant::now();
            let result = timeout(self.timeout, client.get(&self.url).send()).await;
            let duration = start.elapsed();

            match result {
                Ok(Ok(response)) => {
                    if response.status().as_u16() == self.expected_status {
                        Ok(HealthCheckResult::healthy(self.name.clone(), duration))
                    } else {
                        Ok(HealthCheckResult::unhealthy(
                            self.name.clone(),
                            format!("HTTP {}", response.status()),
                            duration,
                        ))
                    }
                }
                Ok(Err(e)) => {
                    Ok(HealthCheckResult::unhealthy(
                        self.name.clone(),
                        format!("Request failed: {}", e),
                        duration,
                    ))
                }
                Err(_) => {
                    Ok(HealthCheckResult::unhealthy(
                        self.name.clone(),
                        "Request timeout".to_string(),
                        duration,
                    ))
                }
            }
        }

        fn name(&self) -> &str {
            &self.name
        }

        fn timeout(&self) -> Duration {
            self.timeout
        }

        fn interval(&self) -> Duration {
            self.interval
        }
    }

    /// TCP port health check
    pub struct TcpHealthCheck {
        name: String,
        host: String,
        port: u16,
        timeout: Duration,
        interval: Duration,
    }

    impl TcpHealthCheck {
        pub fn new(name: String, host: String, port: u16) -> Self {
            Self {
                name,
                host,
                port,
                timeout: Duration::from_secs(5),
                interval: Duration::from_secs(30),
            }
        }

        pub fn with_timeout(mut self, timeout: Duration) -> Self {
            self.timeout = timeout;
            self
        }

        pub fn with_interval(mut self, interval: Duration) -> Self {
            self.interval = interval;
            self
        }
    }

    #[async_trait::async_trait]
    impl HealthCheck for TcpHealthCheck {
        async fn check(&self) -> Result<HealthCheckResult> {
            let addr = format!("{}:{}", self.host, self.port);
            let start = std::time::Instant::now();
            
            let result = timeout(self.timeout, async {
                TcpStream::connect(&addr)
            }).await;

            let duration = start.elapsed();

            match result {
                Ok(Ok(_)) => Ok(HealthCheckResult::healthy(self.name.clone(), duration)),
                Ok(Err(e)) => Ok(HealthCheckResult::unhealthy(
                    self.name.clone(),
                    format!("Connection failed: {}", e),
                    duration,
                )),
                Err(_) => Ok(HealthCheckResult::unhealthy(
                    self.name.clone(),
                    "Connection timeout".to_string(),
                    duration,
                )),
            }
        }

        fn name(&self) -> &str {
            &self.name
        }

        fn timeout(&self) -> Duration {
            self.timeout
        }

        fn interval(&self) -> Duration {
            self.interval
        }
    }

    /// Command health check
    pub struct CommandHealthCheck {
        name: String,
        command: String,
        args: Vec<String>,
        timeout: Duration,
        interval: Duration,
        success_codes: Vec<i32>,
    }

    impl CommandHealthCheck {
        pub fn new(name: String, command: String, args: Vec<String>) -> Self {
            Self {
                name,
                command,
                args,
                timeout: Duration::from_secs(30),
                interval: Duration::from_secs(60),
                success_codes: vec![0],
            }
        }

        pub fn with_timeout(mut self, timeout: Duration) -> Self {
            self.timeout = timeout;
            self
        }

        pub fn with_interval(mut self, interval: Duration) -> Self {
            self.interval = interval;
            self
        }

        pub fn with_success_codes(mut self, codes: Vec<i32>) -> Self {
            self.success_codes = codes;
            self
        }
    }

    #[async_trait::async_trait]
    impl HealthCheck for CommandHealthCheck {
        async fn check(&self) -> Result<HealthCheckResult> {
            let start = std::time::Instant::now();
            
            let result = timeout(self.timeout, async {
                TokioCommand::new(&self.command)
                    .args(&self.args)
                    .output()
                    .await
            }).await;

            let duration = start.elapsed();

            match result {
                Ok(Ok(output)) => {
                    let code = output.status.code().unwrap_or(-1);
                    if self.success_codes.contains(&code) {
                        Ok(HealthCheckResult::healthy(self.name.clone(), duration))
                    } else {
                        Ok(HealthCheckResult::unhealthy(
                            self.name.clone(),
                            format!("Exit code: {}", code),
                            duration,
                        ))
                    }
                }
                Ok(Err(e)) => Ok(HealthCheckResult::unhealthy(
                    self.name.clone(),
                    format!("Command failed: {}", e),
                    duration,
                )),
                Err(_) => Ok(HealthCheckResult::unhealthy(
                    self.name.clone(),
                    "Command timeout".to_string(),
                    duration,
                )),
            }
        }

        fn name(&self) -> &str {
            &self.name
        }

        fn timeout(&self) -> Duration {
            self.timeout
        }

        fn interval(&self) -> Duration {
            self.interval
        }
    }

    /// Script health check (shell script)
    pub struct ScriptHealthCheck {
        name: String,
        script: String,
        timeout: Duration,
        interval: Duration,
    }

    impl ScriptHealthCheck {
        pub fn new(name: String, script: String) -> Self {
            Self {
                name,
                script,
                timeout: Duration::from_secs(30),
                interval: Duration::from_secs(60),
            }
        }

        pub fn with_timeout(mut self, timeout: Duration) -> Self {
            self.timeout = timeout;
            self
        }

        pub fn with_interval(mut self, interval: Duration) -> Self {
            self.interval = interval;
            self
        }
    }

    #[async_trait::async_trait]
    impl HealthCheck for ScriptHealthCheck {
        async fn check(&self) -> Result<HealthCheckResult> {
            let start = std::time::Instant::now();
            
            let result = timeout(self.timeout, async {
                TokioCommand::new("sh")
                    .arg("-c")
                    .arg(&self.script)
                    .output()
                    .await
            }).await;

            let duration = start.elapsed();

            match result {
                Ok(Ok(output)) => {
                    if output.status.success() {
                        Ok(HealthCheckResult::healthy(self.name.clone(), duration))
                    } else {
                        Ok(HealthCheckResult::unhealthy(
                            self.name.clone(),
                            format!("Script failed with exit code: {}", output.status.code().unwrap_or(-1)),
                            duration,
                        ))
                    }
                }
                Ok(Err(e)) => Ok(HealthCheckResult::unhealthy(
                    self.name.clone(),
                    format!("Script failed: {}", e),
                    duration,
                )),
                Err(_) => Ok(HealthCheckResult::unhealthy(
                    self.name.clone(),
                    "Script timeout".to_string(),
                    duration,
                )),
            }
        }

        fn name(&self) -> &str {
            &self.name
        }

        fn timeout(&self) -> Duration {
            self.timeout
        }

        fn interval(&self) -> Duration {
            self.interval
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::builtin::*;
    use std::time::Duration;

    #[tokio::test]
    async fn test_command_health_check() {
        let check = CommandHealthCheck::new(
            "test".to_string(),
            "echo".to_string(),
            vec!["hello".to_string()],
        ).with_timeout(Duration::from_secs(5));

        let result = check.check().await.unwrap();
        assert!(result.healthy);
        assert_eq!(result.check_name, "test");
    }

    #[tokio::test]
    async fn test_failing_command_health_check() {
        let check = CommandHealthCheck::new(
            "fail".to_string(),
            "false".to_string(),
            vec![],
        ).with_timeout(Duration::from_secs(5));

        let result = check.check().await.unwrap();
        assert!(!result.healthy);
    }

    #[tokio::test]
    async fn test_tcp_health_check() {
        // This would need a running server to test properly
        let check = TcpHealthCheck::new("tcp".to_string(), "127.0.0.1".to_string(), 9999)
            .with_timeout(Duration::from_millis(100));
        
        let result = check.check().await.unwrap();
        assert!(!result.healthy); // Should fail as nothing is listening
    }
}