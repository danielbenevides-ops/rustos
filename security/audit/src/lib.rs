//! RustOS Security Audit Framework
//! 
//! A comprehensive security auditing framework for kernel, userspace, memory,
//! network, container, and supply chain security.

pub mod common;
pub mod kernel;
pub mod userspace;
pub mod memory;
pub mod network;
pub mod container;
pub mod supply_chain;
pub mod scanner;
pub mod remediation;
pub mod cve;
pub mod compliance;

use common::{AuditContext, Finding, Severity, CheckResult, CheckMetadata};
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;

/// Type alias for a check future
pub type CheckFuture = Pin<Box<dyn Future<Output = anyhow::Result<Vec<Finding>>> + Send>>;

/// Trait for all audit checks - dyn compatible version
pub trait AuditCheck: Send + Sync {
    fn metadata(&self) -> &CheckMetadata;
    fn execute(&self, context: &AuditContext) -> CheckFuture;
}

/// Main audit orchestrator
pub struct AuditEngine {
    context: AuditContext,
    checks: HashMap<String, Box<dyn AuditCheck>>,
    remediation_db: remediation::RemediationDatabase,
    cve_db: cve::CVEDatabase,
    compliance_map: compliance::ComplianceMapper,
}

impl AuditEngine {
    pub fn new(context: AuditContext) -> Self {
        Self {
            context,
            checks: HashMap::new(),
            remediation_db: remediation::RemediationDatabase::new(),
            cve_db: cve::CVEDatabase::new(),
            compliance_map: compliance::ComplianceMapper::new(),
        }
    }

    pub fn register_check(&mut self, check: Box<dyn AuditCheck>) {
        let id = check.metadata().id.clone();
        self.checks.insert(id, check);
    }

    pub async fn run_all(&mut self) -> anyhow::Result<Vec<Finding>> {
        let mut all_findings = Vec::new();
        
        for check in self.checks.values() {
            let findings = check.execute(&self.context).await?;
            all_findings.extend(findings);
        }
        
        // Enrich findings with remediation and CVE data
        for finding in &mut all_findings {
            finding.remediation = self.remediation_db.get_remediation(&finding.check_id);
            finding.related_cves = self.cve_db.find_related(&finding.check_id);
            finding.compliance_refs = self.compliance_map.map_check(&finding.check_id);
        }
        
        Ok(all_findings)
    }

    pub async fn run_category(&mut self, category: &str) -> anyhow::Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        for check in self.checks.values() {
            if check.metadata().category.to_string() == category {
                let check_findings = check.execute(&self.context).await?;
                findings.extend(check_findings);
            }
        }
        
        for finding in &mut findings {
            finding.remediation = self.remediation_db.get_remediation(&finding.check_id);
            finding.related_cves = self.cve_db.find_related(&finding.check_id);
            finding.compliance_refs = self.compliance_map.map_check(&finding.check_id);
        }
        
        Ok(findings)
    }
}

/// Audit categories
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum AuditCategory {
    Kernel,
    Userspace,
    Memory,
    Network,
    Container,
    SupplyChain,
}

impl std::fmt::Display for AuditCategory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AuditCategory::Kernel => write!(f, "kernel"),
            AuditCategory::Userspace => write!(f, "userspace"),
            AuditCategory::Memory => write!(f, "memory"),
            AuditCategory::Network => write!(f, "network"),
            AuditCategory::Container => write!(f, "container"),
            AuditCategory::SupplyChain => write!(f, "supply-chain"),
        }
    }
}

impl std::str::FromStr for AuditCategory {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "kernel" => Ok(AuditCategory::Kernel),
            "userspace" => Ok(AuditCategory::Userspace),
            "memory" => Ok(AuditCategory::Memory),
            "network" => Ok(AuditCategory::Network),
            "container" => Ok(AuditCategory::Container),
            "supply-chain" | "supplychain" => Ok(AuditCategory::SupplyChain),
            _ => anyhow::bail!("Unknown category: {}", s),
        }
    }
}

/// Helper macro to create a check struct that implements AuditCheck
#[macro_export]
macro_rules! define_check {
    ($name:ident, $meta:expr, $exec:expr) => {
        pub struct $name;
        
        impl $crate::AuditCheck for $name {
            fn metadata(&self) -> &$crate::common::CheckMetadata {
                &$meta
            }
            
            fn execute(&self, context: &$crate::common::AuditContext) -> $crate::CheckFuture {
                Box::pin($exec(context))
            }
        }
    };
}