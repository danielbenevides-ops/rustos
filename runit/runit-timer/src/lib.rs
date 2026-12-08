//! Timer services for runit (cron-like scheduling)

pub mod timer;
pub mod schedule;
pub mod job;

pub use timer::{TimerService, TimerConfig, TimerEvent};
pub use schedule::{Schedule, ScheduleParser, CronScheduleWrapper, IntervalSchedule};
pub use job::{TimerJob, JobConfig, JobStatus};

use runit_core::{Error, Result, Service, ServiceType};
use std::path::{Path, PathBuf};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tokio::time::{interval, Duration, Instant};
use cron::Schedule as CronSchedule;
use std::str::FromStr;
use tracing::{debug, info, warn};
use chrono::{DateTime, Utc, TimeZone};

/// Main timer manager for runit
pub struct TimerManager {
    /// Timer directory
    timer_dir: PathBuf,
    /// Active timers
    timers: Arc<RwLock<HashMap<String, TimerService>>>,
    /// Timer jobs
    jobs: Arc<RwLock<HashMap<String, TimerJob>>>,
    /// Configuration
    config: TimerConfig,
}

/// Timer configuration
#[derive(Debug, Clone)]
pub struct TimerConfig {
    /// Timer directory
    pub timer_dir: PathBuf,
    /// Default timezone
    pub default_timezone: String,
    /// Max concurrent jobs
    pub max_concurrent: usize,
    /// Job history size
    pub history_size: usize,
    /// Enable persistent timers
    pub persistent: bool,
}

impl Default for TimerConfig {
    fn default() -> Self {
        Self {
            timer_dir: PathBuf::from("/run/runit/timers"),
            default_timezone: "UTC".to_string(),
            max_concurrent: 10,
            history_size: 100,
            persistent: true,
        }
    }
}

impl TimerManager {
    /// Create a new timer manager
    pub fn new(config: TimerConfig) -> Result<Self> {
        std::fs::create_dir_all(&config.timer_dir)?;
        
        Ok(Self {
            timer_dir: config.timer_dir.clone(),
            timers: Arc::new(RwLock::new(HashMap::new())),
            jobs: Arc::new(RwLock::new(HashMap::new())),
            config,
        })
    }

    /// Load timers from directory
    pub async fn load_timers(&self) -> Result<()> {
        for entry in std::fs::read_dir(&self.timer_dir)? {
            let entry = entry?;
            let path = entry.path();
            
            if path.is_dir() {
                if let Ok(timer) = TimerService::load_from_dir(&path) {
                    self.timers.write().await.insert(timer.name.clone(), timer);
                }
            } else if path.extension().map_or(false, |e| e == "timer") {
                if let Ok(timer) = TimerService::load_from_file(&path) {
                    self.timers.write().await.insert(timer.name.clone(), timer);
                }
            }
        }
        
        info!("Loaded {} timers", self.timers.read().await.len());
        Ok(())
    }

    /// Start all timers
    pub async fn start_all(&self) -> Result<()> {
        let timers = self.timers.read().await;
        for (name, timer) in timers.iter() {
            timer.start(self.jobs.clone(), self.config.max_concurrent).await?;
            info!("Started timer: {}", name);
        }
        Ok(())
    }

    /// Stop all timers
    pub async fn stop_all(&self) -> Result<()> {
        let timers = self.timers.read().await;
        for (name, timer) in timers.iter() {
            timer.stop().await;
            info!("Stopped timer: {}", name);
        }
        Ok(())
    }

    /// Add a timer
    pub async fn add_timer(&self, timer: TimerService) -> Result<()> {
        timer.validate()?;
        self.timers.write().await.insert(timer.name.clone(), timer);
        Ok(())
    }

    /// Remove a timer
    pub async fn remove_timer(&self, name: &str) -> Result<()> {
        if let Some(timer) = self.timers.write().await.remove(name) {
            timer.stop().await;
        }
        Ok(())
    }

    /// Get timer status
    pub async fn get_timer_status(&self, name: &str) -> Option<TimerStatus> {
        self.timers.read().await.get(name).map(|t| t.status())
    }

    /// List all timers
    pub async fn list_timers(&self) -> Vec<String> {
        self.timers.read().await.keys().cloned().collect()
    }

    /// Trigger a timer manually
    pub async fn trigger_timer(&self, name: &str) -> Result<()> {
        if let Some(timer) = self.timers.read().await.get(name) {
            timer.trigger(self.jobs.clone(), self.config.max_concurrent).await
        } else {
            Err(Error::ServiceNotFound(name.to_string()))
        }
    }

    /// Get job history
    pub async fn get_job_history(&self, timer_name: &str) -> Vec<JobExecution> {
        self.jobs.read().await
            .get(timer_name)
            .map(|j| j.history.clone())
            .unwrap_or_default()
    }
}

/// Timer status
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct TimerStatus {
    pub name: String,
    pub enabled: bool,
    pub next_run: DateTime<Utc>,
    pub last_run: Option<DateTime<Utc>>,
    pub running: bool,
}

/// Job execution record
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct JobExecution {
    pub id: String,
    pub started_at: DateTime<Utc>,
    pub completed_at: DateTime<Utc>,
    pub status: JobStatus,
    pub exit_code: Option<i32>,
    pub output: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn test_timer_config_default() {
        let config = TimerConfig::default();
        assert_eq!(config.timer_dir, PathBuf::from("/run/runit/timers"));
        assert_eq!(config.max_concurrent, 10);
    }

    #[test]
    fn test_schedule_parser() {
        let schedule = ScheduleParser::parse("* * * * *").unwrap();
        assert!(matches!(schedule, Schedule::Cron(_)));
        
        let schedule = ScheduleParser::parse("30s").unwrap();
        assert!(matches!(schedule, Schedule::Interval(_)));
        
        let schedule = ScheduleParser::parse("5m").unwrap();
        assert!(matches!(schedule, Schedule::Interval(_)));
    }
}