use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use chrono::{DateTime, Utc};
use uuid::Uuid;

/// Severity levels for security findings
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Critical,
    High,
    Medium,
    Low,
    Info,
}

impl std::fmt::Display for Severity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Severity::Critical => write!(f, "Critical"),
            Severity::High => write!(f, "High"),
            Severity::Medium => write!(f, "Medium"),
            Severity::Low => write!(f, "Low"),
            Severity::Info => write!(f, "Info"),
        }
    }
}

/// Categories of security checks
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckCategory {
    KernelHardening,
    UserspaceHardening,
    MemoryProtection,
    NetworkSecurity,
    ContainerSecurity,
    SupplyChain,
    Compliance,
}

/// Status of a check
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckStatus {
    Pass,
    Fail,
    Warn,
    Skip,
    Error,
}

impl std::fmt::Display for CheckStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CheckStatus::Pass => write!(f, "Pass"),
            CheckStatus::Fail => write!(f, "Fail"),
            CheckStatus::Warn => write!(f, "Warn"),
            CheckStatus::Skip => write!(f, "Skip"),
            CheckStatus::Error => write!(f, "Error"),
        }
    }
}

/// A single security finding
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Finding {
    pub id: Uuid,
    pub check_id: String,
    pub category: CheckCategory,
    pub severity: Severity,
    pub status: CheckStatus,
    pub title: String,
    pub description: String,
    pub evidence: Option<String>,
    pub remediation: Option<Remediation>,
    pub references: Vec<Reference>,
    pub cve_ids: Vec<String>,
    pub compliance_refs: Vec<ComplianceRef>,
    pub metadata: HashMap<String, serde_json::Value>,
    pub timestamp: DateTime<Utc>,
}

/// Remediation suggestion for a finding
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Remediation {
    pub summary: String,
    pub steps: Vec<String>,
    pub commands: Vec<String>,
    pub config_changes: Vec<ConfigChange>,
    pub reboot_required: bool,
    pub risk_level: RiskLevel,
    pub effort: EffortLevel,
}

/// Risk level of applying remediation
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RiskLevel {
    Low,
    Medium,
    High,
    Critical,
}

/// Effort required for remediation
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffortLevel {
    Trivial,
    Low,
    Medium,
    High,
}

/// Configuration change suggestion
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigChange {
    pub file: String,
    pub setting: String,
    pub current_value: Option<String>,
    pub recommended_value: String,
    pub description: String,
}

/// Reference to external documentation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Reference {
    pub title: String,
    pub url: String,
    pub source: ReferenceSource,
}

/// Source of reference
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReferenceSource {
    KernelDoc,
    ManPage,
    Cve,
    Nist,
    Cis,
    Stig,
    Vendor,
    Blog,
    Other,
}

/// Compliance framework reference
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComplianceRef {
    pub framework: ComplianceFramework,
    pub control_id: String,
    pub title: String,
}

/// Supported compliance frameworks
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ComplianceFramework {
    Cis,
    Stig,
    Nist800_53,
    Iso27001,
    PciDss,
    Hipaa,
    Gdpr,
}

/// Complete audit report
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditReport {
    pub id: Uuid,
    pub hostname: String,
    pub os: OsInfo,
    pub kernel: KernelInfo,
    pub started_at: DateTime<Utc>,
    pub completed_at: DateTime<Utc>,
    pub duration_ms: u64,
    pub findings: Vec<Finding>,
    pub summary: AuditSummary,
    pub compliance: HashMap<ComplianceFramework, ComplianceSummary>,
}

/// Operating system information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OsInfo {
    pub name: String,
    pub version: String,
    pub arch: String,
    pub distribution: Option<String>,
}

/// Kernel information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KernelInfo {
    pub version: String,
    pub config: Option<HashMap<String, String>>,
    pub cmdline: Option<String>,
}

/// Summary of audit results
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditSummary {
    pub total_checks: usize,
    pub passed: usize,
    pub failed: usize,
    pub warnings: usize,
    pub skipped: usize,
    pub errors: usize,
    pub critical_findings: usize,
    pub high_findings: usize,
    pub medium_findings: usize,
    pub low_findings: usize,
    pub info_findings: usize,
}

/// Compliance summary per framework
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComplianceSummary {
    pub framework: ComplianceFramework,
    pub total_controls: usize,
    pub passed: usize,
    pub failed: usize,
    pub not_applicable: usize,
    pub score: f64,
}

/// Check definition for registration
#[derive(Debug, Clone)]
pub struct Check {
    pub id: String,
    pub name: String,
    pub category: CheckCategory,
    pub severity: Severity,
    pub description: String,
    pub references: Vec<Reference>,
    pub compliance_refs: Vec<ComplianceRef>,
    pub run: fn(&mut AuditContext) -> anyhow::Result<CheckResult>,
}

/// Result of a single check
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckResult {
    pub status: CheckStatus,
    pub evidence: Option<String>,
    pub metadata: HashMap<String, serde_json::Value>,
}

/// Context passed to checks during execution
#[derive(Clone)]
pub struct AuditContext {
    pub os_info: OsInfo,
    pub kernel_info: KernelInfo,
    pub config: AuditConfig,
    pub findings: Vec<Finding>,
    pub cve_db: Option<CveDatabase>,
}

/// Audit configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditConfig {
    pub categories: Vec<CheckCategory>,
    pub severity_threshold: Severity,
    pub skip_checks: Vec<String>,
    pub only_checks: Vec<String>,
    pub compliance_frameworks: Vec<ComplianceFramework>,
    pub cve_db_path: Option<String>,
    pub output_formats: Vec<OutputFormat>,
    pub output_dir: String,
    pub parallel: bool,
    pub timeout_secs: u64,
}

/// Output format for reports
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OutputFormat {
    Json,
    Markdown,
    Html,
    Csv,
    Sarif,
    Junit,
}

/// CVE database interface
#[derive(Debug, Clone)]
pub struct CveDatabase {
    pub path: String,
    pub last_updated: DateTime<Utc>,
    pub entries: HashMap<String, CveEntry>,
}

/// CVE entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CveEntry {
    pub id: String,
    pub description: String,
    pub severity: Severity,
    pub cvss_score: Option<f64>,
    pub cvss_vector: Option<String>,
    pub affected_packages: Vec<String>,
    pub fixed_versions: HashMap<String, String>,
    pub references: Vec<String>,
    pub published: DateTime<Utc>,
    pub modified: DateTime<Utc>,
}

impl Default for AuditConfig {
    fn default() -> Self {
        Self {
            categories: vec![
                CheckCategory::KernelHardening,
                CheckCategory::UserspaceHardening,
                CheckCategory::MemoryProtection,
                CheckCategory::NetworkSecurity,
                CheckCategory::ContainerSecurity,
                CheckCategory::SupplyChain,
                CheckCategory::Compliance,
            ],
            severity_threshold: Severity::Info,
            skip_checks: vec![],
            only_checks: vec![],
            compliance_frameworks: vec![ComplianceFramework::Cis, ComplianceFramework::Stig],
            cve_db_path: None,
            output_formats: vec![OutputFormat::Json, OutputFormat::Markdown],
            output_dir: "./audit-reports".to_string(),
            parallel: true,
            timeout_secs: 300,
        }
    }
}