use crate::config::HealthConfig;
use crate::database::Database;
use crate::error::{RepoError, Result};
use crate::gpg::GpgManager;
use crate::mirror::MirrorManager;
use crate::repository::Repository;
use crate::stats::StatsManager;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::RwLock;
use tracing::info;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthStatus {
    pub status: HealthState,
    pub timestamp: chrono::DateTime<chrono::Utc>,
    pub version: String,
    pub uptime_seconds: u64,
    pub checks: HashMap<String, ComponentHealth>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum HealthState {
    Healthy,
    Degraded,
    Unhealthy,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComponentHealth {
    pub status: HealthState,
    pub message: String,
    pub latency_ms: Option<u64>,
    pub details: Option<serde_json::Value>,
}

pub struct HealthChecker {
    config: HealthConfig,
    db: Arc<Database>,
    repository: Arc<Repository>,
    gpg_manager: Arc<GpgManager>,
    mirror_manager: Arc<MirrorManager>,
    stats_manager: Arc<StatsManager>,
    start_time: Instant,
    last_check: Arc<RwLock<Option<HealthStatus>>>,
}

impl HealthChecker {
    pub fn new(
        config: HealthConfig,
        db: Arc<Database>,
        repository: Arc<Repository>,
        gpg_manager: Arc<GpgManager>,
        mirror_manager: Arc<MirrorManager>,
        stats_manager: Arc<StatsManager>,
    ) -> Self {
        Self {
            config,
            db,
            repository,
            gpg_manager,
            mirror_manager,
            stats_manager,
            start_time: Instant::now(),
            last_check: Arc::new(RwLock::new(None)),
        }
    }

    pub async fn check(&self) -> Result<HealthStatus> {
        let mut checks = HashMap::new();
        let mut overall_status = HealthState::Healthy;

        let db_check = self.check_database().await;
        let db_status = db_check.status.clone();
        overall_status = overall_status.combine(db_status);
        checks.insert("database".to_string(), db_check);

        let repo_check = self.check_repository().await;
        let repo_status = repo_check.status.clone();
        overall_status = overall_status.combine(repo_status);
        checks.insert("repository".to_string(), repo_check);

        let gpg_check = self.check_gpg().await;
        let gpg_status = gpg_check.status.clone();
        overall_status = overall_status.combine(gpg_status);
        checks.insert("gpg".to_string(), gpg_check);

        let mirror_check = self.check_mirror().await;
        let mirror_status = mirror_check.status.clone();
        overall_status = overall_status.combine(mirror_status);
        checks.insert("mirror".to_string(), mirror_check);

        let stats_check = self.check_stats().await;
        let stats_status = stats_check.status.clone();
        overall_status = overall_status.combine(stats_status);
        checks.insert("stats".to_string(), stats_check);

        let disk_check = self.check_disk_space().await;
        let disk_status = disk_check.status.clone();
        overall_status = overall_status.combine(disk_status);
        checks.insert("disk".to_string(), disk_check);

        let memory_check = self.check_memory().await;
        let memory_status = memory_check.status.clone();
        overall_status = overall_status.combine(memory_status);
        checks.insert("memory".to_string(), memory_check);

        let status = HealthStatus {
            status: overall_status,
            timestamp: chrono::Utc::now(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            uptime_seconds: self.start_time.elapsed().as_secs(),
            checks,
        };

        *self.last_check.write().await = Some(status.clone());

        Ok(status)
    }

    pub async fn get_last_check(&self) -> Option<HealthStatus> {
        self.last_check.read().await.clone()
    }

    async fn check_database(&self) -> ComponentHealth {
        let start = Instant::now();
        
        match sqlx::query("SELECT 1").fetch_one(self.db.pool()).await {
            Ok(_) => ComponentHealth {
                status: HealthState::Healthy,
                message: "Database connection OK".to_string(),
                latency_ms: Some(start.elapsed().as_millis() as u64),
                details: None,
            },
            Err(e) => ComponentHealth {
                status: HealthState::Unhealthy,
                message: format!("Database check failed: {}", e),
                latency_ms: Some(start.elapsed().as_millis() as u64),
                details: Some(serde_json::json!({"error": e.to_string()})),
            },
        }
    }

    async fn check_repository(&self) -> ComponentHealth {
        let start = Instant::now();
        
        let root_exists = self.repository.root_path.exists();
        let index_exists = self.repository.index_path.exists();
        
        let (status, message) = match (root_exists, index_exists) {
            (true, true) => (HealthState::Healthy, "Repository paths OK".to_string()),
            (true, false) => (HealthState::Degraded, "Index path missing".to_string()),
            (false, true) => (HealthState::Degraded, "Root path missing".to_string()),
            (false, false) => (HealthState::Unhealthy, "Repository paths missing".to_string()),
        };

        ComponentHealth {
            status,
            message,
            latency_ms: Some(start.elapsed().as_millis() as u64),
            details: Some(serde_json::json!({
                "root_path": self.repository.root_path.to_string_lossy(),
                "index_path": self.repository.index_path.to_string_lossy(),
                "root_exists": root_exists,
                "index_exists": index_exists,
            })),
        }
    }

    async fn check_gpg(&self) -> ComponentHealth {
        let start = Instant::now();
        
        match self.gpg_manager.list_keys().await {
            Ok(keys) => {
                let has_signing_key = keys.iter().any(|k| k.has_secret && k.subkeys.iter().any(|s| s.can_sign));
                
                let (status, message) = if has_signing_key {
                    (HealthState::Healthy, "GPG keys OK".to_string())
                } else if keys.is_empty() {
                    (HealthState::Degraded, "No GPG keys imported".to_string())
                } else {
                    (HealthState::Degraded, "No signing key available".to_string())
                };

                ComponentHealth {
                    status,
                    message,
                    latency_ms: Some(start.elapsed().as_millis() as u64),
                    details: Some(serde_json::json!({
                        "key_count": keys.len(),
                        "has_signing_key": has_signing_key,
                    })),
                }
            }
            Err(e) => ComponentHealth {
                status: HealthState::Unhealthy,
                message: format!("GPG check failed: {}", e),
                latency_ms: Some(start.elapsed().as_millis() as u64),
                details: Some(serde_json::json!({"error": e.to_string()})),
            },
        }
    }

    async fn check_mirror(&self) -> ComponentHealth {
        let start = Instant::now();
        
        if !self.mirror_manager.config.enabled {
            return ComponentHealth {
                status: HealthState::Healthy,
                message: "Mirror sync disabled".to_string(),
                latency_ms: Some(start.elapsed().as_millis() as u64),
                details: None,
            };
        }

        ComponentHealth {
            status: HealthState::Healthy,
            message: "Mirror sync enabled".to_string(),
            latency_ms: Some(start.elapsed().as_millis() as u64),
            details: Some(serde_json::json!({
                "mirrors": self.mirror_manager.config.mirrors.len(),
                "sync_interval": self.mirror_manager.config.sync_interval,
            })),
        }
    }

    async fn check_stats(&self) -> ComponentHealth {
        let start = Instant::now();
        
        if !self.stats_manager.config.enabled {
            return ComponentHealth {
                status: HealthState::Healthy,
                message: "Statistics disabled".to_string(),
                latency_ms: Some(start.elapsed().as_millis() as u64),
                details: None,
            };
        }

        ComponentHealth {
            status: HealthState::Healthy,
            message: "Statistics enabled".to_string(),
            latency_ms: Some(start.elapsed().as_millis() as u64),
            details: Some(serde_json::json!({
                "track_downloads": self.stats_manager.config.track_downloads,
                "track_searches": self.stats_manager.config.track_searches,
            })),
        }
    }

    async fn check_disk_space(&self) -> ComponentHealth {
        let start = Instant::now();
        
        let path = self.repository.root_path.clone();
        
        match tokio::task::spawn_blocking(move || {
            let output = std::process::Command::new("df")
                .args(["-B1", path.to_str().unwrap_or(".")])
                .output()?;
            
            let output_str = String::from_utf8_lossy(&output.stdout);
            let lines: Vec<&str> = output_str.lines().collect();
            
            if lines.len() < 2 {
                return Err(std::io::Error::new(std::io::ErrorKind::Other, "Unexpected df output"));
            }
            
            let parts: Vec<&str> = lines[1].split_whitespace().collect();
            if parts.len() < 4 {
                return Err(std::io::Error::new(std::io::ErrorKind::Other, "Unexpected df format"));
            }
            
            let total: u64 = parts[1].parse().unwrap_or(0);
            let available: u64 = parts[3].parse().unwrap_or(0);
            let used_percent = if total > 0 { ((total - available) * 100) / total } else { 0 };
            
            Ok((total, available, used_percent))
        }).await {
            Ok(Ok((total, available, used_percent))) => {
                let (status, message) = if used_percent > 90 {
                    (HealthState::Unhealthy, format!("Disk usage critical: {}%", used_percent))
                } else if used_percent > 75 {
                    (HealthState::Degraded, format!("Disk usage high: {}%", used_percent))
                } else {
                    (HealthState::Healthy, format!("Disk usage OK: {}%", used_percent))
                };

                ComponentHealth {
                    status,
                    message,
                    latency_ms: Some(start.elapsed().as_millis() as u64),
                    details: Some(serde_json::json!({
                        "total_bytes": total,
                        "available_bytes": available,
                        "used_percent": used_percent,
                    })),
                }
            }
            Ok(Err(e)) => ComponentHealth {
                status: HealthState::Degraded,
                message: format!("Disk check failed: {}", e),
                latency_ms: Some(start.elapsed().as_millis() as u64),
                details: Some(serde_json::json!({"error": e.to_string()})),
            },
            Err(e) => ComponentHealth {
                status: HealthState::Degraded,
                message: format!("Disk check task failed: {}", e),
                latency_ms: Some(start.elapsed().as_millis() as u64),
                details: Some(serde_json::json!({"error": e.to_string()})),
            },
        }
    }

    async fn check_memory(&self) -> ComponentHealth {
        let start = Instant::now();
        
        #[cfg(target_os = "linux")]
        {
            match tokio::fs::read_to_string("/proc/meminfo").await {
                Ok(content) => {
                    let mut total = 0u64;
                    let mut available = 0u64;
                    
                    for line in content.lines() {
                        if line.starts_with("MemTotal:") {
                            total = line.split_whitespace().nth(1).unwrap_or("0").parse().unwrap_or(0) * 1024;
                        } else if line.starts_with("MemAvailable:") {
                            available = line.split_whitespace().nth(1).unwrap_or("0").parse().unwrap_or(0) * 1024;
                        }
                    }
                    
                    if total > 0 {
                        let used_percent = ((total - available) * 100) / total;
                        let (status, message) = if used_percent > 90 {
                            (HealthState::Unhealthy, format!("Memory usage critical: {}%", used_percent))
                        } else if used_percent > 75 {
                            (HealthState::Degraded, format!("Memory usage high: {}%", used_percent))
                        } else {
                            (HealthState::Healthy, format!("Memory usage OK: {}%", used_percent))
                        };

                        return ComponentHealth {
                            status,
                            message,
                            latency_ms: Some(start.elapsed().as_millis() as u64),
                            details: Some(serde_json::json!({
                                "total_bytes": total,
                                "available_bytes": available,
                                "used_percent": used_percent,
                            })),
                        };
                    }
                }
                Err(e) => {
                    return ComponentHealth {
                        status: HealthState::Degraded,
                        message: format!("Memory check failed: {}", e),
                        latency_ms: Some(start.elapsed().as_millis() as u64),
                        details: Some(serde_json::json!({"error": e.to_string()})),
                    };
                }
            }
        }
        
        #[cfg(not(target_os = "linux"))]
        {
            return ComponentHealth {
                status: HealthState::Healthy,
                message: "Memory check not implemented for this platform".to_string(),
                latency_ms: Some(start.elapsed().as_millis() as u64),
                details: None,
            };
        }
    }
}

impl HealthState {
    fn combine(&self, other: HealthState) -> HealthState {
        use HealthState::*;
        match (self, other) {
            (Unhealthy, _) | (_, Unhealthy) => Unhealthy,
            (Degraded, _) | (_, Degraded) => Degraded,
            (Healthy, Healthy) => Healthy,
        }
    }
}