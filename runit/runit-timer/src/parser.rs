//! Timer specification parser

use chrono::{DateTime, Utc, TimeZone, Duration as ChronoDuration};
use cron::Schedule;
use std::str::FromStr;
use runit_core::{Error, Result};

/// Parsed timer specification
#[derive(Debug, Clone)]
pub struct ParsedSpec {
    pub spec_type: SpecType,
    pub schedule: Option<Schedule>,
    pub interval: Option<std::time::Duration>,
    pub next_run: Option<DateTime<Utc>>,
}

/// Specification type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpecType {
    Cron,
    Interval,
    Calendar,
    Once,
}

/// Timer spec parser
pub struct TimerSpecParser;

impl TimerSpecParser {
    /// Parse a timer specification
    pub fn parse(spec: &crate::timer::TimerSpec) -> Result<ParsedSpec> {
        if let Some(cron) = &spec.cron {
            let schedule = Schedule::from_str(cron)
                .map_err(|e| Error::Other(format!("Invalid cron expression: {}", e)))?;
            let next = schedule.upcoming(Utc).next();
            return Ok(ParsedSpec {
                spec_type: SpecType::Cron,
                schedule: Some(schedule),
                interval: None,
                next_run: next,
            });
        }

        if let Some(interval) = spec.interval {
            return Ok(ParsedSpec {
                spec_type: SpecType::Interval,
                schedule: None,
                interval: Some(interval),
                next_run: None, // Calculated at runtime
            });
        }

        if let Some(calendar) = &spec.calendar {
            // systemd calendar events
            let next = Self::next_calendar(calendar, Utc::now());
            return Ok(ParsedSpec {
                spec_type: SpecType::Calendar,
                schedule: None,
                interval: None,
                next_run: next,
            });
        }

        if let Some(once) = spec.once {
            return Ok(ParsedSpec {
                spec_type: SpecType::Once,
                schedule: None,
                interval: None,
                next_run: Some(once),
            });
        }

        Err(Error::Other("No valid timer specification".to_string()))
    }

    /// Calculate next run for cron
    pub fn next_cron(cron: &str, from: DateTime<Utc>) -> Option<DateTime<Utc>> {
        Schedule::from_str(cron).ok()?
            .upcoming(Utc)
            .find(|t| *t > from)
    }

    /// Calculate next run for systemd calendar event
    pub fn next_calendar(calendar: &str, from: DateTime<Utc>) -> Option<DateTime<Utc>> {
        // Simplified calendar parsing
        // Full implementation would parse systemd calendar format
        parse_calendar_event(calendar, from)
    }
}

/// Parse systemd calendar event
fn parse_calendar_event(calendar: &str, from: DateTime<Utc>) -> Option<DateTime<Utc>> {
    // systemd calendar format: [DayOfWeek] Year-Month-Day Hour:Minute:Second
    // Examples:
    // "*-*-* *:*:00" - every minute
    // "Mon *-*-* 00:00:00" - every Monday at midnight
    // "*-*-1 00:00:00" - first day of month at midnight
    
    let parts: Vec<&str> = calendar.split_whitespace().collect();
    if parts.is_empty() {
        return None;
    }

    let mut day_of_week = None;
    let mut date_time = parts[0];
    
    if parts.len() > 1 && parts[0].len() <= 3 {
        day_of_week = Some(parts[0]);
        date_time = parts[1];
    }

    let dt_parts: Vec<&str> = date_time.split(' ').collect();
    if dt_parts.len() != 2 {
        return None;
    }

    let date_part = dt_parts[0];
    let time_part = dt_parts[1];

    // Parse date: Year-Month-Day
    let date_components: Vec<&str> = date_part.split('-').collect();
    if date_components.len() != 3 {
        return None;
    }

    let year = parse_component(date_components[0], from.year())?;
    let month = parse_component(date_components[1], from.month() as i32)?;
    let day = parse_component(date_components[2], from.day() as i32)?;

    // Parse time: Hour:Minute:Second
    let time_components: Vec<&str> = time_part.split(':').collect();
    if time_components.len() < 2 || time_components.len() > 3 {
        return None;
    }

    let hour = parse_component(time_components[0], from.hour() as i32)?;
    let minute = parse_component(time_components[1], from.minute() as i32)?;
    let second = if time_components.len() == 3 {
        parse_component(time_components[2], from.second() as i32)?
    } else {
        0
    };

    // Build candidate time
    let tz = from.timezone();
    let mut candidate = tz.with_ymd_and_hms(year, month as u32, day as u32, hour as u32, minute as u32, second as u32)
        .single()?;

    // Adjust for day of week
    if let Some(dow) = day_of_week {
        candidate = adjust_for_day_of_week(candidate, dow)?;
    }

    // If candidate is in the past, find next occurrence
    while candidate <= from {
        candidate = increment_calendar(candidate, date_part, time_part, day_of_week)?;
    }

    Some(candidate)
}

