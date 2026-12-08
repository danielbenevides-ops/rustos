//! Common types and utilities for the security audit framework

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use chrono::{DateTime, Utc};
use uuid::Uuid;

/// Audit execution context containing system information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditContext {
    pub audit_id: Uuid,
    pub timestamp: DateTime<Utc>,
    pub hostname: String,
    pub kernel_version: String,
    pub kernel_config: Option<String>,
    pub distro: Option<String>,
    pub distro_version: Option<String>,
    pub architecture: String,
    pub cpu_info: CpuInfo,
    pub memory_info: MemoryInfo,
    pub boot_params: HashMap<String, String>,
    pub loaded_modules: Vec<String>,
    pub running_processes: Vec<ProcessInfo>,
    pub network_interfaces: Vec<NetworkInterface>,
    pub mounted_filesystems: Vec<MountInfo>,
    pub container_runtime: Option<ContainerRuntime>,
    pub selinux_status: Option<SELinuxStatus>,
    pub apparmor_status: Option<AppArmorStatus>,
    pub landlock_status: Option<LandlockStatus>,
    pub seccomp_status: Option<SeccompStatus>,
    pub custom_data: HashMap<String, serde_json::Value>,
}

impl Default for AuditContext {
    fn default() -> Self {
        Self {
            audit_id: Uuid::new_v4(),
            timestamp: Utc::now(),
            hostname: String::new(),
            kernel_version: String::new(),
            kernel_config: None,
            distro: None,
            distro_version: None,
            architecture: String::new(),
            cpu_info: CpuInfo::default(),
            memory_info: MemoryInfo::default(),
            boot_params: HashMap::new(),
            loaded_modules: Vec::new(),
            running_processes: Vec::new(),
            network_interfaces: Vec::new(),
            mounted_filesystems: Vec::new(),
            container_runtime: None,
            selinux_status: None,
            apparmor_status: None,
            landlock_status: None,
            seccomp_status: None,
            custom_data: HashMap::new(),
        }
    }
}

/// CPU information
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CpuInfo {
    pub vendor: String,
    pub model: String,
    pub cores: u32,
    pub threads: u32,
    pub features: Vec<String>,
    pub microcode_version: Option<String>,
    pub smt_enabled: bool,
    pub sgx_enabled: bool,
    pub tme_enabled: bool,
    pub tdx_enabled: bool,
}

/// Memory information
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MemoryInfo {
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub hugepages: HugepageInfo,
    pub encryption: MemoryEncryptionInfo,
}

/// Hugepage information
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HugepageInfo {
    pub size_2mb: u64,
    pub size_1gb: u64,
    pub free_2mb: u64,
    pub free_1gb: u64,
}

/// Memory encryption information
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MemoryEncryptionInfo {
    pub sme_active: bool,
    pub sev_active: bool,
    pub sev_es_active: bool,
    pub tme_active: bool,
    pub tme_mktme_active: bool,
}

/// Process information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessInfo {
    pub pid: u32,
    pub ppid: u32,
    pub name: String,
    pub exe: String,
    pub cmdline: Vec<String>,
    pub uid: u32,
    pub gid: u32,
    pub euid: u32,
    pub egid: u32,
    pub capabilities: CapabilitySet,
    pub seccomp_mode: Option<SeccompMode>,
    pub memory_maps: Vec<MemoryMap>,
    pub open_files: Vec<OpenFile>,
    pub network_connections: Vec<NetworkConnection>,
}

/// Capability set
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CapabilitySet {
    pub effective: Vec<String>,
    pub permitted: Vec<String>,
    pub inheritable: Vec<String>,
    pub bounding: Vec<String>,
    pub ambient: Vec<String>,
}

/// Seccomp mode
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SeccompMode {
    Disabled,
    Strict,
    Filter(String),
}

/// Memory map entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryMap {
    pub start: u64,
    pub end: u64,
    pub permissions: String,
    pub offset: u64,
    pub device: String,
    pub inode: u64,
    pub pathname: Option<String>,
}

/// Open file
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenFile {
    pub fd: u32,
    pub path: String,
    pub flags: u32,
    pub mode: u32,
}

/// Network connection
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkConnection {
    pub protocol: String,
    pub local_addr: String,
    pub local_port: u16,
    pub remote_addr: String,
    pub remote_port: u16,
    pub state: String,
    pub pid: u32,
}

/// Network interface
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkInterface {
    pub name: String,
    pub index: u32,
    pub mac: Option<String>,
    pub mtu: u32,
    pub flags: Vec<String>,
    pub addresses: Vec<IpAddress>,
    pub stats: InterfaceStats,
}

/// IP address
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpAddress {
    pub address: String,
    pub prefix_len: u8,
    pub scope: String,
}

/// Interface statistics
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct InterfaceStats {
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub rx_packets: u64,
    pub tx_packets: u64,
    pub rx_errors: u64,
    pub tx_errors: u64,
    pub rx_dropped: u64,
    pub tx_dropped: u64,
}

/// Mount information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MountInfo {
    pub mount_id: u32,
    pub parent_id: u32,
    pub major: u32,
    pub minor: u32,
    pub root: String,
    pub mount_point: String,
    pub fs_type: String,
    pub options: Vec<String>,
    pub source: String,
}

/// Container runtime info
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerRuntime {
    pub name: String,
    pub version: String,
    pub rootless: bool,
    pub cgroup_version: CgroupVersion,
    pub seccomp_profile: Option<String>,
    pub apparmor_profile: Option<String>,
}

/// Cgroup version
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CgroupVersion {
    V1,
    V2,
    Hybrid,
}

/// SELinux status
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SELinuxStatus {
    pub enabled: bool,
    pub enforcing: bool,
    pub policy_version: u32,
    pub mode: SELinuxMode,
    pub mls_enabled: bool,
}

