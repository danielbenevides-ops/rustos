//! Security Audit Framework for RUSTOS
//!
//! Provides comprehensive security audit capabilities to verify hardening configurations
//! across kernel, userspace, memory, network, container, and supply chain domains.

#![cfg_attr(not(feature = "std"), no_std)]
#![warn(missing_docs)]
#![deny(unsafe_op_in_unsafe_fn)]

extern crate alloc;

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use alloc::format;
use alloc::collections::BTreeMap;
use alloc::collections::BTreeSet;
use serde::{Serialize, Deserialize};
use thiserror::Error;

#[cfg(feature = "std")]
use std::path::{Path, PathBuf};
#[cfg(feature = "std")]
use std::fs;
#[cfg(feature = "std")]
use std::process::Command;

/// Security audit errors
#[derive(Error, Debug)]
pub enum SecurityAuditError {
    #[error("Kernel config not found: {0}")]
    KernelConfigNotFound(String),
    #[error("Failed to read kernel config: {0}")]
    KernelConfigReadError(String),
    #[error("Failed to parse kernel config: {0}")]
    KernelConfigParseError(String),
    #[error("Sysctl not found: {0}")]
    SysctlNotFound(String),
    #[error("Failed to read sysctl: {0}")]
    SysctlReadError(String),
    #[error("Binary not found: {0}")]
    BinaryNotFound(String),
    #[error("Failed to check binary hardening: {0}")]
    BinaryCheckError(String),
    #[error("Audit check failed: {0}")]
    CheckFailed(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

/// Check result status
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CheckStatus {
    /// Check passed
    Pass,
    /// Check failed
    Fail,
    /// Check skipped (not applicable)
    Skip,
    /// Check warning (partial compliance)
    Warn,
    /// Check error (could not verify)
    Error,
}

impl CheckStatus {
    pub fn is_pass(&self) -> bool {
        matches!(self, CheckStatus::Pass)
    }
    
    pub fn is_fail(&self) -> bool {
        matches!(self, CheckStatus::Fail)
    }
    
    pub fn is_skip(&self) -> bool {
        matches!(self, CheckStatus::Skip)
    }
}

/// Severity level for findings
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Severity {
    Info,
    Low,
    Medium,
    High,
    Critical,
}

/// Security audit finding
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Finding {
    pub id: String,
    pub title: String,
    pub description: String,
    pub domain: AuditDomain,
    pub severity: Severity,
    pub status: CheckStatus,
    pub evidence: String,
    pub remediation: Option<String>,
    pub references: Vec<String>,
    pub cwe_ids: Vec<String>,
}

/// Audit domains
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AuditDomain {
    KernelHardening,
    UserspaceHardening,
    MemoryProtection,
    NetworkSecurity,
    ContainerSecurity,
    SupplyChain,
}

impl AuditDomain {
    pub fn as_str(&self) -> &'static str {
        match self {
            AuditDomain::KernelHardening => "Kernel Hardening",
            AuditDomain::UserspaceHardening => "Userspace Hardening",
            AuditDomain::MemoryProtection => "Memory Protection",
            AuditDomain::NetworkSecurity => "Network Security",
            AuditDomain::ContainerSecurity => "Container Security",
            AuditDomain::SupplyChain => "Supply Chain",
        }
    }
}

/// Security audit check
pub trait SecurityCheck: Send + Sync {
    fn id(&self) -> &str;
    fn title(&self) -> &str;
    fn domain(&self) -> AuditDomain;
    fn severity(&self) -> Severity;
    fn run(&self, config: &AuditorConfig) -> Result<Finding, SecurityAuditError>;
    fn references(&self) -> Vec<String> {
        Vec::new()
    }
    fn cwe_ids(&self) -> Vec<String> {
        Vec::new()
    }
}

/// Security audit report
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditReport {
    pub timestamp: u64,
    pub hostname: String,
    pub kernel_version: String,
    pub rustos_version: String,
    pub findings: Vec<Finding>,
    pub summary: AuditSummary,
}

impl AuditReport {
    pub fn new() -> Self {
        Self {
            timestamp: current_timestamp(),
            hostname: get_hostname(),
            kernel_version: get_kernel_version(),
            rustos_version: env!("CARGO_PKG_VERSION").to_string(),
            findings: Vec::new(),
            summary: AuditSummary::default(),
        }
    }
    
    pub fn add_finding(&mut self, finding: Finding) {
        self.findings.push(finding);
        self.update_summary();
    }
    