fn parse_component(s: &str, current: i32) -> Option<i32> {
    if s == "*" {
        Some(current)
    } else if let Some(range) = s.strip_suffix("..") {
        // Range like "1..5" - use current for simplicity
        Some(current)
    } else if s.contains('/') {
        // Step like "*/5" - use current
        Some(current)
    } else if s.contains(',') {
        // List like "1,2,3" - use current
        Some(current)
    } else {
        s.parse().ok()
    }
}

fn adjust_for_day_of_week(dt: DateTime<Utc>, dow: &str) -> Option<DateTime<Utc>> {
    let target_weekday = match dow.to_lowercase().as_str() {
        "mon" | "monday" => chrono::Weekday::Mon,
        "tue" | "tuesday" => chrono::Weekday::Tue,
        "wed" | "wednesday" => chrono::Weekday::Wed,
        "thu" | "thursday" => chrono::Weekday::Thu,
        "fri" | "friday" => chrono::Weekday::Fri,
        "sat" | "saturday" => chrono::Weekday::Sat,
        "sun" | "sunday" => chrono::Weekday::Sun,
        _ => return None,
    };

    let mut candidate = dt;
    while candidate.weekday() != target_weekday {
        candidate += ChronoDuration::days(1);
    }
    Some(candidate)
}

fn increment_calendar(
    dt: DateTime<Utc>,
    date_part: &str,
    time_part: &str,
    day_of_week: Option<&str>,
) -> Option<DateTime<Utc>> {
    // Simple increment - add one day for daily patterns
    // More sophisticated would depend on which components are wildcards
    let mut next = dt + ChronoDuration::days(1);
    
    // Reset time
    let time_components: Vec<&str> = time_part.split(':').collect();
    let hour = time_components[0].parse().unwrap_or(0);
    let minute = time_components[1].parse().unwrap_or(0);
    let second = time_components.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
    
    next = next.with_hour(hour)?.with_minute(minute)?.with_second(second)?;
    
    if let Some(dow) = day_of_week {
        next = adjust_for_day_of_week(next, dow)?;
    }
    
    Some(next)
}

/// Parse time duration string
pub fn parse_duration(s: &str) -> Result<std::time::Duration> {
    let s = s.trim();
    let mut duration = std::time::Duration::from_secs(0);
    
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
            "us" | "µs" => duration += std::time::Duration::from_micros(num),
            "ms" => duration += std::time::Duration::from_millis(num),
            "s" | "sec" | "secs" | "second" | "seconds" => duration += std::time::Duration::from_secs(num),
            "m" | "min" | "mins" | "minute" | "minutes" => duration += std::time::Duration::from_secs(num * 60),
            "h" | "hr" | "hrs" | "hour" | "hours" => duration += std::time::Duration::from_secs(num * 3600),
            "d" | "day" | "days" => duration += std::time::Duration::from_secs(num * 86400),
            "w" | "wk" | "wks" | "week" | "weeks" => duration += std::time::Duration::from_secs(num * 604800),
            _ => return Err(Error::Other(format!("Unknown time unit: {}", unit))),
        }
    }

    Ok(duration)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timer::TimerSpec;

    #[test]
    fn test_parse_cron() {
        let spec = TimerSpec::cron("0 * * * *".to_string());
        let parsed = TimerSpecParser::parse(&spec).unwrap();
        assert_eq!(parsed.spec_type, crate::parser::SpecType::Cron);
        assert!(parsed.schedule.is_some());
    }

    #[test]
    fn test_parse_interval() {
        let spec = TimerSpec::every(std::time::Duration::from_secs(60));
        let parsed = TimerSpecParser::parse(&spec).unwrap();
        assert_eq!(parsed.spec_type, crate::parser::SpecType::Interval);
        assert_eq!(parsed.interval, Some(std::time::Duration::from_secs(60)));
    }

    #[test]
    fn test_parse_duration() {
        assert_eq!(parse_duration("1h").unwrap(), std::time::Duration::from_secs(3600));
        assert_eq!(parse_duration("30m").unwrap(), std::time::Duration::from_secs(1800));
        assert_eq!(parse_duration("1h 30m").unwrap(), std::time::Duration::from_secs(5400));
        assert_eq!(parse_duration("100ms").unwrap(), std::time::Duration::from_millis(100));
    }

    #[test]
    fn test_calendar_parsing() {
        let calendar = "*-*-* *:*:00";
        let from = Utc::now();
        let next = parse_calendar_event(calendar, from);
        assert!(next.is_some());
        assert!(next.unwrap() > from);
    }
}