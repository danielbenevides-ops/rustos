//! Audit Rules Engine
//!
//! Provides a flexible rules engine for defining audit policies,
//! including file access, syscall, network, and custom rules.

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use alloc::format;
use alloc::collections::BTreeMap;
use alloc::collections::BTreeSet;
use serde::{Serialize, Deserialize};

use super::{AuditEventType, AuditResult, FileAccess, Direction};

/// Audit rule
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rule {
    pub id: String,
    pub description: String,
    pub action: RuleAction,
    pub conditions: Vec<Condition>,
    pub fields: Vec<FieldSelector>,
    pub rate_limit: Option<u32>,
    pub enabled: bool,
}

/// Rule action
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuleAction {
    /// Always log matching events
    Log,
    /// Never log matching events (suppress)
    Suppress,
    /// Log only failures
    LogFailure,
    /// Log only successes
    LogSuccess,
    /// Custom action
    Custom(String),
}

impl Default for RuleAction {
    fn default() -> Self {
        Self::Log
    }
}

/// Condition for rule matching
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Condition {
    /// Event type match
    EventType(AuditEventType),
    /// Event type in set
    EventTypeIn(Vec<AuditEventType>),
    /// Process name match
    Comm(String),
    /// Process name pattern (glob)
    CommGlob(String),
    /// Executable path match
    Exe(String),
    /// Executable path pattern
    ExeGlob(String),
    /// UID match
    Uid(u32),
    /// UID in range
    UidRange(u32, u32),
    /// GID match
    Gid(u32),
    /// PID match
    Pid(u32),
    /// Parent PID match
    Ppid(u32),
    /// Login UID match
    LoginUid(u32),
    /// Session ID match
    SessionId(u32),
    /// Syscall number match
    Syscall(i32),
    /// Syscall in set
    SyscallIn(Vec<i32>),
    /// Success/failure
    Result(AuditResult),
    /// Exit code match
    ExitCode(i32),
    /// Architecture match
    Arch(u32),
    /// File path match
    Path(String),
    /// File path pattern
    PathGlob(String),
    /// File access type
    FileAccess(FileAccess),
    /// Network port
    Port(u16),
    /// Network direction
    Direction(Direction),
    /// SELinux context
    SelinuxContext(String),
    /// AppArmor profile
    ApparmorProfile(String),
    /// Custom field match
    Field(String, String),
    /// AND combination
    And(Vec<Condition>),
    /// OR combination
    Or(Vec<Condition>),
    /// NOT combination
    Not(Box<Condition>),
}

/// Field selector for output
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum FieldSelector {
    /// Include all fields
    All,
    /// Include specific fields
    Include(Vec<String>),
    /// Exclude specific fields
    Exclude(Vec<String>),
    /// Custom field extraction
    Custom(String, String),  // name, expression
}

impl Rule {
    /// Create a new rule
    pub fn new(id: &str, action: RuleAction) -> Self {
        Self {
            id: id.to_string(),
            description: String::new(),
            action,
            conditions: Vec::new(),
            fields: Vec::new(),
            rate_limit: None,
            enabled: true,
        }
    }

    /// Create a rule that always matches
    pub fn always(event_type: AuditEventType) -> Self {
        Self::new(&format!("always_{}", event_type as u16), RuleAction::Log)
            .with_condition(Condition::EventType(event_type))
    }

    /// Create a rule for path monitoring
    pub fn path(path: &str, access: FileAccess) -> Self {
        Self::new(&format!("path_{}", path.replace('/', "_")), RuleAction::Log)
            .with_condition(Condition::Path(path.to_string()))
            .with_condition(Condition::FileAccess(access))
    }

    /// Create a rule for directory monitoring
    pub fn dir(path: &str, access: FileAccess) -> Self {
        Self::new(&format!("dir_{}", path.replace('/', "_")), RuleAction::Log)
            .with_condition(Condition::PathGlob(format!("{}/*", path)))
            .with_condition(Condition::FileAccess(access))
    }

    /// Create a rule for port monitoring
    pub fn port(port: u16, direction: Direction) -> Self {
        Self::new(&format!("port_{}_{}", port, direction as u8), RuleAction::Log)
            .with_condition(Condition::Port(port))
            .with_condition(Condition::Direction(direction))
    }

    /// Set description
    pub fn with_description(mut self, desc: &str) -> Self {
        self.description = desc.to_string();
        self
    }

    /// Add condition
    pub fn with_condition(mut self, condition: Condition) -> Self {
        self.conditions.push(condition);
        self
    }

    /// Add conditions
    pub fn with_conditions(mut self, conditions: Vec<Condition>) -> Self {
        self.conditions.extend(conditions);
        self
    }

