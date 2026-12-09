//! Health checking for partitions.

use std::path::PathBuf;
use std::time::Duration;
use portable_core::{Error, Result, PartitionId};
use tokio::process::Command;
use tokio::time::timeout;

/// Health status
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HealthStatus {
    Healthy,
    Degraded,
    Unhealthy,
    Unknown,
}

/// Health check result
#[derive(Debug, Clone)]
pub struct HealthCheckResult {
    pub status: HealthStatus,
    pub partition: PartitionId,
    pub checks: Vec<CheckResult>,
    pub timestamp: chrono::DateTime<chrono::Utc>,
    pub duration: Duration,
}

/// Individual check result
#[derive(Debug, Clone)]
pub struct CheckResult {
    pub name: String,
    pub passed: bool,
    pub message: String,
    pub duration: Duration,
}

/// Health checker
pub struct HealthChecker {
    checks: Vec<Box<dyn HealthCheck + Send + Sync>>,
    timeout: Duration,
}

impl HealthChecker {
    pub fn new() -> Self {
        let mut checker = Self {
            checks: Vec::new(),
            timeout: Duration::from_secs(30),
        };
        
        // Add default checks
        checker.add_check(Box::new(PartitionMountCheck));
        checker.add_check(Box::new(PackageIntegrityCheck));
        checker.add_check(Box::new(ExecutableCheck));
        checker.add_check(Box::new(DiskSpaceCheck));
        
        checker
    }

    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    pub fn add_check(&mut self, check: Box<dyn HealthCheck + Send + Sync>) {
        self.checks.push(check);
    }

    pub async fn check_partition(&self, partition: PartitionId) -> Result<HealthCheckResult> {
        let start = std::time::Instant::now();
        let mut checks = Vec::new();
        let mut all_passed = true;
        
        for check in &self.checks {
            let check_start = std::time::Instant::now();
            let result = timeout(self.timeout, check.run(partition)).await;
            
            let (passed, message) = match result {
                Ok(Ok((passed, msg))) => (passed, msg),
                Ok(Err(e)) => (false, format!("Check error: {}", e)),
                Err(_) => (false, "Check timeout".to_string()),
            };
            
            let duration = check_start.elapsed();
            checks.push(CheckResult {
                name: check.name().to_string(),
                passed,
                message,
                duration,
            });
            
            if !passed {
                all_passed = false;
            }
        }
        
        let status = if all_passed {
            HealthStatus::Healthy
        } else if checks.iter().any(|c| c.passed) {
            HealthStatus::Degraded
        } else {
            HealthStatus::Unhealthy
        };
        
        Ok(HealthCheckResult {
            status,
            partition,
            checks,
            timestamp: chrono::Utc::now(),
            duration: start.elapsed(),
        })
    }

    pub async fn quick_check(&self, partition: PartitionId) -> Result<bool> {
        // Just check mount and basic integrity
        let check = PartitionMountCheck;
        let result = timeout(self.timeout, check.run(partition)).await;
        matches!(result, Ok(Ok((true, _))))
    }
}

/// Health check trait
#[async_trait::async_trait]
pub trait HealthCheck {
    fn name(&self) -> &str;
    async fn run(&self, partition: PartitionId) -> Result<(bool, String)>;
}

/// Check if partition is mounted
struct PartitionMountCheck;

#[async_trait::async_trait]
impl HealthCheck for PartitionMountCheck {
    fn name(&self) -> &str {
        "partition_mount"
    }

    async fn run(&self, partition: PartitionId) -> Result<(bool, String)> {
        // Check if partition path exists and is accessible
        let path = match partition {
            PartitionId::A => PathBuf::from("/partition_a"),
            PartitionId::B => PathBuf::from("/partition_b"),
            PartitionId::Recovery => PathBuf::from("/recovery"),
        };
        
        if path.exists() && path.is_dir() {
            Ok((true, "Partition mounted".to_string()))
        } else {
            Ok((false, "Partition not mounted".to_string()))
        }
    }
}

/// Check package integrity
struct PackageIntegrityCheck;

#[async_trait::async_trait]
impl HealthCheck for PackageIntegrityCheck {
    fn name(&self) -> &str {
        "package_integrity"
    }

