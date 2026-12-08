//! Timer scheduler

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, RwLock};
use tokio::time::interval;
use chrono::{DateTime, Utc};
use tracing::{debug, error, info, warn};
use runit_core::{Error, Result, ControlCommand};
use crate::timer::{Timer, TimerEvent, TimerTrigger};

/// Scheduler configuration
#[derive(Debug, Clone)]
pub struct SchedulerConfig {
    /// Timer directory
    pub timer_dir: PathBuf,
    /// Check interval
    pub check_interval: Duration,
    /// Max concurrent timers
    pub max_concurrent: usize,
    /// Timezone
    pub timezone: String,
}

impl Default for SchedulerConfig {
    fn default() -> Self {
        Self {
            timer_dir: PathBuf::from("/run/runit/timers"),
            check_interval: Duration::from_secs(1),
            max_concurrent: 100,
            timezone: "UTC".to_string(),
        }
    }
}

/// Timer scheduler
pub struct TimerScheduler {
    config: SchedulerConfig,
    timers: Arc<RwLock<HashMap<String, Arc<Timer>>>>,
    event_tx: mpsc::Sender<TimerEvent>,
    trigger_tx: mpsc::Sender<TimerTrigger>,
    running: Arc<RwLock<bool>>,
    shutdown_tx: Option<mpsc::Sender<()>>,
}

impl TimerScheduler {
    /// Create a new timer scheduler
    pub fn new(timer_dir: PathBuf) -> Result<Self> {
        let config = SchedulerConfig {
            timer_dir,
            ..Default::default()
        };
        let (event_tx, _) = mpsc::channel(1000);
        let (trigger_tx, _) = mpsc::channel(1000);
        
        Ok(Self {
            config,
            timers: Arc::new(RwLock::new(HashMap::new())),
            event_tx,
            trigger_tx,
            running: Arc::new(RwLock::new(false)),
            shutdown_tx: None,
        })
    }

    /// Get event receiver
    pub fn events(&self) -> mpsc::Receiver<TimerEvent> {
        self.event_tx.subscribe()
    }

    /// Get trigger receiver
    pub fn triggers(&self) -> mpsc::Receiver<TimerTrigger> {
        self.trigger_tx.subscribe()
    }

    /// Add a timer
    pub async fn add_timer(&self, name: String, timer: Timer) -> Result<()> {
        let mut timers = self.timers.write().await;
        if timers.contains_key(&name) {
            return Err(Error::Other(format!("Timer {} already exists", name)));
        }
        timers.insert(name, Arc::new(timer));
        Ok(())
    }

    /// Remove a timer
    pub async fn remove_timer(&self, name: &str) -> Result<()> {
        let mut timers = self.timers.write().await;
        timers.remove(name);
        Ok(())
    }

    /// Get a timer
    pub async fn get_timer(&self, name: &str) -> Option<Arc<Timer>> {
        self.timers.read().await.get(name).cloned()
    }

    /// List all timers
    pub async fn list_timers(&self) -> Vec<String> {
        self.timers.read().await.keys().cloned().collect()
    }

    /// Start the scheduler
    pub async fn start(&self) -> Result<()> {
        let mut running = self.running.write().await;
        if *running {
            return Ok(());
        }
        *running = true;

        let (shutdown_tx, mut shutdown_rx) = mpsc::channel(1);
        self.shutdown_tx = Some(shutdown_tx);

        let timers = self.timers.clone();
        let event_tx = self.event_tx.clone();
        let trigger_tx = self.trigger_tx.clone();
        let running = self.running.clone();
        let config = self.config.clone();

        tokio::spawn(async move {
            info!("Timer scheduler started");
            
            let mut check_interval = interval(config.check_interval);
            
            loop {
                tokio::select! {
                    _ = check_interval.tick() => {
                        if !*running.read().await {
                            break;
                        }
                        Self::check_timers(&timers, &event_tx, &trigger_tx).await;
                    }
                    _ = shutdown_rx.recv() => {
                        break;
                    }
                }
            }
            
            info!("Timer scheduler stopped");
        });

        Ok(())
    }

    /// Stop the scheduler
    pub async fn stop(&self) -> Result<()> {
        if let Some(tx) = &self.shutdown_tx {
            let _ = tx.send(()).await;
        }
        
        let mut running = self.running.write().await;
        *running = false;
        Ok(())
    }

    /// Check all timers
    async fn check_timers(
        timers: &Arc<RwLock<HashMap<String, Arc<Timer>>>>,
        event_tx: &mpsc::Sender<TimerEvent>,
        trigger_tx: &mpsc::Sender<TimerTrigger>,
    ) {
        let now = Utc::now();
        let timers = timers.read().await;

        for (name, timer) in timers.iter() {
            if timer.should_run(now).await {
                debug!("Timer {} triggered", name);
                
                // Mark as run
                timer.mark_run(now).await;

                // Send event
                let event = TimerEvent {
                    timer: name.clone(),
                    service: timer.config.service.clone(),
                    payload: timer.config.payload.clone(),
                    scheduled: *timer.next_run.read().await.unwrap_or(now),
                    actual: now,
                };
                let _ = event_tx.send(event).await;

                // Send trigger
                let trigger = TimerTrigger {
                    timer: name.clone(),
                    service: timer.config.service.clone(),
                    payload: timer.config.payload.clone(),
                };
                let _ = trigger_tx.send(trigger).await;
            }
        }
    }

