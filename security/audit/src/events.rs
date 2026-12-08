//! Audit Event Processing
//!
//! Provides event parsing, enrichment, correlation, and structured output
//! for audit events from various sources.

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use alloc::format;
use alloc::collections::BTreeMap;
use alloc::collections::VecDeque;
use serde::{Serialize, Deserialize};

use super::{AuditRecord, AuditEventType, AuditResult};
use super::rules::Condition;

/// Event processor
pub struct EventProcessor {
    enrichers: Vec<Box<dyn EventEnricher>>,
    correlator: Option<EventCorrelator>,
    buffer: VecDeque<EnrichedEvent>,
    max_buffer_size: usize,
}

/// Trait for event enrichment
pub trait EventEnricher: Send + Sync {
    fn enrich(&self, event: &mut EnrichedEvent);
    fn name(&self) -> &str;
}

/// Enriched audit event
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnrichedEvent {
    /// Original audit record
    pub base: AuditRecord,
    /// Enriched fields
    pub enriched: BTreeMap<String, String>,
    /// Tags for categorization
    pub tags: Vec<String>,
    /// Severity level
    pub severity: EventSeverity,
    /// Correlation ID
    pub correlation_id: Option<String>,
    /// Processing timestamp
    pub processed_at: u64,
}

/// Event severity levels (syslog-style)
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum EventSeverity {
    Debug = 0,
    Info = 1,
    Notice = 2,
    Warning = 3,
    Error = 4,
    Critical = 5,
    Alert = 6,
    Emergency = 7,
}

impl Default for EventSeverity {
    fn default() -> Self {
        Self::Info
    }
}

impl EnrichedEvent {
    /// Create from base record
    pub fn new(base: AuditRecord) -> Self {
        Self {
            base,
            enriched: BTreeMap::new(),
            tags: Vec::new(),
            severity: EventSeverity::Info,
            correlation_id: None,
            processed_at: 0,
        }
    }

    /// Add enriched field
    pub fn with_field(mut self, key: &str, value: &str) -> Self {
        self.enriched.insert(key.to_string(), value.to_string());
        self
    }

    /// Add tag
    pub fn with_tag(mut self, tag: &str) -> Self {
        self.tags.push(tag.to_string());
        self
    }

    /// Set severity
    pub fn with_severity(mut self, severity: EventSeverity) -> Self {
        self.severity = severity;
        self
    }

    /// Set correlation ID
    pub fn with_correlation_id(mut self, id: &str) -> Self {
        self.correlation_id = Some(id.to_string());
        self
    }

    /// Get field with fallback
    pub fn get(&self, key: &str) -> Option<&String> {
        self.enriched.get(key).or_else(|| self.base.fields.get(key))
    }

    /// Convert to structured log entry
    pub fn to_log_entry(&self) -> LogEntry {
        LogEntry {
            timestamp: self.base.timestamp,
            severity: self.severity,
            event_type: self.base.event_type,
            message: self.format_message(),
            fields: self.enriched.clone(),
            tags: self.tags.clone(),
            correlation_id: self.correlation_id.clone(),
        }
    }

    fn format_message(&self) -> String {
        format!(
            "{} pid={} uid={} comm={} exe={} result={:?}",
            self.base.event_type as u16,
            self.base.pid,
            self.base.uid,
            self.base.comm,
            self.base.exe,
            self.base.result
        )
    }
}

/// Structured log entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEntry {
    pub timestamp: u64,
    pub severity: EventSeverity,
    pub event_type: AuditEventType,
    pub message: String,
    pub fields: BTreeMap<String, String>,
    pub tags: Vec<String>,
    pub correlation_id: Option<String>,
}

impl EventProcessor {
    /// Create new event processor
    pub fn new() -> Self {
        Self {
            enrichers: Vec::new(),
            correlator: None,
            buffer: VecDeque::new(),
            max_buffer_size: 10000,
        }
    }