    pub fn add_findings(&mut self, findings: Vec<Finding>) {
        self.findings.extend(findings);
        self.update_summary();
    }
    
    fn update_summary(&mut self) {
        self.summary = AuditSummary::from_findings(&self.findings);
    }
    
    pub fn passed_count(&self) -> usize {
        self.findings.iter().filter(|f| f.status.is_pass()).count()
    }
    
    pub fn failed_count(&self) -> usize {
        self.findings.iter().filter(|f| f.status.is_fail()).count()
    }
    
    pub fn skipped_count(&self) -> usize {
        self.findings.iter().filter(|f| f.status.is_skip()).count()
    }
    
    pub fn warning_count(&self) -> usize {
        self.findings.iter().filter(|f| matches!(f.status, CheckStatus::Warn)).count()
    }
    
    pub fn error_count(&self) -> usize {
        self.findings.iter().filter(|f| matches!(f.status, CheckStatus::Error)).count()
    }
    
    pub fn critical_findings(&self) -> Vec<&Finding> {
        self.findings.iter()
            .filter(|f| f.severity == Severity::Critical && f.status.is_fail())
            .collect()
    }
    
    pub fn high_findings(&self) -> Vec<&Finding> {
        self.findings.iter()
            .filter(|f| f.severity == Severity::High && f.status.is_fail())
            .collect()
    }
    
    pub fn findings_by_domain(&self, domain: AuditDomain) -> Vec<&Finding> {
        self.findings.iter()
            .filter(|f| f.domain == domain)
            .collect()
    }
    
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }
    
    pub fn to_markdown(&self) -> String {
        generate_markdown_report(self)
    }
}

/// Audit summary
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AuditSummary {
    pub total: usize,
    pub passed: usize,
    pub failed: usize,
    pub skipped: usize,
    pub warnings: usize,
    pub errors: usize,
    pub critical_failures: usize,
    pub high_failures: usize,
    pub score: f32,
}

impl AuditSummary {
    pub fn from_findings(findings: &[Finding]) -> Self {
        let total = findings.len();
        let passed = findings.iter().filter(|f| f.status.is_pass()).count();
        let failed = findings.iter().filter(|f| f.status.is_fail()).count();
        let skipped = findings.iter().filter(|f| f.status.is_skip()).count();
        let warnings = findings.iter().filter(|f| matches!(f.status, CheckStatus::Warn)).count();
        let errors = findings.iter().filter(|f| matches!(f.status, CheckStatus::Error)).count();
        let critical_failures = findings.iter()
            .filter(|f| f.severity == Severity::Critical && f.status.is_fail()).count();
        let high_failures = findings.iter()
            .filter(|f| f.severity == Severity::High && f.status.is_fail()).count();
        
        let score = if total > 0 {
            (passed as f32 / total as f32) * 100.0
        } else {
            0.0
        };
        
        Self {
            total,
            passed,
            failed,
            skipped,
            warnings,
            errors,
            critical_failures,
            high_failures,
            score,
        }
    }
}

/// Security audit runner
pub struct SecurityAuditor {
    checks: Vec<Box<dyn SecurityCheck>>,
    config: AuditorConfig,
}

/// Auditor configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditorConfig {
    pub kernel_config_path: Option<String>,
    pub sysctl_path: Option<String>,
    pub binary_paths: Vec<String>,
    pub skip_domains: Vec<AuditDomain>,
    pub only_domains: Option<Vec<AuditDomain>>,
    pub fail_on_critical: bool,
    pub fail_on_high: bool,
    pub verbose: bool,
}

impl Default for AuditorConfig {
    fn default() -> Self {
        Self {
            kernel_config_path: Some("/proc/config.gz".to_string()),
            sysctl_path: Some("/proc/sys".to_string()),
            binary_paths: vec![
                "/usr/bin".to_string(),
                "/usr/sbin".to_string(),
                "/bin".to_string(),
                "/sbin".to_string(),
            ],
            skip_domains: Vec::new(),
            only_domains: None,
            fail_on_critical: true,
            fail_on_high: false,
            verbose: false,
        }
    }
}

impl SecurityAuditor {
    /// Create new security auditor
    pub fn new(config: AuditorConfig) -> Self {
        let mut auditor = Self {
            checks: Vec::new(),
            config,
        };
        auditor.register_default_checks();
        auditor
    }
    