    /// Trigger a timer manually
    pub async fn trigger(&self, name: &str) -> Result<()> {
        let timers = self.timers.read().await;
        if let Some(timer) = timers.get(name) {
            let now = Utc::now();
            timer.mark_run(now).await;

            let event = TimerEvent {
                timer: name.to_string(),
                service: timer.config.service.clone(),
                payload: timer.config.payload.clone(),
                scheduled: now,
                actual: now,
            };
            let _ = self.event_tx.send(event).await;

            let trigger = TimerTrigger {
                timer: name.to_string(),
                service: timer.config.service.clone(),
                payload: timer.config.payload.clone(),
            };
            let _ = self.trigger_tx.send(trigger).await;

            Ok(())
        } else {
            Err(Error::ServiceNotFound(name.to_string()))
        }
    }

    /// Enable/disable a timer
    pub async fn set_enabled(&self, name: &str, enabled: bool) -> Result<()> {
        let timers = self.timers.read().await;
        if let Some(timer) = timers.get(name) {
            // In a real implementation, we'd have an enabled flag
            // For now, we just recalculate next run
            if enabled {
                timer.reset().await;
            }
            Ok(())
        } else {
            Err(Error::ServiceNotFound(name.to_string()))
        }
    }
}

/// systemd-compatible timer parser
pub mod systemd {
    use super::*;
    use crate::timer::TimerSpec;

    /// Parse systemd timer specification
    pub fn parse_timer_spec(content: &str) -> Result<TimerSpec> {
        let mut spec = TimerSpec::default();
        
        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }

            if let Some(eq_pos) = line.find('=') {
                let key = &line[..eq_pos].trim();
                let value = &line[eq_pos+1..].trim();

                match key {
                    "OnCalendar" => {
                        spec.calendar = Some(value.to_string());
                    }
                    "OnActiveSec" | "OnBootSec" | "OnStartupSec" | "OnUnitActiveSec" | "OnUnitInactiveSec" => {
                        spec.interval = Some(parse_duration(value)?);
                    }
                    "AccuracySec" => {
                        // Random delay
                        spec.random_delay = Some(parse_duration(value)?);
                    }
                    "Persistent" => {
                        spec.persistent = value.parse().unwrap_or(false);
                    }
                    "Timezone" => {
                        spec.timezone = Some(value.to_string());
                    }
                    _ => {}
                }
            }
        }

        Ok(spec)
    }

    fn parse_duration(s: &str) -> Result<Duration> {
        let s = s.trim();
        let mut duration = Duration::from_secs(0);
        
        // Parse time span (e.g., "1h 30m", "5min", "10s")
        let mut remaining = s;
        while !remaining.is_empty() {
            remaining = remaining.trim_start();
            let end = remaining.find(|c: char| !c.is_ascii_digit()).unwrap_or(remaining.len());
            let num_str = &remaining[..end];
            let num: u64 = num_str.parse().map_err(|_| Error::Other("Invalid number".to_string()))?;
            
            remaining = &remaining[end..];
            remaining = remaining.trim_start();
            
            let unit_end = remaining.find(|c: char| c.is_ascii_digit() || c.is_whitespace()).unwrap_or(remaining.len());
            let unit = &remaining[..unit_end];
            remaining = &remaining[unit_end..];

            match unit.to_lowercase().as_str() {
                "us" | "µs" => duration += Duration::from_micros(num),
                "ms" => duration += Duration::from_millis(num),
                "s" | "sec" | "secs" | "second" | "seconds" => duration += Duration::from_secs(num),
                "m" | "min" | "mins" | "minute" | "minutes" => duration += Duration::from_secs(num * 60),
                "h" | "hr" | "hrs" | "hour" | "hours" => duration += Duration::from_secs(num * 3600),
                "d" | "day" | "days" => duration += Duration::from_secs(num * 86400),
                "w" | "wk" | "wks" | "week" | "weeks" => duration += Duration::from_secs(num * 604800),
                _ => return Err(Error::Other(format!("Unknown time unit: {}", unit))),
            }
        }

        Ok(duration)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_timer_scheduler() {
        let dir = tempdir().unwrap();
        let scheduler = TimerScheduler::new(dir.path().to_path_buf()).unwrap();
        
        let timer = Timer::new("test".to_string(), TimerSpec::every(Duration::from_secs(1))).unwrap();
        scheduler.add_timer("test".to_string(), timer).await.unwrap();
        
        scheduler.start().await.unwrap();
        
        tokio::time::sleep(Duration::from_millis(1500)).await;
        
        scheduler.stop().await.unwrap();
    }

    #[test]
    fn test_systemd_parser() {
        let content = r#"
[Timer]
OnCalendar=*-*-* *:*:00
Persistent=true
AccuracySec=1s
"#;

        let spec = systemd::parse_timer_spec(content).unwrap();
        assert_eq!(spec.calendar, Some("*-*-* *:*:00".to_string()));
        assert!(spec.persistent);
        assert_eq!(spec.random_delay, Some(Duration::from_secs(1)));
    }
}