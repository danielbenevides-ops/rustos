//! Audit Subsystem for RUSTOS
//!
//! This crate provides comprehensive audit capabilities including:
//! - Rust-native audit daemon alternative
//! - Kernel audit subsystem integration
//! - Security event rules and filtering
//! - Structured audit logging
//! - Security audit framework for hardening verification

// Linux-specific modules
#[cfg(all(feature = "std", target_os = "linux"))]
pub mod daemon;
#[cfg(all(feature = "std", target_os = "linux"))]
pub mod kernel;

// Cross-platform modules
pub mod rules;
pub mod events;
pub mod security_audit;
pub mod checks;

// Conditional re-exports
#[cfg(all(feature = "std", target_os = "linux"))]
pub use daemon::{AuditDaemon, DaemonError, LogWriter, AuditClient, DaemonConfig, LogFormat, LogLevel};
#[cfg(all(feature = "std", target_os = "linux"))]
pub use kernel::{KernelAudit, KernelAuditError, AuditNetlinkType, AuditNetlinkAttr, AuditFilterType,
                 AuditFilterOp, AuditFilterField, AuditRule, RuleAction, RuleField, Watch, AuditEvent,
                 AuditItem, rule_helpers, is_supported};
pub use rules::{Rule, RuleAction, Condition, FieldSelector, RuleSet, CompiledRuleSet, RuleBuilder,
                presets, glob_match};
pub use events::{EventProcessor, EventEnricher, EnrichedEvent, Severity, LogEntry,
                 enrichers, EventCorrelator, CorrelationRule, CorrelationCondition, CorrelationAction,
                 formatters, EventSink, StdoutSink, EventFormatter, current_timestamp};
pub use security_audit::{
    SecurityAuditor, AuditorConfig, AuditReport, AuditSummary, Finding, AuditDomain, Severity, AuditStatus,
    SecurityCheck, SecurityAuditError, helpers,
};

// Main types and functions
pub use crate::{
    AuditConfig,
    DaemonConfig,
    KernelAuditConfig,
    LoggingConfig,
    FailureMode,
    LogFormat,
    LogLevel,
    AuditError,
    AuditStatus,
    AuditRecord,
    AuditEventType,
    AuditResult,
    FileAccess,
    Direction,
    security_rules,
    init,
    is_available,
    get_status,
};