    /// Add enricher
    pub fn add_enricher<E: EventEnricher + 'static>(&mut self, enricher: E) {
        self.enrichers.push(Box::new(enricher));
    }

    /// Set correlator
    pub fn set_correlator(&mut self, correlator: EventCorrelator) {
        self.correlator = Some(correlator);
    }

    /// Process an event
    pub fn process(&mut self, event: AuditRecord) -> EnrichedEvent {
        let mut enriched = EnrichedEvent::new(event);
        enriched.processed_at = current_timestamp();

        // Apply enrichers
        for enricher in &self.enrichers {
            enricher.enrich(&mut enriched);
        }

        // Apply correlation
        if let Some(correlator) = &mut self.correlator {
            correlator.correlate(&mut enriched);
        }

        // Determine severity
        enriched.severity = determine_severity(&enriched);

        // Add to buffer
        if self.buffer.len() >= self.max_buffer_size {
            self.buffer.pop_front();
        }
        self.buffer.push_back(enriched.clone());

        enriched
    }

    /// Get buffered events
    pub fn get_buffer(&self) -> &VecDeque<EnrichedEvent> {
        &self.buffer
    }

    /// Clear buffer
    pub fn clear_buffer(&mut self) {
        self.buffer.clear();
    }
}

/// Default enrichers
pub mod enrichers {
    use super::*;

    /// Hostname enricher
    #[cfg(feature = "hostname")]
    pub struct HostnameEnricher {
        hostname: String,
    }

    #[cfg(feature = "hostname")]
    impl HostnameEnricher {
        pub fn new() -> Self {
            let hostname = hostname::get()
                .map(|h| h.to_string_lossy().to_string())
                .unwrap_or_else(|_| "unknown".to_string());
            Self { hostname }
        }
    }

    #[cfg(feature = "hostname")]
    impl EventEnricher for HostnameEnricher {
        fn enrich(&self, event: &mut EnrichedEvent) {
            event.enriched.insert("hostname".to_string(), self.hostname.clone());
            if event.base.hostname.is_none() {
                event.base.hostname = Some(self.hostname.clone());
            }
        }

        fn name(&self) -> &str {
            "hostname"
        }
    }

    /// Fallback hostname enricher when hostname feature is not enabled
    #[cfg(not(feature = "hostname"))]
    pub struct HostnameEnricher;

    #[cfg(not(feature = "hostname"))]
    impl HostnameEnricher {
        pub fn new() -> Self {
            Self
        }
    }

    #[cfg(not(feature = "hostname"))]
    impl EventEnricher for HostnameEnricher {
        fn enrich(&self, event: &mut EnrichedEvent) {
            // No-op when hostname feature is disabled
        }

        fn name(&self) -> &str {
            "hostname"
        }
    }

    /// User/group name enricher
    pub struct UserEnricher {
        users: BTreeMap<u32, String>,
        groups: BTreeMap<u32, String>,
    }

    impl UserEnricher {
        pub fn new() -> Self {
            Self {
                users: BTreeMap::new(),
                groups: BTreeMap::new(),
            }
        }

        pub fn with_user(mut self, uid: u32, name: &str) -> Self {
            self.users.insert(uid, name.to_string());
            self
        }

        pub fn with_group(mut self, gid: u32, name: &str) -> Self {
            self.groups.insert(gid, name.to_string());
            self
        }
    }

    impl EventEnricher for UserEnricher {
        fn enrich(&self, event: &mut EnrichedEvent) {
            if let Some(name) = self.users.get(&event.base.uid) {
                event.enriched.insert("username".to_string(), name.clone());
            }
            if let Some(name) = self.groups.get(&event.base.gid) {
                event.enriched.insert("groupname".to_string(), name.clone());
            }
        }

        fn name(&self) -> &str {
            "user"
        }
    }

    /// Process info enricher
    pub struct ProcessEnricher;

    impl ProcessEnricher {
        pub fn new() -> Self {
            Self
        }
    }

    impl EventEnricher for ProcessEnricher {
        fn enrich(&self, event: &mut EnrichedEvent) {
            // Add process tree info
            event.enriched.insert("ppid".to_string(), event.base.ppid.to_string());
            event.enriched.insert("sessionid".to_string(), event.base.sessionid.to_string());
            event.enriched.insert("loginuid".to_string(), event.base.loginuid.to_string());
            
            // Add capability info if available
            if !event.base.fields.contains_key("cap_effective") {
                // Would query /proc/PID/status for capabilities
            }
        }

        fn name(&self) -> &str {
            "process"
        }
    }

