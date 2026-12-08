pub mod cis;
pub mod stig;
pub mod nist;
pub mod reporter;

use crate::common::types::*;
use crate::common::error::*;
use anyhow::Result;
use std::collections::HashMap;

pub struct ComplianceManager {
    frameworks: HashMap<ComplianceFramework, Box<dyn ComplianceFrameworkImpl>>,
}

impl ComplianceManager {
    pub fn new() -> Self {
        let mut manager = Self {
            frameworks: HashMap::new(),
        };
        manager.frameworks.insert(ComplianceFramework::Cis, Box::new(cis::CisFramework::new()));
        manager.frameworks.insert(ComplianceFramework::Stig, Box::new(stig::StigFramework::new()));
        manager.frameworks.insert(ComplianceFramework::Nist800_53, Box::new(nist::NistFramework::new()));
        manager
    }
    
    pub fn get_framework(&self, framework: ComplianceFramework) -> Option<&dyn ComplianceFrameworkImpl> {
        self.frameworks.get(&framework).map(|b| b.as_ref())
    }
    
    pub async fn generate_report(&self, framework: ComplianceFramework, findings: &[Finding]) -> Result<ComplianceReport> {
        if let Some(impl_) = self.get_framework(framework) {
            impl_.generate_report(findings).await
        } else {
            Err(AuditError::Config(format!("Framework {:?} not supported", framework)).into())
        }
    }
    
    pub async fn generate_all_reports(&self, findings: &[Finding]) -> Result<HashMap<ComplianceFramework, ComplianceReport>> {
        let mut reports = HashMap::new();
        
        for (framework, impl_) in &self.frameworks {
            let report = impl_.generate_report(findings).await?;
            reports.insert(*framework, report);
        }
        
        Ok(reports)
    }
}

pub trait ComplianceFrameworkImpl: Send + Sync {
    fn framework(&self) -> ComplianceFramework;
    fn controls(&self) -> Vec<ComplianceControl>;
    async fn generate_report(&self, findings: &[Finding]) -> Result<ComplianceReport>;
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