    /// Set fields
    pub fn with_fields(mut self, fields: Vec<FieldSelector>) -> Self {
        self.fields = fields;
        self
    }

    /// Set rate limit
    pub fn with_rate_limit(mut self, limit: u32) -> Self {
        self.rate_limit = Some(limit);
        self
    }

    /// Enable/disable
    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Check if rule matches an event
    pub fn matches(&self, event: &super::AuditRecord) -> bool {
        if !self.enabled {
            return false;
        }
        self.conditions.iter().all(|c| c.matches(event))
    }
}

impl Condition {
    /// Check if condition matches event
    pub fn matches(&self, event: &super::AuditRecord) -> bool {
        match self {
            Condition::EventType(t) => event.event_type == *t,
            Condition::EventTypeIn(types) => types.contains(&event.event_type),
            Condition::Comm(comm) => event.comm == *comm,
            Condition::CommGlob(pattern) => glob_match(pattern, &event.comm),
            Condition::Exe(exe) => event.exe == *exe,
            Condition::ExeGlob(pattern) => glob_match(pattern, &event.exe),
            Condition::Uid(uid) => event.uid == *uid,
            Condition::UidRange(min, max) => event.uid >= *min && event.uid <= *max,
            Condition::Gid(gid) => event.gid == *gid,
            Condition::Pid(pid) => event.pid == *pid,
            Condition::Ppid(ppid) => event.ppid == *ppid,
            Condition::LoginUid(auid) => event.loginuid == *auid,
            Condition::SessionId(sid) => event.sessionid == *sid,
            Condition::Syscall(syscall) => event.syscall == Some(*syscall),
            Condition::SyscallIn(syscalls) => event.syscall.map_or(false, |s| syscalls.contains(&s)),
            Condition::Result(result) => event.result == *result,
            Condition::ExitCode(code) => event.exit_code == Some(*code),
            Condition::Arch(arch) => false, // Would need arch field
            Condition::Path(path) => event.fields.get("path") == Some(path),
            Condition::PathGlob(pattern) => event.fields.get("path").map_or(false, |p| glob_match(pattern, p)),
            Condition::FileAccess(access) => event.fields.get("access").map_or(false, |a| a == &access.to_string()),
            Condition::Port(port) => event.fields.get("port").map_or(false, |p| p == &port.to_string()),
            Condition::Direction(dir) => event.fields.get("direction").map_or(false, |d| d == &format!("{:?}", dir)),
            Condition::SelinuxContext(ctx) => event.fields.get("selinux_context") == Some(ctx),
            Condition::ApparmorProfile(profile) => event.fields.get("apparmor_profile") == Some(profile),
            Condition::Field(name, value) => event.fields.get(name) == Some(value),
            Condition::And(conditions) => conditions.iter().all(|c| c.matches(event)),
            Condition::Or(conditions) => conditions.iter().any(|c| c.matches(event)),
            Condition::Not(condition) => !condition.matches(event),
        }
    }
}

/// Simple glob matching
fn glob_match(pattern: &str, text: &str) -> bool {
    let mut p = pattern.chars().peekable();
    let mut t = text.chars().peekable();
    
    while let Some(pc) = p.next() {
        let tc = t.next();
        match pc {
            '*' => {
                // Match zero or more characters
                while tc.is_some() {
                    if glob_match_remaining(p.clone(), t.clone()) {
                        return true;
                    }
                    if t.next().is_none() {
                        break;
                    }
                }
                return glob_match_remaining(p, t);
            }
            '?' => {
                // Match exactly one character
                if tc.is_none() {
                    return false;
                }
                continue;
            }
            _ => {
                if tc != Some(pc) {
                    return false;
                }
            }
        }
    }
    
    // Check if remaining pattern is all *
    p.all(|c| c == '*') && t.next().is_none()
}

fn glob_match_remaining(p: std::iter::Peekable<std::str::Chars>, t: std::iter::Peekable<std::str::Chars>) -> bool {
    let p_str: String = p.collect();
    let t_str: String = t.collect();
    glob_match(&p_str, &t_str)
}

/// Rule set for managing multiple rules
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RuleSet {
    pub rules: Vec<Rule>,
    pub default_action: RuleAction,
}

impl RuleSet {
    /// Create new rule set
    pub fn new() -> Self {
        Self::default()
    }

    /// Add rule
    pub fn add_rule(&mut self, rule: Rule) {
        self.rules.push(rule);
    }

    /// Add multiple rules
    pub fn add_rules(&mut self, rules: Vec<Rule>) {
        self.rules.extend(rules);
    }

