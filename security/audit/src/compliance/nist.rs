use crate::common::types::*;
use crate::compliance::*;
use anyhow::Result;

pub struct NistFramework {
    controls: Vec<ComplianceControl>,
}

impl NistFramework {
    pub fn new() -> Self {
        let controls = vec![
            // AC - Access Control
            ComplianceControl {
                id: "AC-3".to_string(),
                title: "Access Enforcement".to_string(),
                description: "The information system enforces approved authorizations for logical access".to_string(),
                category: "Access Control".to_string(),
                check_ids: vec!["KH-013".to_string(), "KH-014".to_string(), "MP-003".to_string(), "MP-004".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "AC-6".to_string(),
                title: "Least Privilege".to_string(),
                description: "The organization employs the principle of least privilege".to_string(),
                category: "Access Control".to_string(),
                check_ids: vec!["CS-001".to_string(), "CS-008".to_string(), "CS-010".to_string()],
                severity: Severity::High,
            },
            
            // CM - Configuration Management
            ComplianceControl {
                id: "CM-2".to_string(),
                title: "Baseline Configuration".to_string(),
                description: "The organization develops and maintains a baseline configuration".to_string(),
                category: "Configuration Management".to_string(),
                check_ids: vec!["KH-001".to_string(), "KH-002".to_string(), "KH-003".to_string(), "KH-010".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "CM-6".to_string(),
                title: "Configuration Settings".to_string(),
                description: "The organization establishes and documents configuration settings".to_string(),
                category: "Configuration Management".to_string(),
                check_ids: vec!["NS-011".to_string(), "MP-011".to_string()],
                severity: Severity::Medium,
            },
            ComplianceControl {
                id: "CM-7".to_string(),
                title: "Least Functionality".to_string(),
                description: "The information system is configured to provide only essential capabilities".to_string(),
                category: "Configuration Management".to_string(),
                check_ids: vec!["NS-007".to_string(), "NS-012".to_string(), "CS-008".to_string()],
                severity: Severity::High,
            },
            
            // IA - Identification and Authentication
            ComplianceControl {
                id: "IA-2".to_string(),
                title: "Identification and Authentication (Organizational Users)".to_string(),
                description: "The information system uniquely identifies and authenticates organizational users".to_string(),
                category: "Identification and Authentication".to_string(),
                check_ids: vec!["NS-005".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "IA-5".to_string(),
                title: "Authenticator Management".to_string(),
                description: "The organization manages information system authenticators".to_string(),
                category: "Identification and Authentication".to_string(),
                check_ids: vec!["NS-005".to_string(), "SC-003".to_string()],
                severity: Severity::High,
            },
            
            // SC - System and Communications Protection
            ComplianceControl {
                id: "SC-7".to_string(),
                title: "Boundary Protection".to_string(),
                description: "The information system monitors and controls communications at the boundary".to_string(),
                category: "System and Communications Protection".to_string(),
                check_ids: vec!["NS-001".to_string(), "NS-012".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "SC-8".to_string(),
                title: "Transmission Confidentiality and Integrity".to_string(),
                description: "The information system protects confidentiality and integrity of transmitted information".to_string(),
                category: "System and Communications Protection".to_string(),
                check_ids: vec!["NS-003".to_string(), "NS-006".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "SC-13".to_string(),
                title: "Cryptographic Protection".to_string(),
                description: "The information system implements cryptographic mechanisms to prevent unauthorized disclosure".to_string(),
                category: "System and Communications Protection".to_string(),
                check_ids: vec!["NS-006".to_string(), "SC-003".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "SC-28".to_string(),
                title: "Protection of Information at Rest".to_string(),
                description: "The information system protects the confidentiality and integrity of information at rest".to_string(),
                category: "System and Communications Protection".to_string(),
                check_ids: vec!["MP-013".to_string()],
                severity: Severity::Medium,
            },
            ComplianceControl {
                id: "SC-39".to_string(),
                title: "Process Isolation".to_string(),
                description: "The information system maintains separate execution domains for each executing process".to_string(),
                category: "System and Communications Protection".to_string(),
                check_ids: vec!["MP-001".to_string(), "MP-002".to_string(), "CS-004".to_string()],
                severity: Severity::High,
            },
            
            // SI - System and Information Integrity
            ComplianceControl {
                id: "SI-3".to_string(),
                title: "Malicious Code Protection".to_string(),
                description: "The information system implements malicious code protection mechanisms".to_string(),
                category: "System and Information Integrity".to_string(),
                check_ids: vec!["KH-010".to_string(), "UH-004".to_string(), "MP-009".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "SI-4".to_string(),
                title: "Information System Monitoring".to_string(),
                description: "The organization monitors the information system for anomalous activity".to_string(),
                category: "System and Information Integrity".to_string(),
                check_ids: vec!["KH-007".to_string(), "NS-007".to_string()],
                severity: Severity::Medium,
            },
            ComplianceControl {
                id: "SI-7".to_string(),
                title: "Software, Firmware, and Information Integrity".to_string(),
                description: "The information system detects unauthorized changes to software, firmware, and information".to_string(),
                category: "System and Information Integrity".to_string(),
                check_ids: vec!["SC-002".to_string(), "SC-003".to_string(), "SC-009".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "SI-10".to_string(),
                title: "Information Input Validation".to_string(),
                description: "The information system checks the validity of information inputs".to_string(),
                category: "System and Information Integrity".to_string(),
                check_ids: vec!["KH-001".to_string(), "UH-003".to_string(), "KH-009".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "SI-16".to_string(),
                title: "Memory Protection".to_string(),
                description: "The information system implements memory protection controls".to_string(),
                category: "System and Information Integrity".to_string(),
                check_ids: vec!["MP-001".to_string(), "MP-002".to_string(), "MP-008".to_string(), "MP-009".to_string()],
                severity: Severity::Critical,
            },
            
            // SA - System and Services Acquisition
            ComplianceControl {
                id: "SA-8".to_string(),
                title: "Security and Privacy Engineering Principles".to_string(),
                description: "The organization applies security and privacy engineering principles".to_string(),
                category: "System and Services Acquisition".to_string(),
                check_ids: vec!["SC-001".to_string(), "SC-004".to_string(), "SC-005".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "SA-10".to_string(),
                title: "Developer Configuration Management".to_string(),
                description: "The organization requires developers to maintain configuration management".to_string(),
                category: "System and Services Acquisition".to_string(),
                check_ids: vec!["SC-001".to_string(), "SC-006".to_string()],
                severity: Severity::Medium,
            },
            ComplianceControl {
                id: "SA-11".to_string(),
                title: "Developer Security Testing and Evaluation".to_string(),
                description: "The organization requires developers to perform security testing".to_string(),
                category: "System and Services Acquisition".to_string(),
                check_ids: vec!["SC-010".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "SA-12".to_string(),
                title: "Supply Chain Protection".to_string(),
                description: "The organization protects against supply chain threats".to_string(),
                category: "System and Services Acquisition".to_string(),
                check_ids: vec!["SC-002".to_string(), "SC-003".to_string(), "SC-006".to_string(), "SC-007".to_string(), "SC-008".to_string()],
                severity: Severity::Critical,
            },
            
            // PL - Planning
            ComplianceControl {
                id: "PL-8".to_string(),
                title: "Security and Privacy Architectures".to_string(),
                description: "The organization develops security and privacy architectures".to_string(),
                category: "Planning".to_string(),
                check_ids: vec!["CS-009".to_string(), "NS-008".to_string()],
                severity: Severity::Medium,
            },
        ];
        
        Self { controls }
    }
}

impl ComplianceFrameworkImpl for NistFramework {
    fn framework(&self) -> ComplianceFramework {
        ComplianceFramework::Nist800_53
    }
    
    fn controls(&self) -> Vec<ComplianceControl> {
        self.controls.clone()
    }
    
    async fn generate_report(&self, findings: &[Finding]) -> Result<ComplianceReport> {
        let mut control_results = Vec::new();
        let mut passed = 0;
        let mut failed = 0;
        let mut na = 0;
        
        let findings_by_check: std::collections::HashMap<String, &Finding> = findings
            .iter()
            .map(|f| (f.check_id.clone(), f))
            .collect();
        
        for control in &self.controls {
            let mut control_passed = true;
            let mut evidence_parts = Vec::new();
            let mut finding_ids = Vec::new();
            
            for check_id in &control.check_ids {
                if let Some(finding) = findings_by_check.get(check_id) {
                    finding_ids.push(finding.id.to_string());
                    evidence_parts.push(format!("{}: {}", check_id, finding.evidence.as_deref().unwrap_or("No evidence")));
                    
                    if finding.status != CheckStatus::Pass {
                        control_passed = false;
                    }
                } else {
                    evidence_parts.push(format!("{}: NOT CHECKED", check_id));
                    control_passed = false;
                }
            }
            
            let status = if control_passed {
                ComplianceStatus::Pass
            } else {
                ComplianceStatus::Fail
            };
            
            match status {
                ComplianceStatus::Pass => passed += 1,
                ComplianceStatus::Fail => failed += 1,
                ComplianceStatus::NotApplicable => na += 1,
                ComplianceStatus::NotChecked => na += 1,
            }
            
            control_results.push(ControlResult {
                control_id: control.id.clone(),
                title: control.title.clone(),
                status,
                findings: finding_ids,
                evidence: evidence_parts.join("\n"),
                remediation: None,
            });
        }
        
        let total = self.controls.len();
        let score = if total > 0 {
            (passed as f64 / total as f64) * 100.0
        } else {
            0.0
        };
        
        Ok(ComplianceReport {
            framework: ComplianceFramework::Nist800_53,
            generated_at: chrono::Utc::now(),
            controls: control_results,
            summary: ComplianceSummary {
                framework: ComplianceFramework::Nist800_53,
                total_controls: total,
                passed,
                failed,
                not_applicable: na,
                score,
            },
        })
    }
}