    /// Register default security checks
    fn register_default_checks(&mut self) {
        // Kernel hardening checks
        self.add_check(Box::new(crate::checks::ConfigHardenedUsercopy));
        self.add_check(Box::new(crate::checks::ConfigFortifySource));
        self.add_check(Box::new(crate::checks::ConfigDebugRodata));
        self.add_check(Box::new(crate::checks::ConfigDebugSetModuleRonx));
        self.add_check(Box::new(crate::checks::ConfigStrictDevmem));
        self.add_check(Box::new(crate::checks::ConfigSecureBoot));
        self.add_check(Box::new(crate::checks::KptiMitigation));
        self.add_check(Box::new(crate::checks::SpectreMeltdownMitigations));
        self.add_check(Box::new(crate::checks::SlubDebugPagePoisoning));
        self.add_check(Box::new(crate::checks::HardenedUsercopyRefcountAllocator));
        self.add_check(Box::new(crate::checks::LockdownMode));
        self.add_check(Box::new(crate::checks::ModuleSigEnforce));
        self.add_check(Box::new(crate::checks::KexecVerify));
        
        // Userspace hardening checks
        self.add_check(Box::new(crate::checks::PiePicBinaries));
        self.add_check(Box::new(crate::checks::RelroFull));
        self.add_check(Box::new(crate::checks::FortifySource2));
        self.add_check(Box::new(crate::checks::StackProtectorStrong));
        self.add_check(Box::new(crate::checks::CetShadowStack));
        self.add_check(Box::new(crate::checks::StackClashProtection));
        self.add_check(Box::new(crate::checks::HeapProtection));
        
        // Memory protection checks
        self.add_check(Box::new(crate::checks::WxEnforcement));
        self.add_check(Box::new(crate::checks::AslrFull));
        self.add_check(Box::new(crate::checks::SelinuxApparmorProfiles));
        self.add_check(Box::new(crate::checks::LandlockSandboxing));
        self.add_check(Box::new(crate::checks::SeccompBpfFilters));
        
        // Network security checks
        self.add_check(Box::new(crate::checks::NftablesDefaultDeny));
        self.add_check(Box::new(crate::checks::WireguardVpn));
        self.add_check(Box::new(crate::checks::DnsOverHttpsTls));
        self.add_check(Box::new(crate::checks::CertificatePinning));
        self.add_check(Box::new(crate::checks::FirewallRules));
        
        // Container security checks
        self.add_check(Box::new(crate::checks::RootlessContainers));
        self.add_check(Box::new(crate::checks::SeccompProfiles));
        self.add_check(Box::new(crate::checks::LandlockLsm));
        self.add_check(Box::new(crate::checks::CgroupV2Delegation));
        
        // Supply chain checks
        self.add_check(Box::new(crate::checks::ReproducibleBuilds));
        self.add_check(Box::new(crate::checks::PackageSigning));
        self.add_check(Box::new(crate::checks::SbomGeneration));
        self.add_check(Box::new(crate::checks::ReproducibleIsoBuilds));
    }
    
    /// Add a security check
    pub fn add_check(&mut self, check: Box<dyn SecurityCheck>) {
        self.checks.push(check);
    }
    
    /// Run all security checks
    pub fn run(&self) -> Result<AuditReport, SecurityAuditError> {
        let mut report = AuditReport::new();
        
        for check in &self.checks {
            // Skip if domain is in skip list
            if self.config.skip_domains.contains(&check.domain()) {
                continue;
            }
            
            // Skip if only_domains is set and this domain is not in it
            if let Some(ref only) = self.config.only_domains {
                if !only.contains(&check.domain()) {
                    continue;
                }
            }
            
            if self.config.verbose {
                eprintln!("Running check: {}", check.id());
            }
            
            match check.run(&self.config) {
                Ok(finding) => {
                    report.add_finding(finding);
                }
                Err(e) => {
                    let finding = Finding {
                        id: check.id().to_string(),
                        title: check.title().to_string(),
                        description: format!("Check failed with error: {}", e),
                        domain: check.domain(),
                        severity: check.severity(),
                        status: CheckStatus::Error,
                        evidence: e.to_string(),
                        remediation: Some("Fix the underlying issue and re-run audit".to_string()),
                        references: check.references(),
                        cwe_ids: check.cwe_ids(),
                    };
                    report.add_finding(finding);
                }
            }
        }
        
        Ok(report)
    }
    