    /// Set default action
    pub fn with_default_action(mut self, action: RuleAction) -> Self {
        self.default_action = action;
        self
    }

    /// Evaluate event against rules
    pub fn evaluate(&self, event: &super::AuditRecord) -> RuleAction {
        for rule in &self.rules {
            if rule.matches(event) {
                return rule.action.clone();
            }
        }
        self.default_action.clone()
    }

    /// Get matching rules
    pub fn matching_rules(&self, event: &super::AuditRecord) -> Vec<&Rule> {
        self.rules.iter().filter(|r| r.matches(event)).collect()
    }

    /// Compile rule set (validate and optimize)
    pub fn compile(&self) -> Result<CompiledRuleSet, String> {
        // Validate rules
        for rule in &self.rules {
            if rule.id.is_empty() {
                return Err("Rule ID cannot be empty".to_string());
            }
            if rule.conditions.is_empty() {
                return Err(format!("Rule {} has no conditions", rule.id));
            }
        }
        
        Ok(CompiledRuleSet {
            rules: self.rules.clone(),
            default_action: self.default_action.clone(),
        })
    }
}

/// Compiled rule set for fast evaluation
#[derive(Debug, Clone)]
pub struct CompiledRuleSet {
    rules: Vec<Rule>,
    default_action: RuleAction,
}

impl CompiledRuleSet {
    /// Evaluate event
    pub fn evaluate(&self, event: &super::AuditRecord) -> RuleAction {
        for rule in &self.rules {
            if rule.matches(event) {
                return rule.action.clone();
            }
        }
        self.default_action.clone()
    }
}

/// Rule builder for fluent API
pub struct RuleBuilder {
    rule: Rule,
}

impl RuleBuilder {
    pub fn new(id: &str, action: RuleAction) -> Self {
        Self {
            rule: Rule::new(id, action),
        }
    }

    pub fn description(mut self, desc: &str) -> Self {
        self.rule.description = desc.to_string();
        self
    }

    pub fn condition(mut self, condition: Condition) -> Self {
        self.rule.conditions.push(condition);
        self
    }

    pub fn event_type(mut self, event_type: AuditEventType) -> Self {
        self.rule.conditions.push(Condition::EventType(event_type));
        self
    }

    pub fn comm(mut self, comm: &str) -> Self {
        self.rule.conditions.push(Condition::Comm(comm.to_string()));
        self
    }

    pub fn comm_glob(mut self, pattern: &str) -> Self {
        self.rule.conditions.push(Condition::CommGlob(pattern.to_string()));
        self
    }

    pub fn exe(mut self, exe: &str) -> Self {
        self.rule.conditions.push(Condition::Exe(exe.to_string()));
        self
    }

    pub fn exe_glob(mut self, pattern: &str) -> Self {
        self.rule.conditions.push(Condition::ExeGlob(pattern.to_string()));
        self
    }

    pub fn uid(mut self, uid: u32) -> Self {
        self.rule.conditions.push(Condition::Uid(uid));
        self
    }

    pub fn uid_range(mut self, min: u32, max: u32) -> Self {
        self.rule.conditions.push(Condition::UidRange(min, max));
        self
    }

    pub fn syscall(mut self, syscall: i32) -> Self {
        self.rule.conditions.push(Condition::Syscall(syscall));
        self
    }

    pub fn syscall_in(mut self, syscalls: Vec<i32>) -> Self {
        self.rule.conditions.push(Condition::SyscallIn(syscalls));
        self
    }

    pub fn result(mut self, result: AuditResult) -> Self {
        self.rule.conditions.push(Condition::Result(result));
        self
    }

    pub fn path(mut self, path: &str) -> Self {
        self.rule.conditions.push(Condition::Path(path.to_string()));
        self
    }

    pub fn path_glob(mut self, pattern: &str) -> Self {
        self.rule.conditions.push(Condition::PathGlob(pattern.to_string()));
        self
    }

    pub fn file_access(mut self, access: FileAccess) -> Self {
        self.rule.conditions.push(Condition::FileAccess(access));
        self
    }

    pub fn port(mut self, port: u16) -> Self {
        self.rule.conditions.push(Condition::Port(port));
        self
    }

    pub fn direction(mut self, dir: Direction) -> Self {
        self.rule.conditions.push(Condition::Direction(dir));
        self
    }

    pub fn selinux_context(mut self, ctx: &str) -> Self {
        self.rule.conditions.push(Condition::SelinuxContext(ctx.to_string()));
        self
    }

