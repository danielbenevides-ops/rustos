use crate::common::types::*;
use crate::common::error::*;
use crate::common::utils::*;
use crate::checks;
use anyhow::Result;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Semaphore;
use tracing::{info, warn, error};
use chrono::{Utc, Duration};
use uuid::Uuid;

pub struct Scanner {
    config: AuditConfig,
    checks: Vec<Check>,
    cve_db: Option<CveDatabase>,
}

impl Scanner {
    pub fn new(config: AuditConfig) -> Self {
        let mut checks = Vec::new();
        checks::register_all_checks(&mut checks);
        
        // Filter checks based on config
        let checks: Vec<Check> = checks
            .into_iter()
            .filter(|c| config.should_run_check(&c.id, c.category))
            .collect();
        
        Self {
            config,
            checks,
            cve_db: None,
        }
    }
    
    pub fn with_cve_db(mut self, cve_db: CveDatabase) -> Self {
        self.cve_db = Some(cve_db);
        self
    }
    
    pub async fn run(&self) -> Result<AuditReport> {
        let started_at = Utc::now();
        let hostname = hostname::get()
            .map(|h| h.to_string_lossy().to_string())
            .unwrap_or_else(|_| "unknown".to_string());
        
        let os_info = get_os_info();
        let kernel_info = get_kernel_info();
        
        info!("Starting security audit on {}", hostname);
        info!("OS: {} {}", os_info.name, os_info.version);
        info!("Kernel: {}", kernel_info.version);
        info!("Running {} checks", self.checks.len());
        
        let mut context = AuditContext {
            os_info: os_info.clone(),
            kernel_info: kernel_info.clone(),
            config: self.config.clone(),
            findings: Vec::new(),
            cve_db: self.cve_db.clone(),
        };
        
        let semaphore = Arc::new(Semaphore::new(if self.config.parallel { 
            num_cpus::get() 
        } else { 
            1 
        }));
        
        let mut handles = Vec::new();
        
        for check in &self.checks {
            let check = check.clone();
            let semaphore = semaphore.clone();
            let mut context = context.clone();
            
            let handle = tokio::spawn(async move {
                let _permit = semaphore.acquire().await.unwrap();
                run_check(&check, &mut context).await
            });
            
            handles.push(handle);
        }
        
        let mut all_findings = Vec::new();
        
        for handle in handles {
            match handle.await {
                Ok(result) => {
                    match result {
                        Ok(finding) => all_findings.push(finding),
                        Err(e) => {
                            error!("Check execution failed: {}", e);
                            all_findings.push(Finding {
                                id: Uuid::new_v4(),
                                check_id: "UNKNOWN".to_string(),
                                category: CheckCategory::Compliance,
                                severity: Severity::Critical,
                                status: CheckStatus::Error,
                                title: "Check Execution Error".to_string(),
                                description: e.to_string(),
                                evidence: None,
                                remediation: None,
                                references: vec![],
                                cve_ids: vec![],
                                compliance_refs: vec![],
                                metadata: HashMap::new(),
                                timestamp: Utc::now(),
                            });
                        }
                    }
                }
                Err(e) => {
                    error!("Task join error: {}", e);
                }
            }
        }
        
        // Sort findings by severity
        all_findings.sort_by(|a, b| b.severity.cmp(&a.severity));
        
        let completed_at = Utc::now();
        let duration_ms = (completed_at - started_at).num_milliseconds() as u64;
        
        let summary = calculate_summary(&all_findings);
        let compliance = calculate_compliance(&all_findings, &self.config.compliance_frameworks);
        
        let report = AuditReport {
            id: Uuid::new_v4(),
            hostname,
            os: os_info,
            kernel: kernel_info,
            started_at,
            completed_at,
            duration_ms,
            findings: all_findings,
            summary,
            compliance,
        };
        
        info!("Audit completed in {}ms", duration_ms);
        info!("Findings: {} critical, {} high, {} medium, {} low, {} info",
            report.summary.critical_findings,
            report.summary.high_findings,
            report.summary.medium_findings,
            report.summary.low_findings,
            report.summary.info_findings);
        
        Ok(report)
    }
}