    /// Run checks for specific domain
    pub fn run_domain(&self, domain: AuditDomain) -> Result<AuditReport, SecurityAuditError> {
        let mut config = self.config.clone();
        config.only_domains = Some(vec![domain]);
        let auditor = Self::new(config);
        auditor.run()
    }
}

/// Get current timestamp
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

/// Get hostname
fn get_hostname() -> String {
    #[cfg(feature = "std")]
    {
        std::fs::read_to_string("/etc/hostname")
            .ok()
            .and_then(|s| s.lines().next().map(|s| s.to_string()))
            .unwrap_or_else(|| "unknown".to_string())
    }
    #[cfg(not(feature = "std"))]
    {
        "unknown".to_string()
    }
}

/// Get kernel version
fn get_kernel_version() -> String {
    #[cfg(feature = "std")]
    {
        std::fs::read_to_string("/proc/version")
            .ok()
            .and_then(|s| s.lines().next().map(|s| s.to_string()))
            .unwrap_or_else(|| "unknown".to_string())
    }
    #[cfg(not(feature = "std"))]
    {
        "unknown".to_string()
    }
}

/// Generate markdown report
fn generate_markdown_report(report: &AuditReport) -> String {
    let mut md = String::new();
    
    md.push_str(&format!("# RUSTOS Security Audit Report\n\n"));
    md.push_str(&format!("**Generated:** {}\n", format_timestamp(report.timestamp)));
    md.push_str(&format!("**Hostname:** {}\n", report.hostname));
    md.push_str(&format!("**Kernel Version:** {}\n", report.kernel_version));
    md.push_str(&format!("**RUSTOS Version:** {}\n\n", report.rustos_version));
    
    // Summary
    md.push_str("## Summary\n\n");
    md.push_str(&format!("| Metric | Count |\n"));
    md.push_str(&format!("|--------|-------|\n"));
    md.push_str(&format!("| Total Checks | {} |\n", report.summary.total));
    md.push_str(&format!("| Passed | {} |\n", report.summary.passed));
    md.push_str(&format!("| Failed | {} |\n", report.summary.failed));
    md.push_str(&format!("| Warnings | {} |\n", report.summary.warnings));
    md.push_str(&format!("| Skipped | {} |\n", report.summary.skipped));
    md.push_str(&format!("| Errors | {} |\n", report.summary.errors));
    md.push_str(&format!("| Critical Failures | {} |\n", report.summary.critical_failures));
    md.push_str(&format!("| High Failures | {} |\n", report.summary.high_failures));
    md.push_str(&format!("| **Score** | **{:.1}%** |\n\n", report.summary.score));
    
    // Findings by domain
    for domain in [
        AuditDomain::KernelHardening,
        AuditDomain::UserspaceHardening,
        AuditDomain::MemoryProtection,
        AuditDomain::NetworkSecurity,
        AuditDomain::ContainerSecurity,
        AuditDomain::SupplyChain,
    ] {
        let findings = report.findings_by_domain(domain);
        if findings.is_empty() {
            continue;
        }
        
        md.push_str(&format!("## {}\n\n", domain.as_str()));
        md.push_str(&format!("| Status | Severity | Check | Title |\n"));
        md.push_str(&format!("|--------|----------|-------|-------|\n"));
        
        for finding in findings {
            let status_emoji = match finding.status {
                CheckStatus::Pass => "✅",
                CheckStatus::Fail => "❌",
                CheckStatus::Warn => "⚠️",
                CheckStatus::Skip => "⏭️",
                CheckStatus::Error => "🔴",
            };
            
            let severity_emoji = match finding.severity {
                Severity::Critical => "🔴",
                Severity::High => "🟠",
                Severity::Medium => "🟡",
                Severity::Low => "🔵",
                Severity::Info => "⚪",
            };
            
            md.push_str(&format!(
                "| {} | {} {} | {} | {} |\n",
                status_emoji,
                severity_emoji,
                finding.severity as u8,
                finding.id,
                finding.title
            ));
        }
        md.push_str("\n");
    }
    
    // Detailed findings
    md.push_str("## Detailed Findings\n\n");
    
    for finding in &report.findings {
        if finding.status.is_pass() && finding.severity == Severity::Info {
            continue; // Skip info-level passes
        }
        
        md.push_str(&format!("### {}: {}\n\n", finding.id, finding.title));
        md.push_str(&format!("**Domain:** {}  \n", finding.domain.as_str()));
        md.push_str(&format!("**Severity:** {}  \n", finding.severity as u8));
        md.push_str(&format!("**Status:** {:?}  \n\n", finding.status));
        md.push_str(&format!("**Description:** {}\n\n", finding.description));
        md.push_str(&format!("**Evidence:**\n```\n{}\n```\n\n", finding.evidence));
        
        if let Some(ref remediation) = finding.remediation {
            md.push_str(&format!("**Remediation:** {}\n\n", remediation));
        }
        
        if !finding.references.is_empty() {
            md.push_str("**References:**\n");
            for ref_ in &finding.references {
                md.push_str(&format!("- {}\n", ref_));
            }
            md.push_str("\n");
        }
        
        if !finding.cwe_ids.is_empty() {
            md.push_str("**CWE IDs:**\n");
            for cwe in &finding.cwe_ids {
                md.push_str(&format!("- {}\n", cwe));
            }
            md.push_str("\n");
        }
    }
    
    md
}