/// SELinux mode
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SELinuxMode {
    Disabled,
    Permissive,
    Enforcing,
}

/// AppArmor status
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppArmorStatus {
    pub enabled: bool,
    pub profiles_loaded: u32,
    pub profiles_enforcing: u32,
    pub profiles_complain: u32,
    pub profiles_unconfined: u32,
}

/// Landlock status
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LandlockStatus {
    pub supported: bool,
    pub version: u32,
    pub rulesets: u32,
    pub access_fs: bool,
    pub access_net: bool,
}

/// Seccomp status
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeccompStatus {
    pub supported: bool,
    pub tsync: bool,
    pub filter_count: u32,
    pub user_notif: bool,
}

/// Check metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckMetadata {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: super::AuditCategory,
    pub severity: Severity,
    pub references: Vec<String>,
    pub tags: Vec<String>,
    pub platform_specific: Vec<String>,
    pub requires_root: bool,
    pub cve_ids: Vec<String>,
}

/// Finding severity
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Severity {
    Info,
    Low,
    Medium,
    High,
    Critical,
}

impl std::fmt::Display for Severity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Severity::Info => write!(f, "INFO"),
            Severity::Low => write!(f, "LOW"),
            Severity::Medium => write!(f, "MEDIUM"),
            Severity::High => write!(f, "HIGH"),
            Severity::Critical => write!(f, "CRITICAL"),
        }
    }
}

/// Check result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckResult {
    pub check_id: String,
    pub passed: bool,
    pub severity: Severity,
    pub message: String,
    pub details: Option<serde_json::Value>,
    pub evidence: Vec<Evidence>,
    pub remediation: Option<Remediation>,
    pub related_cves: Vec<String>,
    pub compliance_refs: Vec<ComplianceReference>,
}

/// Evidence for a finding
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Evidence {
    pub source: EvidenceSource,
    pub data: serde_json::Value,
    pub description: String,
}

/// Evidence source
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum EvidenceSource {
    ConfigFile,
    Sysfs,
    Procfs,
    KernelLog,
    CommandOutput,
    BinaryAnalysis,
    NetworkCapture,
    ApiResponse,
    Custom(String),
}

/// Remediation information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Remediation {
    pub summary: String,
    pub steps: Vec<RemediationStep>,
    pub references: Vec<String>,
    pub effort: RemediationEffort,
    pub risk: RemediationRisk,
    pub automatable: bool,
    pub script: Option<String>,
}

/// Remediation step
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemediationStep {
    pub order: u32,
    pub description: String,
    pub command: Option<String>,
    pub config_change: Option<ConfigChange>,
    pub verification: Option<String>,
}

/// Configuration change
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigChange {
    pub file: String,
    pub key: String,
    pub value: String,
    pub action: ConfigAction,
}

/// Configuration action
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ConfigAction {
    Set,
    Append,
    Remove,
    Replace,
}

/// Remediation effort
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RemediationEffort {
    Trivial,
    Low,
    Medium,
    High,
    VeryHigh,
}

/// Remediation risk
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RemediationRisk {
    None,
    Low,
    Medium,
    High,
    Critical,
}

/// Compliance reference
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComplianceReference {
    pub framework: ComplianceFramework,
    pub control_id: String,
    pub title: String,
    pub url: Option<String>,
}

/// Compliance framework
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ComplianceFramework {
    CIS,
    STIG,
    NIST,
    PCI_DSS,
    ISO27001,
    SOC2,
    GDPR,
    HIPAA,
    Custom(String),
}

impl std::fmt::Display for ComplianceFramework {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ComplianceFramework::CIS => write!(f, "CIS"),
            ComplianceFramework::STIG => write!(f, "STIG"),
            ComplianceFramework::NIST => write!(f, "NIST"),
            ComplianceFramework::PCI_DSS => write!(f, "PCI-DSS"),
            ComplianceFramework::ISO27001 => write!(f, "ISO-27001"),
            ComplianceFramework::SOC2 => write!(f, "SOC2"),
            ComplianceFramework::GDPR => write!(f, "GDPR"),
            ComplianceFramework::HIPAA => write!(f, "HIPAA"),
            ComplianceFramework::Custom(s) => write!(f, "{}", s),
        }
    }
}

/// Finding (alias for CheckResult with additional context)
pub type Finding = CheckResult;

/// Audit report
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditReport {
    pub audit_id: Uuid,
    pub timestamp: DateTime<Utc>,
    pub context: AuditContext,
    pub findings: Vec<Finding>,
    pub summary: AuditSummary,
    pub metadata: ReportMetadata,
}

/// Audit summary
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditSummary {
    pub total_checks: u32,
    pub passed: u32,
    pub failed: u32,
    pub by_severity: HashMap<Severity, u32>,
    pub by_category: HashMap<super::AuditCategory, u32>,
    pub risk_score: f64,
}

/// Report metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportMetadata {
    pub version: String,
    pub generator: String,
    pub scan_duration_ms: u64,
    pub scanned_by: String,
}

/// Output formats
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OutputFormat {
    Json,
    Markdown,
    Html,
    Csv,
    Sarif,
    Junit,
    Pdf,
}

impl std::str::FromStr for OutputFormat {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "json" => Ok(OutputFormat::Json),
            "markdown" | "md" => Ok(OutputFormat::Markdown),
            "html" => Ok(OutputFormat::Html),
            "csv" => Ok(OutputFormat::Csv),
            "sarif" => Ok(OutputFormat::Sarif),
            "junit" => Ok(OutputFormat::Junit),
            "pdf" => Ok(OutputFormat::Pdf),
            _ => anyhow::bail!("Unknown output format: {}", s),
        }
    }
}