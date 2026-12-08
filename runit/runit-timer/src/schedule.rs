//! Schedule parsing

use crate::{Schedule, CronScheduleWrapper, IntervalSchedule};
use runit_core::{Error, Result};
use cron::Schedule as CronSchedule;
use std::str::FromStr;
use std::time::Duration;
use chrono::{DateTime, Utc, TimeZone};

/// Schedule parser
pub struct ScheduleParser;

impl ScheduleParser {
    /// Parse schedule from string
    pub fn parse(s: &str) -> Result<Schedule> {
        let s = s.trim();
        
        // Check for cron expression
        if s.contains(' ') && s.split_whitespace().count() >= 5 {
            return Ok(Schedule::Cron(CronScheduleWrapper::new(s)?));
        }
        
        // Check for interval
        if let Some(interval) = Self::parse_interval(s) {
            return Ok(Schedule::Interval(interval));
        }
        
        // Check for oneshot timestamp
        if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
            return Ok(Schedule::Oneshot(dt.with_timezone(&Utc)));
        }
        
        Err(Error::Config(runit_core::error::ConfigError::ValidationFailed(
            format!("Invalid schedule format: {}", s)
        )))
    }

    fn parse_interval(s: &str) -> Option<IntervalSchedule> {
        let s = s.trim().to_lowercase();
        
        if s.ends_with('s') && !s.ends_with("ms") && !s.ends_with("us") {
            let num: u64 = s.trim_end_matches('s').parse().ok()?;
            return Some(IntervalSchedule::seconds(num));
        }
        
        if s.ends_with("ms") {
            let num: u64 = s.trim_end_matches("ms").parse().ok()?;
            return Some(IntervalSchedule::new(Duration::from_millis(num)));
        }
        
        if s.ends_with("us") {
            let num: u64 = s.trim_end_matches("us").parse().ok()?;
            return Some(IntervalSchedule::new(Duration::from_micros(num)));
        }
        
        if s.ends_with('m') {
            let num: u64 = s.trim_end_matches('m').parse().ok()?;
            return Some(IntervalSchedule::minutes(num));
        }
        
        if s.ends_with('h') {
            let num: u64 = s.trim_end_matches('h').parse().ok()?;
            return Some(IntervalSchedule::hours(num));
        }
        
        if s.ends_with('d') {
            let num: u64 = s.trim_end_matches('d').parse().ok()?;
            return Some(IntervalSchedule::days(num));
        }
        
        None
    }
}