    /// Network enricher
    pub struct NetworkEnricher;

    impl NetworkEnricher {
        pub fn new() -> Self {
            Self
        }
    }

    impl EventEnricher for NetworkEnricher {
        fn enrich(&self, event: &mut EnrichedEvent) {
            // Enrich network events with connection info
            if matches!(event.base.event_type, 
                AuditEventType::NetworkConnect | 
                AuditEventType::NetworkBind | 
                AuditEventType::NetworkAccept |
                AuditEventType::NetworkListen
            ) {
                if let Some(saddr) = event.base.fields.get("saddr") {
                    event.enriched.insert("source_addr".to_string(), saddr.clone());
                }
                if let Some(daddr) = event.base.fields.get("daddr") {
                    event.enriched.insert("dest_addr".to_string(), daddr.clone());
                }
                if let Some(sport) = event.base.fields.get("sport") {
                    event.enriched.insert("source_port".to_string(), sport.clone());
                }
                if let Some(dport) = event.base.fields.get("dport") {
                    event.enriched.insert("dest_port".to_string(), dport.clone());
                }
            }
        }

        fn name(&self) -> &str {
            "network"
        }
    }

    /// File enricher
    pub struct FileEnricher;

    impl FileEnricher {
        pub fn new() -> Self {
            Self
        }
    }

    impl EventEnricher for FileEnricher {
        fn enrich(&self, event: &mut EnrichedEvent) {
            // Enrich file events
            if let Some(path) = event.base.fields.get("path") {
                event.enriched.insert("file_path".to_string(), path.clone());
                
                // Determine file type from path
                if path.starts_with("/etc/") {
                    event.tags.push("config".to_string());
                } else if path.starts_with("/bin/") || path.starts_with("/usr/bin/") {
                    event.tags.push("binary".to_string());
                } else if path.starts_with("/lib/") || path.starts_with("/usr/lib/") {
                    event.tags.push("library".to_string());
                } else if path.starts_with("/var/log/") {
                    event.tags.push("log".to_string());
                } else if path.starts_with("/tmp/") || path.starts_with("/var/tmp/") {
                    event.tags.push("temp".to_string());
                    event.severity = EventSeverity::Warning;
                }
            }
        }

        fn name(&self) -> &str {
            "file"
        }
    }

    /// MAC enricher
    pub struct MacEnricher;

    impl MacEnricher {
        pub fn new() -> Self {
            Self
        }
    }

    impl EventEnricher for MacEnricher {
        fn enrich(&self, event: &mut EnrichedEvent) {
            if let Some(ctx) = event.base.fields.get("selinux_context") {
                event.enriched.insert("selinux_context".to_string(), ctx.clone());
                event.tags.push("selinux".to_string());
            }
            if let Some(profile) = event.base.fields.get("apparmor_profile") {
                event.enriched.insert("apparmor_profile".to_string(), profile.clone());
                event.tags.push("apparmor".to_string());
            }
        }

        fn name(&self) -> &str {
            "mac"
        }
    }

    /// Tag-based enricher
    pub struct TagEnricher {
        rules: Vec<TagRule>,
    }

    impl TagEnricher {
        pub fn new() -> Self {
            Self { rules: Vec::new() }
        }

        pub fn with_rule(mut self, rule: TagRule) -> Self {
            self.rules.push(rule);
            self
        }
    }

    impl EventEnricher for TagEnricher {
        fn enrich(&self, event: &mut EnrichedEvent) {
            for rule in &self.rules {
                if rule.matches(event) {
                    event.tags.extend(rule.tags.clone());
                    if rule.severity > event.severity {
                        event.severity = rule.severity;
                    }
                }
            }
        }

        fn name(&self) -> &str {
            "tags"
        }
    }

    /// Tag rule
    #[derive(Debug, Clone)]
    pub struct TagRule {
        pub condition: Condition,
        pub tags: Vec<String>,
        pub severity: EventSeverity,
    }

    impl TagRule {
        pub fn new(condition: Condition, tags: Vec<String>, severity: EventSeverity) -> Self {
            Self { condition, tags, severity }
        }
        
        pub fn matches(&self, event: &super::EnrichedEvent) -> bool {
            self.condition.matches(&event.base)
        }
    }
}