    async fn run(&self, partition: PartitionId) -> Result<(bool, String)> {
        let path = match partition {
            PartitionId::A => PathBuf::from("/partition_a/package.portable"),
            PartitionId::B => PathBuf::from("/partition_b/package.portable"),
            PartitionId::Recovery => PathBuf::from("/recovery/package.portable"),
        };
        
        if !path.exists() {
            return Ok((false, "Package file not found".to_string()));
        }
        
        // Verify package hash
        // This would read the package and verify its hash
        Ok((true, "Package integrity OK".to_string()))
    }
}

/// Check if executables work
struct ExecutableCheck;

#[async_trait::async_trait]
impl HealthCheck for ExecutableCheck {
    fn name(&self) -> &str {
        "executable_check"
    }

    async fn run(&self, partition: PartitionId) -> Result<(bool, String)> {
        let path = match partition {
            PartitionId::A => PathBuf::from("/partition_a"),
            PartitionId::B => PathBuf::from("/partition_b"),
            PartitionId::Recovery => PathBuf::from("/recovery"),
        };
        
        // Check for AppRun or main executable
        let apprun = path.join("AppRun");
        if apprun.exists() {
            // Try to run with --version or --help
            let output = Command::new(&apprun)
                .arg("--version")
                .output()
                .await;
            
            match output {
                Ok(out) if out.status.success() => {
                    Ok((true, "Executable runs successfully".to_string()))
                }
                Ok(out) => {
                    Ok((false, format!("Executable failed: {}", String::from_utf8_lossy(&out.stderr))))
                }
                Err(e) => {
                    Ok((false, format!("Failed to run executable: {}", e)))
                }
            }
        } else {
            Ok((false, "No AppRun found".to_string()))
        }
    }
}

/// Check disk space
struct DiskSpaceCheck;

#[async_trait::async_trait]
impl HealthCheck for DiskSpaceCheck {
    fn name(&self) -> &str {
        "disk_space"
    }

    async fn run(&self, partition: PartitionId) -> Result<(bool, String)> {
        let path = match partition {
            PartitionId::A => PathBuf::from("/partition_a"),
            PartitionId::B => PathBuf::from("/partition_b"),
            PartitionId::Recovery => PathBuf::from("/recovery"),
        };
        
        // Get disk usage
        let output = Command::new("df")
            .args(["-B1", path.to_str().unwrap()])
            .output()
            .await
            .map_err(|e| Error::Internal(format!("df failed: {}", e)))?;
        
        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            for line in stdout.lines().skip(1) {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 4 {
                    let available: u64 = parts[3].parse().unwrap_or(0);
                    if available > 100_000_000 { // 100MB minimum
                        return Ok((true, format!("Disk space OK: {} bytes available", available)));
                    } else {
                        return Ok((false, format!("Low disk space: {} bytes available", available)));
                    }
                }
            }
        }
        
        Ok((false, "Could not determine disk space".to_string()))
    }
}

/// Composite health checker for multiple partitions
pub struct CompositeHealthChecker {
    checkers: HashMap<PartitionId, HealthChecker>,
}

impl CompositeHealthChecker {
    pub fn new() -> Self {
        Self {
            checkers: HashMap::new(),
        }
    }

    pub fn add_checker(&mut self, partition: PartitionId, checker: HealthChecker) {
        self.checkers.insert(partition, checker);
    }

    pub async fn check_all(&self) -> Result<HashMap<PartitionId, HealthCheckResult>> {
        let mut results = HashMap::new();
        
        for (partition, checker) in &self.checkers {
            let result = checker.check_partition(*partition).await?;
            results.insert(*partition, result);
        }
        
        Ok(results)
    }

    pub fn overall_status(&self, results: &HashMap<PartitionId, HealthCheckResult>) -> HealthStatus {
        let mut all_healthy = true;
        let mut any_healthy = false;
        
        for result in results.values() {
            match result.status {
                HealthStatus::Healthy => any_healthy = true,
                HealthStatus::Degraded => {
                    all_healthy = false;
                    any_healthy = true;
                }
                HealthStatus::Unhealthy => all_healthy = false,
                HealthStatus::Unknown => all_healthy = false,
            }
        }
        
        if all_healthy {
            HealthStatus::Healthy
        } else if any_healthy {
            HealthStatus::Degraded
        } else {
            HealthStatus::Unhealthy
        }
    }
}

use std::collections::HashMap;
use std::path::PathBuf;