    pub fn apparmor_profile(mut self, profile: &str) -> Self {
        self.rule.conditions.push(Condition::ApparmorProfile(profile.to_string()));
        self
    }

    pub fn field(mut self, name: &str, value: &str) -> Self {
        self.rule.conditions.push(Condition::Field(name.to_string(), value.to_string()));
        self
    }

    pub fn and(mut self, conditions: Vec<Condition>) -> Self {
        self.rule.conditions.push(Condition::And(conditions));
        self
    }

    pub fn or(mut self, conditions: Vec<Condition>) -> Self {
        self.rule.conditions.push(Condition::Or(conditions));
        self
    }

    pub fn not(mut self, condition: Condition) -> Self {
        self.rule.conditions.push(Condition::Not(Box::new(condition)));
        self
    }

    pub fn rate_limit(mut self, limit: u32) -> Self {
        self.rule.rate_limit = Some(limit);
        self
    }

    pub fn fields(mut self, fields: Vec<FieldSelector>) -> Self {
        self.rule.fields = fields;
        self
    }

    pub fn build(self) -> Rule {
        self.rule
    }
}

/// Predefined rule sets
pub mod presets {
    use super::*;

    /// Basic security monitoring
    pub fn security_baseline() -> RuleSet {
        let mut set = RuleSet::new()
            .with_default_action(RuleAction::LogFailure);
        
        set.add_rules(vec![
            Rule::always(AuditEventType::UserLogin)
                .with_description("Log all user logins"),
            Rule::always(AuditEventType::UserLogout)
                .with_description("Log all user logouts"),
            Rule::always(AuditEventType::UserAuth)
                .with_description("Log all authentication attempts"),
            Rule::always(AuditEventType::ProcessSetuid)
                .with_description("Log privilege escalation"),
            Rule::always(AuditEventType::ProcessSetgid)
                .with_description("Log group changes"),
            Rule::always(AuditEventType::ProcessCapChange)
                .with_description("Log capability changes"),
        ]);
        
        set
    }

    /// File integrity monitoring
    pub fn file_integrity() -> RuleSet {
        let mut set = RuleSet::new()
            .with_default_action(RuleAction::Log);
        
        set.add_rules(vec![
            Rule::path("/etc/passwd", FileAccess::Write)
                .with_description("Monitor passwd changes"),
            Rule::path("/etc/shadow", FileAccess::All)
                .with_description("Monitor shadow file access"),
            Rule::path("/etc/sudoers", FileAccess::Write)
                .with_description("Monitor sudoers changes"),
            Rule::path("/etc/ssh/sshd_config", FileAccess::Write)
                .with_description("Monitor SSH config changes"),
            Rule::dir("/etc", FileAccess::Write)
                .with_description("Monitor /etc writes"),
            Rule::dir("/boot", FileAccess::Write)
                .with_description("Monitor boot partition writes"),
            Rule::path("/bin", FileAccess::Write)
                .with_description("Monitor binary modifications"),
            Rule::path("/sbin", FileAccess::Write)
                .with_description("Monitor system binary modifications"),
        ]);
        
        set
    }

    /// Network monitoring
    pub fn network_monitoring() -> RuleSet {
        let mut set = RuleSet::new()
            .with_default_action(RuleAction::Log);
        
        set.add_rules(vec![
            Rule::always(AuditEventType::NetworkConnect)
                .with_description("Log all outbound connections"),
            Rule::always(AuditEventType::NetworkBind)
                .with_description("Log all port binds"),
            Rule::always(AuditEventType::NetworkListen)
                .with_description("Log all listeners"),
            Rule::port(22, Direction::Inbound)
                .with_description("Monitor SSH connections"),
            Rule::port(80, Direction::Inbound)
                .with_description("Monitor HTTP connections"),
            Rule::port(443, Direction::Inbound)
                .with_description("Monitor HTTPS connections"),
            Rule::port(3306, Direction::Inbound)
                .with_description("Monitor MySQL connections"),
            Rule::port(5432, Direction::Inbound)
                .with_description("Monitor PostgreSQL connections"),
        ]);
        
        set
    }

    /// Process monitoring
    pub fn process_monitoring() -> RuleSet {
        let mut set = RuleSet::new()
            .with_default_action(RuleAction::LogFailure);
        
        set.add_rules(vec![
            Rule::always(AuditEventType::ProcessExec)
                .with_description("Log all process executions"),
            Rule::always(AuditEventType::ProcessFork)
                .with_description("Log all forks"),
            RuleBuilder::new("suspicious_exec", RuleAction::Log)
                .exe_glob("/tmp/*")
                .description("Executions from /tmp")
                .build(),
            RuleBuilder::new("suspicious_exec2", RuleAction::Log)
                .exe_glob("/var/tmp/*")
                .description("Executions from /var/tmp")
                .build(),
            RuleBuilder::new("shell_execution", RuleAction::Log)
                .exe("/bin/bash")
                .or(vec![
                    Condition::Exe("/bin/sh".to_string()),
                    Condition::Exe("/usr/bin/bash".to_string()),
                    Condition::Exe("/usr/bin/sh".to_string()),
                ])
                .description("Shell executions")
                .build(),
        ]);
        
        set
    }