/// Event correlator for detecting patterns
pub struct EventCorrelator {
    windows: BTreeMap<String, CorrelationWindow>,
    rules: Vec<CorrelationRule>,
}

/// Correlation window
#[derive(Debug, Clone)]
struct CorrelationWindow {
    events: VecDeque<EnrichedEvent>,
    max_size: usize,
    time_window: u64,  // seconds
}

/// Correlation rule
#[derive(Debug, Clone)]
pub struct CorrelationRule {
    pub name: String,
    pub condition: CorrelationCondition,
    pub action: CorrelationAction,
    pub window_seconds: u64,
    pub threshold: usize,
}

/// Correlation condition
#[derive(Debug, Clone)]
pub enum CorrelationCondition {
    /// Count of events matching condition
    Count(Condition),
    /// Sequence of events
    Sequence(Vec<Condition>),
    /// Rate of events
    Rate(Condition, f64),  // events per second
}

/// Correlation action
#[derive(Debug, Clone)]
pub enum CorrelationAction {
    /// Tag correlated events
    Tag(String),
    /// Increase severity
    Severity(EventSeverity),
    /// Generate alert
    Alert(String),
    /// Custom action
    Custom(String),
}

impl EventCorrelator {
    pub fn new() -> Self {
        Self {
            windows: BTreeMap::new(),
            rules: Vec::new(),
        }
    }

    pub fn add_rule(&mut self, rule: CorrelationRule) {
        self.rules.push(rule);
    }

    pub fn correlate(&mut self, event: &mut EnrichedEvent) {
        let now = current_timestamp();
        
        // Clean old windows
        self.windows.retain(|_, w| {
            if let Some(last) = w.events.back() {
                now - last.processed_at < w.time_window
            } else {
                false
            }
        });

        // Check rules
        for rule in &self.rules {
            let window = self.windows.entry(rule.name.clone()).or_insert_with(|| {
                CorrelationWindow {
                    events: VecDeque::new(),
                    max_size: rule.threshold * 2,
                    time_window: rule.window_seconds,
                }
            });

            // Add event to window if it matches
            match &rule.condition {
                CorrelationCondition::Count(cond) => {
                    if cond.matches(&event.base) {
                        window.events.push_back(event.clone());
                        
                        // Clean old events
                        while let Some(front) = window.events.front() {
                            if now - front.processed_at > window.time_window {
                                window.events.pop_front();
                            } else {
                                break;
                            }
                        }

                        // Check threshold
                        if window.events.len() >= rule.threshold {
                            self.apply_action(event, &rule.action);
                        }
                    }
                }
                CorrelationCondition::Sequence(conds) => {
                    // Simplified sequence matching
                    if conds.iter().any(|c| c.matches(&event.base)) {
                        window.events.push_back(event.clone());
                    }
                }
                CorrelationCondition::Rate(cond, rate) => {
                    if cond.matches(&event.base) {
                        window.events.push_back(event.clone());
                        
                        let count = window.events.len() as f64;
                        let elapsed = if let Some(first) = window.events.front() {
                            now - first.processed_at
                        } else { 1 };
                        
                        let current_rate = count / elapsed.max(1) as f64;
                        if current_rate > *rate {
                            self.apply_action(event, &rule.action);
                        }
                    }
                }
            }
        }
    }

    fn apply_action(&self, event: &mut EnrichedEvent, action: &CorrelationAction) {
        match action {
            CorrelationAction::Tag(tag) => event.tags.push(tag.clone()),
            CorrelationAction::Severity(sev) => {
                if *sev > event.severity {
                    event.severity = *sev;
                }
            }
            CorrelationAction::Alert(msg) => {
                event.tags.push("alert".to_string());
                event.enriched.insert("alert_message".to_string(), msg.clone());
                event.severity = EventSeverity::Critical;
            }
            CorrelationAction::Custom(_) => {}
        }
    }
}