/// Format timestamp
fn format_timestamp(ts: u64) -> String {
    #[cfg(feature = "std")]
    {
        use std::time::{SystemTime, UNIX_EPOCH};
        let dt = UNIX_EPOCH + std::time::Duration::from_secs(ts);
        let datetime: std::time::SystemTime = dt;
        let elapsed = datetime.duration_since(UNIX_EPOCH).unwrap_or_default();
        let secs = elapsed.as_secs();
        
        // Simple formatting
        let days = secs / 86400;
        let hours = (secs % 86400) / 3600;
        let mins = (secs % 3600) / 60;
        let secs = secs % 60;
        
        format!("{}d {}h {}m {}s ago", days, hours, mins, secs)
    }
    #[cfg(not(feature = "std"))]
    {
        "unknown".to_string()
    }
}

/// Helper functions for checks
pub mod helpers {
    use super::*;
    
    /// Read kernel config from /proc/config.gz or /boot/config-*
    #[cfg(feature = "std")]
    pub fn read_kernel_config(path: Option<&str>) -> Result<String, SecurityAuditError> {
        let config_path = path.unwrap_or("/proc/config.gz");
        
        if config_path.ends_with(".gz") {
            use std::process::Command;
            let output = Command::new("zcat")
                .arg(config_path)
                .output()
                .map_err(|e| SecurityAuditError::KernelConfigReadError(e.to_string()))?;
            
            if !output.status.success() {
                // Try alternative locations
                for alt in &["/boot/config-$(uname -r)", "/boot/config"] {
                    if std::path::Path::new(alt).exists() {
                        return fs::read_to_string(alt)
                            .map_err(|e| SecurityAuditError::KernelConfigReadError(e.to_string()));
                    }
                }
                return Err(SecurityAuditError::KernelConfigNotFound(config_path.to_string()));
            }
            
            String::from_utf8(output.stdout)
                .map_err(|e| SecurityAuditError::KernelConfigParseError(e.to_string()))
        } else {
            fs::read_to_string(config_path)
                .map_err(|e| SecurityAuditError::KernelConfigReadError(e.to_string()))
        }
    }
    
    #[cfg(not(feature = "std"))]
    pub fn read_kernel_config(_path: Option<&str>) -> Result<String, SecurityAuditError> {
        Err(SecurityAuditError::KernelConfigNotFound("std feature required".to_string()))
    }
    
    /// Check if kernel config option is enabled
    #[cfg(feature = "std")]
    pub fn check_kernel_config(config: &str, option: &str) -> bool {
        for line in config.lines() {
            let line = line.trim();
            if line.starts_with('#') {
                continue;
            }
            if line == format!("{}={}", option, "y") || line == format!("{}={}", option, "m") {
                return true;
            }
        }
        false
    }
    
    /// Read sysctl value
    #[cfg(feature = "std")]
    pub fn read_sysctl(path: &str) -> Result<String, SecurityAuditError> {
        let full_path = format!("/proc/sys/{}", path.replace('.', "/"));
        fs::read_to_string(&full_path)
            .map(|s| s.trim().to_string())
            .map_err(|e| SecurityAuditError::SysctlReadError(e.to_string()))
    }
    
