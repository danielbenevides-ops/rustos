//! Timer implementation

use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, RwLock};
use tokio::time::interval;
use chrono::{DateTime, Utc, TimeZone, Local};
use serde::{Deserialize, Serialize};
use runit_core::{Error, Result};
use tracing::{debug, info, warn};
use crate::parser::{TimerSpecParser, ParsedSpec};

/// Timer specification
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimerSpec {
    /// Cron expression
    pub cron: Option<String>,
    /// Interval
    pub interval: Option<Duration>,
    /// Calendar events (systemd-style)
    pub calendar: Option<String>,
    /// Run once at specific time
    pub once: Option<DateTime<Utc>>,
    /// Start immediately
    pub immediate: bool,
    /// Persistent (run missed executions)
    pub persistent: bool,
    /// Randomized delay
    pub random_delay: Option<Duration>,
    /// Timezone
    pub timezone: Option<String>,
}

impl Default for TimerSpec {
    fn default() -> Self {
        Self {
            cron: None,
            interval: None,
            calendar: None,
            once: None,
            immediate: false,
            persistent: false,
            random_delay: None,
            timezone: None,
        }
    }
}

impl TimerSpec {
    /// Create from health check (reused field)
    pub fn from_health_check(hc: &runit_core::HealthCheck) -> Self {
        Self {
            interval: Some(hc.interval),
            immediate: false,
            persistent: false,
            ..Default::default()
        }
    }

    /// Create from interval
    pub fn every(interval: Duration) -> Self {
        Self {
            interval: Some(interval),
            ..Default::default()
        }
    }

    /// Create from cron expression
    pub fn cron(expr: String) -> Self {
        Self {
            cron: Some(expr),
            ..Default::default()
        }
    }

    /// Create from calendar expression (systemd-style)
    pub fn calendar(expr: String) -> Self {
        Self {
            calendar: Some(expr),
            ..Default::default()
        }
    }

    /// Create for one-time execution
    pub fn at(time: DateTime<Utc>) -> Self {
        Self {
            once: Some(time),
            ..Default::default()
        }
    }
}

/// Timer configuration
#[derive(Debug, Clone)]
pub struct TimerConfig {
    /// Timer name
    pub name: String,
    /// Timer specification
    pub spec: TimerSpec,
    /// Service to activate
    pub service: String,
    /// Activation payload
    pub payload: Option<serde_json::Value>,
    /// Max concurrent runs
    pub max_concurrent: usize,
    /// Skip if previous run still active
    pub skip_if_running: bool,
}

impl TimerConfig {
    /// Create new timer config
    pub fn new(name: String, spec: TimerSpec, service: String) -> Self {
        Self {
            name,
            spec,
            service,
            payload: None,
            max_concurrent: 1,
            skip_if_running: true,
        }
    }
}

/// Timer instance
pub struct Timer {
    config: TimerConfig,
    next_run: Arc<RwLock<Option<DateTime<Utc>>>>,
    last_run: Arc<RwLock<Option<DateTime<Utc>>>>,
    run_count: Arc<RwLock<u64>>,
    running: Arc<RwLock<bool>>,
    shutdown_tx: Option<mpsc::Sender<()>>,
}

impl Timer {
    /// Create a new timer
    pub fn new(name: String, spec: TimerSpec) -> Result<Self> {
        let config = TimerConfig::new(name, spec, String::new());
        Ok(Self {
            config,
            next_run: Arc::new(RwLock::new(None)),
            last_run: Arc::new(RwLock::new(None)),
            run_count: Arc::new(RwLock::new(0)),
            running: Arc::new(RwLock::new(false)),
            shutdown_tx: None,
        })
    }

    /// Set service to activate
    pub fn with_service(mut self, service: String) -> Self {
        self.config.service = service;
        self
    }

    /// Set payload
    pub fn with_payload(mut self, payload: serde_json::Value) -> Self {
        self.config.payload = Some(payload);
        self
    }

    /// Get next run time
    pub async fn next_run(&self) -> Option<DateTime<Utc>> {
        *self.next_run.read().await
    }

    /// Get last run time
    pub async fn last_run(&self) -> Option<DateTime<Utc>> {
        *self.last_run.read().await
    }

    /// Get run count
    pub async fn run_count(&self) -> u64 {
        *self.run_count.read().await
    }

    /// Calculate next run time
    pub fn calculate_next_run(&self, from: DateTime<Utc>) -> Option<DateTime<Utc>> {
        let spec = &self.config.spec;
        let tz = spec.timezone.as_ref()
            .and_then(|tz| tz.parse::<chrono_tz::Tz>().ok())
            .unwrap_or(chrono::Utc);

        if let Some(once) = spec.once {
            if once > from {
                return Some(once);
            }
            return None;
        }

        if let Some(interval) = spec.interval {
            let mut next = from + interval;
            if let Some(delay) = spec.random_delay {
                let delay_ms = delay.as_millis() as u64;
                let random_delay = Duration::from_millis(
                    rand::random::<u64>() % delay_ms
                );
                next += random_delay;
            }
            return Some(next);
        }

        if let Some(cron) = &spec.cron {
            // Would use cron library to calculate next
            return TimerSpecParser::next_cron(cron, from);
        }

        if let Some(calendar) = &spec.calendar {
            return TimerSpecParser::next_calendar(calendar, from);
        }

        None
    }

    /// Check if timer should run now
    pub async fn should_run(&self, now: DateTime<Utc>) -> bool {
        let next = *self.next_run.read().await;
        if let Some(next) = next {
            now >= next
        } else {
            false
        }
    }

    /// Mark timer as run
    pub async fn mark_run(&self, now: DateTime<Utc>) {
        *self.last_run.write().await = Some(now);
        *self.run_count.write().await += 1;
        *self.next_run.write().await = self.calculate_next_run(now);
    }

    /// Reset timer
    pub async fn reset(&self) {
        *self.next_run.write().await = self.calculate_next_run(Utc::now());
        *self.last_run.write().await = None;
        *self.run_count.write().await = 0;
    }
}

/// Timer event
#[derive(Debug, Clone)]
pub struct TimerEvent {
    /// Timer name
    pub timer: String,
    /// Service to activate
    pub service: String,
    /// Payload
    pub payload: Option<serde_json::Value>,
    /// Scheduled time
    pub scheduled: DateTime<Utc>,
    /// Actual time
    pub actual: DateTime<Utc>,
}

/// Timer trigger
#[derive(Debug, Clone)]
pub struct TimerTrigger {
    pub timer: String,
    pub service: String,
    pub payload: Option<serde_json::Value>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration as ChronoDuration;

    #[test]
    fn test_timer_spec() {
        let spec = TimerSpec::every(Duration::from_secs(60));
        assert_eq!(spec.interval, Some(Duration::from_secs(60)));

        let spec = TimerSpec::cron("0 * * * *".to_string());
        assert_eq!(spec.cron, Some("0 * * * *".to_string()));

        let spec = TimerSpec::at(Utc::now() + ChronoDuration::hours(1));
        assert!(spec.once.is_some());
    }

    #[test]
    fn test_timer_calculation() {
        let spec = TimerSpec::every(Duration::from_secs(60));
        let timer = Timer::new("test".to_string(), spec).unwrap();
        
        let now = Utc::now();
        let next = timer.calculate_next_run(now).unwrap();
        
        assert!(next > now);
        assert!((next - now).num_seconds() >= 60);
    }
}