/// Determine event severity based on content
fn determine_severity(event: &EnrichedEvent) -> EventSeverity {
    // Check result
    if event.base.result == AuditResult::Failure || 
       matches!(event.base.result, AuditResult::Error(_)) {
        return EventSeverity::Warning;
    }

    // Check event type
    match event.base.event_type {
        AuditEventType::UserAuth => EventSeverity::Notice,
        AuditEventType::ProcessSetuid => EventSeverity::Warning,
        AuditEventType::ProcessCapChange => EventSeverity::Warning,
        AuditEventType::MacPolicyChange => EventSeverity::Error,
        AuditEventType::AuditLost => EventSeverity::Critical,
        AuditEventType::UserLogin => EventSeverity::Info,
        AuditEventType::UserLogout => EventSeverity::Info,
        _ => EventSeverity::Info,
    }
}

/// Current timestamp
fn current_timestamp() -> u64 {
    #[cfg(feature = "std")]
    {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    }
    #[cfg(not(feature = "std"))]
    {
        0
    }
}

/// Event formatter for different outputs
pub mod formatters {
    use super::*;

    /// JSON formatter
    pub struct JsonFormatter;

    impl JsonFormatter {
        pub fn format(&self, event: &EnrichedEvent) -> String {
            serde_json::to_string(&event.to_log_entry()).unwrap_or_default()
        }
    }

    /// CEF (Common Event Format) formatter
    pub struct CefFormatter;

    impl CefFormatter {
        pub fn format(&self, event: &EnrichedEvent) -> String {
            let entry = event.to_log_entry();
            format!(
                "CEF:0|RUSTOS|Audit|1.0|{}|{}|{}|{}",
                entry.event_type as u16,
                entry.message,
                entry.severity as u8,
                entry.fields.iter()
                    .map(|(k, v)| format!("{}={}", k, v))
                    .collect::<Vec<_>>()
                    .join(" ")
            )
        }
    }

    /// Syslog formatter
    pub struct SyslogFormatter;

    impl SyslogFormatter {
        pub fn format(&self, event: &EnrichedEvent) -> String {
            let entry = event.to_log_entry();
            format!(
                "<{}>{} RUSTOS-AUDIT: {} {}",
                (entry.severity as u8) + 16,  // facility 16 (local0)
                entry.timestamp,
                entry.event_type as u16,
                entry.message
            )
        }
    }

    /// Key-value formatter
    pub struct KeyValueFormatter;

    impl KeyValueFormatter {
        pub fn format(&self, event: &EnrichedEvent) -> String {
            let entry = event.to_log_entry();
            let mut parts = Vec::new();
            parts.push(format!("timestamp={}", entry.timestamp));
            parts.push(format!("severity={:?}", entry.severity));
            parts.push(format!("event_type={}", entry.event_type as u16));
            parts.push(format!("message={}", entry.message));
            for (k, v) in &entry.fields {
                parts.push(format!("{}={}", k, v));
            }
            if let Some(cid) = &entry.correlation_id {
                parts.push(format!("correlation_id={}", cid));
            }
            parts.join(" ")
        }
    }
}

/// Event sink trait
pub trait EventSink: Send + Sync {
    fn send(&mut self, event: &EnrichedEvent) -> Result<(), String>;
    fn name(&self) -> &str;
}

/// Stdout sink
pub struct StdoutSink {
    formatter: Box<dyn EventFormatter>,
}

/// Event formatter trait
pub trait EventFormatter: Send + Sync {
    fn format(&self, event: &EnrichedEvent) -> String;
}

impl StdoutSink {
    pub fn new(formatter: Box<dyn EventFormatter>) -> Self {
        Self { formatter }
    }
}

impl EventSink for StdoutSink {
    fn send(&mut self, event: &EnrichedEvent) -> Result<(), String> {
        println!("{}", self.formatter.format(event));
        Ok(())
    }

    fn name(&self) -> &str {
        "stdout"
    }
}

/// File sink
#[cfg(feature = "std")]
pub struct FileSink {
    file: std::fs::File,
    formatter: Box<dyn EventFormatter>,
}

#[cfg(feature = "std")]
impl FileSink {
    pub fn new(path: &str, formatter: Box<dyn EventFormatter>) -> Result<Self, std::io::Error> {
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)?;
        Ok(Self { file, formatter })
    }
}