    /// MAC policy monitoring
    pub fn mac_monitoring() -> RuleSet {
        let mut set = RuleSet::new()
            .with_default_action(RuleAction::Log);
        
        set.add_rules(vec![
            Rule::always(AuditEventType::MacPolicyLoad)
                .with_description("Log MAC policy loads"),
            Rule::always(AuditEventType::MacPolicyUnload)
                .with_description("Log MAC policy unloads"),
            Rule::always(AuditEventType::MacPolicyChange)
                .with_description("Log MAC policy changes"),
            Rule::always(AuditEventType::MacContextChange)
                .with_description("Log MAC context changes"),
        ]);
        
        set
    }

    /// Audit system monitoring
    pub fn audit_monitoring() -> RuleSet {
        let mut set = RuleSet::new()
            .with_default_action(RuleAction::Log);
        
        set.add_rules(vec![
            Rule::always(AuditEventType::AuditStart)
                .with_description("Log audit system start"),
            Rule::always(AuditEventType::AuditEnd)
                .with_description("Log audit system stop"),
            Rule::always(AuditEventType::AuditConfigChange)
                .with_description("Log audit config changes"),
            Rule::always(AuditEventType::AuditLost)
                .with_description("Log lost audit events"),
        ]);
        
        set
    }

    /// Complete rule set
    pub fn complete() -> RuleSet {
        let mut set = RuleSet::new()
            .with_default_action(RuleAction::LogFailure);
        
        set.add_rules(security_baseline().rules);
        set.add_rules(file_integrity().rules);
        set.add_rules(network_monitoring().rules);
        set.add_rules(process_monitoring().rules);
        set.add_rules(mac_monitoring().rules);
        set.add_rules(audit_monitoring().rules);
        
        set
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rule_creation() {
        let rule = Rule::new("test", RuleAction::Log)
            .with_condition(Condition::EventType(AuditEventType::UserLogin))
            .with_description("Test rule");
        
        assert_eq!(rule.id, "test");
        assert_eq!(rule.conditions.len(), 1);
    }

    #[test]
    fn test_rule_matching() {
        let rule = Rule::always(AuditEventType::UserLogin);
        
        let event = crate::AuditRecord {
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
        
        assert!(rule.matches(&event));
    }

    #[test]
    fn test_rule_builder() {
        let rule = RuleBuilder::new("test", RuleAction::Log)
            .event_type(AuditEventType::UserLogin)
            .comm("sshd")
            .uid(0)
            .result(AuditResult::Success)
            .description("Root SSH login")
            .build();
        
        assert_eq!(rule.id, "test");
        assert_eq!(rule.conditions.len(), 4);
    }

    #[test]
    fn test_condition_and_or() {
        let cond = Condition::And(vec![
            Condition::Uid(0),
            Condition::Comm("sshd".to_string()),
        ]);
        
        let event = crate::AuditRecord {
            event_type: AuditEventType::UserLogin,
            timestamp: 1234567890,
            hostname: None,
            pid: 1234,
            ppid: 1,
            uid: 0,
            euid: 0,
            suid: 0,
            fsuid: 0,
            gid: 0,
            egid: 0,
            sgid: 0,
            fsgid: 0,
            loginuid: 0,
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
        
        assert!(cond.matches(&event));
    }

    #[test]
    fn test_presets() {
        let security = presets::security_baseline();
        assert!(!security.rules.is_empty());
        
        let file = presets::file_integrity();
        assert!(!file.rules.is_empty());
        
        let network = presets::network_monitoring();
        assert!(!network.rules.is_empty());
        
        let complete = presets::complete();
        assert!(complete.rules.len() > security.rules.len() + file.rules.len());
    }

    #[test]
    fn test_glob_match() {
        assert!(glob_match("*.log", "test.log"));
        assert!(glob_match("/tmp/*", "/tmp/file"));
        assert!(glob_match("/etc/*", "/etc/passwd"));
        assert!(!glob_match("/etc/*", "/var/log/test"));
        assert!(glob_match("test?", "test1"));
        assert!(!glob_match("test?", "test"));
    }
}