async fn run_check(check: &Check, context: &mut AuditContext) -> Result<Finding> {
    let started = std::time::Instant::now();
    
    let result = (check.run)(context);
    let elapsed = started.elapsed().as_millis() as u64;
    
    match result {
        Ok(check_result) => {
            let mut finding = Finding {
                id: Uuid::new_v4(),
                check_id: check.id.clone(),
                category: check.category,
                severity: check.severity,
                status: check_result.status,
                title: check.name.clone(),
                description: check.description.clone(),
                evidence: check_result.evidence,
                remediation: None, // Will be filled by remediation module
                references: check.references.clone(),
                cve_ids: vec![], // Will be filled by CVE module
                compliance_refs: check.compliance_refs.clone(),
                metadata: check_result.metadata,
                timestamp: Utc::now(),
            };
            
            finding.metadata.insert("execution_time_ms".to_string(), serde_json::json!(elapsed));
            
            Ok(finding)
        }
        Err(e) => {
            Ok(Finding {
                id: Uuid::new_v4(),
                check_id: check.id.clone(),
                category: check.category,
                severity: Severity::Critical,
                status: CheckStatus::Error,
                title: check.name.clone(),
                description: format!("Check execution failed: {}", e),
                evidence: None,
                remediation: None,
                references: check.references.clone(),
                cve_ids: vec![],
                compliance_refs: check.compliance_refs.clone(),
                metadata: [("error".to_string(), serde_json::json!(e.to_string())), ("execution_time_ms".to_string(), serde_json::json!(elapsed))].into(),
                timestamp: Utc::now(),
            })
        }
    }
}

fn get_kernel_info() -> KernelInfo {
    let version = get_kernel_version();
    let config = get_kernel_config();
    let cmdline = get_kernel_cmdline();
    
    KernelInfo {
        version,
        config,
        cmdline,
    }
}

fn calculate_summary(findings: &[Finding]) -> AuditSummary {
    let mut summary = AuditSummary {
        total_checks: findings.len(),
        passed: 0,
        failed: 0,
        warnings: 0,
        skipped: 0,
        errors: 0,
        critical_findings: 0,
        high_findings: 0,
        medium_findings: 0,
        low_findings: 0,
        info_findings: 0,
    };
    
    for finding in findings {
        match finding.status {
            CheckStatus::Pass => summary.passed += 1,
            CheckStatus::Fail => summary.failed += 1,
            CheckStatus::Warn => summary.warnings += 1,
            CheckStatus::Skip => summary.skipped += 1,
            CheckStatus::Error => summary.errors += 1,
        }
        
        match finding.severity {
            Severity::Critical => summary.critical_findings += 1,
            Severity::High => summary.high_findings += 1,
            Severity::Medium => summary.medium_findings += 1,
            Severity::Low => summary.low_findings += 1,
            Severity::Info => summary.info_findings += 1,
        }
    }
    
    summary
}

fn calculate_compliance(findings: &[Finding], frameworks: &[ComplianceFramework]) -> HashMap<ComplianceFramework, ComplianceSummary> {
    let mut compliance = HashMap::new();
    
    for framework in frameworks {
        let mut total = 0;
        let mut passed = 0;
        let mut failed = 0;
        let mut na = 0;
        
        for finding in findings {
            for ref_ in &finding.compliance_refs {
                if ref_.framework == *framework {
                    total += 1;
                    match finding.status {
                        CheckStatus::Pass => passed += 1,
                        CheckStatus::Fail => failed += 1,
                        CheckStatus::Skip => na += 1,
                        _ => {}
                    }
                }
            }
        }
        
        let score = if total > 0 {
            (passed as f64 / total as f64) * 100.0
        } else {
            0.0
        };
        
        compliance.insert(*framework, ComplianceSummary {
            framework: *framework,
            total_controls: total,
            passed,
            failed,
            not_applicable: na,
            score,
        });
    }
    
    compliance
}