#[cfg(feature = "std")]
impl EventSink for FileSink {
    fn send(&mut self, event: &EnrichedEvent) -> Result<(), String> {
        use std::io::Write;
        let line = self.formatter.format(event) + "\n";
        self.file.write_all(line.as_bytes())
            .map_err(|e| e.to_string())?;
        self.file.flush()
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn name(&self) -> &str {
        "file"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_enriched_event() {
        let base = super::AuditRecord {
            event_type: AuditEventType::UserLogin,
            timestamp: 1234567890,
            hostname: None,
            pid: 1234,
            ppid: 1,
            uid: 1000,
            euid: 1000,
            suid: 1000,
            fsuid: 1000,
            gid: 1000,
            egid: 1000,
            sgid: 1000,
            fsgid: 1000,
            loginuid: 1000,
            sessionid: 1,
            comm: "sshd".to_string(),
            exe: "/usr/sbin/sshd".to_string(),
            args: Vec::new(),
            env: Vec::new(),
            cwd: "/".to_string(),
            terminal: None,
            tty: None,
            result: AuditResult::Success,
            syscall: None,
            exit_code: None,
            fields: BTreeMap::new(),
        };

        let enriched = EnrichedEvent::new(base)
            .with_field("custom", "value")
            .with_tag("test")
            .with_severity(EventSeverity::Warning);

        assert_eq!(enriched.tags.len(), 1);
        assert_eq!(enriched.severity, EventSeverity::Warning);
        assert_eq!(enriched.get("custom"), Some(&"value".to_string()));
    }

    #[test]
    fn test_log_entry() {
        let base = super::AuditRecord {
            event_type: AuditEventType::UserLogin,
            timestamp: 1234567890,
            hostname: None,
            pid: 1234,
            ppid: 1,
            uid: 1000,
            euid: 1000,
            suid: 1000,
            fsuid: 1000,
            gid: 1000,
            egid: 1000,
            sgid: 1000,
            fsgid: 1000,
            loginuid: 1000,
            sessionid: 1,
            comm: "sshd".to_string(),
            exe: "/usr/sbin/sshd".to_string(),
            args: Vec::new(),
            env: Vec::new(),
            cwd: "/".to_string(),
            terminal: None,
            tty: None,
            result: AuditResult::Success,
            syscall: None,
            exit_code: None,
            fields: BTreeMap::new(),
        };

        let enriched = EnrichedEvent::new(base);
        let entry = enriched.to_log_entry();
        
        assert_eq!(entry.event_type, AuditEventType::UserLogin);
        assert!(entry.message.contains("sshd"));
    }

    #[test]
    fn test_formatters() {
        let base = super::AuditRecord {
            event_type: AuditEventType::UserLogin,
            timestamp: 1234567890,
            hostname: None,
            pid: 1234,
            ppid: 1,
            uid: 1000,
            euid: 1000,
            suid: 1000,
            fsuid: 1000,
            gid: 1000,
            egid: 1000,
            sgid: 1000,
            fsgid: 1000,
            loginuid: 1000,
            sessionid: 1,
            comm: "sshd".to_string(),
            exe: "/usr/sbin/sshd".to_string(),
            args: Vec::new(),
            env: Vec::new(),
            cwd: "/".to_string(),
            terminal: None,
            tty: None,
            result: AuditResult::Success,
            syscall: None,
            exit_code: None,
            fields: BTreeMap::new(),
        };

        let enriched = EnrichedEvent::new(base);
        
        let json = formatters::JsonFormatter.format(&enriched);
        assert!(json.contains("UserLogin"));
        
        let cef = formatters::CefFormatter.format(&enriched);
        assert!(cef.starts_with("CEF:0"));
        
        let syslog = formatters::SyslogFormatter.format(&enriched);
        assert!(syslog.contains("RUSTOS-AUDIT"));
        
        let kv = formatters::KeyValueFormatter.format(&enriched);
        assert!(kv.contains("timestamp=1234567890"));
    }

    #[test]
    fn test_severity_ordering() {
        assert!(EventSeverity::Debug < EventSeverity::Info);
        assert!(EventSeverity::Info < EventSeverity::Warning);
        assert!(EventSeverity::Warning < EventSeverity::Error);
        assert!(EventSeverity::Error < EventSeverity::Critical);
        assert!(EventSeverity::Critical < EventSeverity::Alert);
        assert!(EventSeverity::Alert < EventSeverity::Emergency);
    }
}
