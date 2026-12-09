pub mod cis;
pub mod stig;
pub mod nist;
pub mod reporter;

pub use reporter::ComplianceReporter;
pub use crate::common::types::{ComplianceFramework, ComplianceSummary};

use crate::common::types::*;
use crate::common::error::*;
use anyhow::Result;
use std::collections::HashMap;
use serde::{Deserialize, Serialize};

pub struct ComplianceManager {
    cis: cis::CisFramework,
    stig: stig::StigFramework,
    nist: nist::NistFramework,
}

impl ComplianceManager {
    pub fn new() -> Self {
        Self {
            cis: cis::CisFramework::new(),
            stig: stig::StigFramework::new(),
            nist: nist::NistFramework::new(),
        }
    }
    
    pub async fn generate_report(&self, framework: ComplianceFramework, findings: &[Finding]) -> Result<ComplianceReport> {
        match framework {
            ComplianceFramework::Cis => Ok(self.cis.generate_report(findings)?),
            ComplianceFramework::Stig => Ok(self.stig.generate_report(findings)?),
            ComplianceFramework::Nist800_53 => Ok(self.nist.generate_report(findings)?),
            _ => Err(AuditError::Config(format!("Framework {:?} not supported", framework)).into()),
        }
    }
    
    pub async fn generate_all_reports(&self, findings: &[Finding]) -> Result<HashMap<ComplianceFramework, ComplianceReport>> {
        let mut reports = HashMap::new();
        
        let cis_report = self.cis.generate_report(findings)?;
        reports.insert(ComplianceFramework::Cis, cis_report);
        
        let stig_report = self.stig.generate_report(findings)?;
        reports.insert(ComplianceFramework::Stig, stig_report);
        
        let nist_report = self.nist.generate_report(findings)?;
        reports.insert(ComplianceFramework::Nist800_53, nist_report);
        
        Ok(reports)
    }
}

pub trait ComplianceFrameworkImpl: Send + Sync {
    fn framework(&self) -> ComplianceFramework;
    fn controls(&self) -> Vec<ComplianceControl>;
    fn generate_report(&self, findings: &[Finding]) -> Result<ComplianceReport>;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComplianceControl {
    pub id: String,
    pub title: String,
    pub description: String,
    pub category: String,
    pub check_ids: Vec<String>,
    pub severity: Severity,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComplianceReport {
    pub framework: ComplianceFramework,
    pub generated_at: chrono::DateTime<chrono::Utc>,
    pub controls: Vec<ControlResult>,
    pub summary: ComplianceSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ControlResult {
    pub control_id: String,
    pub title: String,
    pub status: ComplianceStatus,
    pub findings: Vec<String>, // Finding IDs
    pub evidence: String,
    pub remediation: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComplianceStatus {
    Pass,
    Fail,
    NotApplicable,
    NotChecked,
}

impl Default for ComplianceManager {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Display for ComplianceFramework {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ComplianceFramework::Cis => write!(f, "CIS"),
            ComplianceFramework::Stig => write!(f, "STIG"),
            ComplianceFramework::Nist800_53 => write!(f, "NIST 800-53"),
            ComplianceFramework::Iso27001 => write!(f, "ISO 27001"),
            ComplianceFramework::PciDss => write!(f, "PCI DSS"),
            ComplianceFramework::Hipaa => write!(f, "HIPAA"),
            ComplianceFramework::Gdpr => write!(f, "GDPR"),
        }
    }
}

impl std::fmt::Display for ComplianceStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ComplianceStatus::Pass => write!(f, "Pass"),
            ComplianceStatus::Fail => write!(f, "Fail"),
            ComplianceStatus::NotApplicable => write!(f, "Not Applicable"),
            ComplianceStatus::NotChecked => write!(f, "Not Checked"),
        }
    }
}