    /// Check binary hardening using checksec or readelf
    #[cfg(feature = "std")]
    pub fn check_binary_hardening(binary: &str) -> Result<BinaryHardeningInfo, SecurityAuditError> {
        use std::process::Command;
        
        let output = Command::new("readelf")
            .args(["-l", binary])
            .output()
            .map_err(|e| SecurityAuditError::BinaryCheckError(e.to_string()))?;
        
        let stdout = String::from_utf8_lossy(&output.stdout);
        
        let mut info = BinaryHardeningInfo::default();
        
        // Check for PIE/PIC
        info.pie = stdout.contains("DYNAMIC") && stdout.contains("GNU_STACK") && !stdout.contains("RWE");
        
        // Check for RELRO
        info.relro_partial = stdout.contains("GNU_RELRO");
        info.relro_full = stdout.contains("BIND_NOW");
        
        // Check for stack protector
        let output = Command::new("readelf")
            .args(["-s", binary])
            .output()
            .map_err(|e| SecurityAuditError::BinaryCheckError(e.to_string()))?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        info.stack_protector = stdout.contains("__stack_chk_fail");
        
        // Check for FORTIFY_SOURCE
        let output = Command::new("readelf")
            .args(["-s", binary])
            .output()
            .map_err(|e| SecurityAuditError::BinaryCheckError(e.to_string()))?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        info.fortify_source = stdout.contains("__chk_fail") || stdout.contains("_FORTIFY_SOURCE");
        
        // Check for CET
        let output = Command::new("readelf")
            .args(["-n", binary])
            .output()
            .map_err(|e| SecurityAuditError::BinaryCheckError(e.to_string()))?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        info.cet = stdout.contains("CET") || stdout.contains("SHSTK");
        
        Ok(info)
    }
    
    #[cfg(not(feature = "std"))]
    pub fn check_binary_hardening(_binary: &str) -> Result<BinaryHardeningInfo, SecurityAuditError> {
        Err(SecurityAuditError::BinaryCheckError("std feature required".to_string()))
    }
    
    /// Binary hardening info
    #[derive(Debug, Clone, Default, Serialize, Deserialize)]
    pub struct BinaryHardeningInfo {
        pub pie: bool,
        pub relro_partial: bool,
        pub relro_full: bool,
        pub stack_protector: bool,
        pub fortify_source: bool,
        pub cet: bool,
    }
    
    /// Create a finding helper
    pub fn make_finding(
        id: &str,
        title: &str,
        description: &str,
        domain: AuditDomain,
        severity: Severity,
        status: CheckStatus,
        evidence: &str,
        remediation: Option<String>,
        references: Vec<String>,
        cwe_ids: Vec<String>,
    ) -> Finding {
        Finding {
            id: id.to_string(),
            title: title.to_string(),
            description: description.to_string(),
            domain,
            severity,
            status,
            evidence: evidence.to_string(),
            remediation,
            references,
            cwe_ids,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_audit_report_creation() {
        let report = AuditReport::new();
        assert_eq!(report.findings.len(), 0);
        assert_eq!(report.summary.total, 0);
    }
    
    #[test]
    fn test_audit_status() {
        assert!(CheckStatus::Pass.is_pass());
        assert!(CheckStatus::Fail.is_fail());
        assert!(CheckStatus::Skip.is_skip());
        assert!(!CheckStatus::Warn.is_pass());
        assert!(!CheckStatus::Warn.is_fail());
    }
    
    #[test]
    fn test_severity_ordering() {
        assert!(Severity::Critical > Severity::High);
        assert!(Severity::High > Severity::Medium);
        assert!(Severity::Medium > Severity::Low);
        assert!(Severity::Low > Severity::Info);
    }
    
    #[test]
    fn test_audit_summary() {
        let findings = vec![
            Finding {
                id: "test1".to_string(),
                title: "Test 1".to_string(),
                description: "Test".to_string(),
                domain: AuditDomain::KernelHardening,
                severity: Severity::Critical,
                status: CheckStatus::Pass,
                evidence: "".to_string(),
                remediation: None,
                references: Vec::new(),
                cwe_ids: Vec::new(),
            },
            Finding {
                id: "test2".to_string(),
                title: "Test 2".to_string(),
                description: "Test".to_string(),
                domain: AuditDomain::KernelHardening,
                severity: Severity::High,
                status: CheckStatus::Fail,
                evidence: "".to_string(),
                remediation: None,
                references: Vec::new(),
                cwe_ids: Vec::new(),
            },
        ];
        
        let summary = AuditSummary::from_findings(&findings);
        assert_eq!(summary.total, 2);
        assert_eq!(summary.passed, 1);
        assert_eq!(summary.failed, 1);
        assert_eq!(summary.critical_failures, 0);
        assert_eq!(summary.high_failures, 1);
        assert_eq!(summary.score, 50.0);
    }
}