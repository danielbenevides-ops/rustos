use crate::common::types::*;
use crate::compliance::*;
use anyhow::Result;

pub struct StigFramework {
    controls: Vec<ComplianceControl>,
}

impl StigFramework {
    pub fn new() -> Self {
        let controls = vec![
            // Kernel - STIG references
            ComplianceControl {
                id: "SV-230221".to_string(),
                title: "Kernel hardening - Usercopy".to_string(),
                description: "The operating system must prevent kernel memory exposure via usercopy operations".to_string(),
                category: "Kernel".to_string(),
                check_ids: vec!["KH-001".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "SV-230222".to_string(),
                title: "Kernel hardening - KPTI".to_string(),
                description: "The operating system must implement Kernel Page Table Isolation".to_string(),
                category: "Kernel".to_string(),
                check_ids: vec!["KH-002".to_string()],
                severity: Severity::Critical,
            },
            ComplianceControl {
                id: "SV-230223".to_string(),
                title: "Kernel hardening - Lockdown".to_string(),
                description: "The operating system must enable kernel lockdown".to_string(),
                category: "Kernel".to_string(),
                check_ids: vec!["KH-003".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "SV-230224".to_string(),
                title: "Kernel hardening - Devmem".to_string(),
                description: "The operating system must restrict access to /dev/mem".to_string(),
                category: "Kernel".to_string(),
                check_ids: vec!["KH-006".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "SV-230225".to_string(),
                title: "Kernel hardening - Dmesg".to_string(),
                description: "The operating system must restrict kernel log access".to_string(),
                category: "Kernel".to_string(),
                check_ids: vec!["KH-007".to_string()],
                severity: Severity::Medium,
            },
            ComplianceControl {
                id: "SV-230226".to_string(),
                title: "Kernel hardening - Stack protector".to_string(),
                description: "The operating system must enable strong stack protection".to_string(),
                category: "Kernel".to_string(),
                check_ids: vec!["KH-010".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "SV-230227".to_string(),
                title: "SELinux - Enforcing mode".to_string(),
                description: "The operating system must run SELinux in enforcing mode".to_string(),
                category: "SELinux".to_string(),
                check_ids: vec!["KH-013".to_string(), "MP-003".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "SV-230228".to_string(),
                title: "AppArmor - Enabled".to_string(),
                description: "The operating system must have AppArmor enabled".to_string(),
                category: "AppArmor".to_string(),
                check_ids: vec!["KH-014".to_string(), "MP-004".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "SV-230229".to_string(),
                title: "Seccomp - Enabled".to_string(),
                description: "The operating system must enable seccomp".to_string(),
                category: "Seccomp".to_string(),
                check_ids: vec!["KH-016".to_string(), "MP-006".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "SV-230230".to_string(),
                title: "Module signing - Required".to_string(),
                description: "The operating system must require signed kernel modules".to_string(),
                category: "Kernel Modules".to_string(),
                check_ids: vec!["KH-018".to_string()],
                severity: Severity::High,
            },
            
            // Userspace
            ComplianceControl {
                id: "SV-230241".to_string(),
                title: "PIE - Enabled".to_string(),
                description: "All executables must be compiled as PIE".to_string(),
                category: "Compilation".to_string(),
                check_ids: vec!["UH-001".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "SV-230242".to_string(),
                title: "RELRO - Full".to_string(),
                description: "All executables must have full RELRO".to_string(),
                category: "Compilation".to_string(),
                check_ids: vec!["UH-002".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "SV-230243".to_string(),
                title: "FORTIFY_SOURCE - Enabled".to_string(),
                description: "All executables must be compiled with FORTIFY_SOURCE".to_string(),
                category: "Compilation".to_string(),
                check_ids: vec!["UH-003".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "SV-230244".to_string(),
                title: "Stack protector - Enabled".to_string(),
                description: "All executables must have stack protection".to_string(),
                category: "Compilation".to_string(),
                check_ids: vec!["UH-004".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "SV-230245".to_string(),
                title: "ASLR - Enabled".to_string(),
                description: "The operating system must enable ASLR".to_string(),
                category: "Memory".to_string(),
                check_ids: vec!["UH-008".to_string(), "MP-002".to_string()],
                severity: Severity::Critical,
            },
            
            // Memory Protection
            ComplianceControl {
                id: "SV-230251".to_string(),
                title: "W^X - Enforced".to_string(),
                description: "Memory pages must not be both writable and executable".to_string(),
                category: "Memory".to_string(),
                check_ids: vec!["MP-001".to_string()],
                severity: Severity::Critical,
            },
            ComplianceControl {
                id: "SV-230252".to_string(),
                title: "KPTI - Active".to_string(),
                description: "Kernel Page Table Isolation must be active".to_string(),
                category: "Memory".to_string(),
                check_ids: vec!["MP-008".to_string()],
                severity: Severity::Critical,
            },
            ComplianceControl {
                id: "SV-230253".to_string(),
                title: "Spectre/Meltdown - Mitigated".to_string(),
                description: "All speculative execution vulnerabilities must be mitigated".to_string(),
                category: "CPU Vulnerabilities".to_string(),
                check_ids: vec!["MP-009".to_string()],
                severity: Severity::Critical,
            },
            ComplianceControl {
                id: "SV-230254".to_string(),
                title: "Mmap min addr - Set".to_string(),
                description: "The mmap_min_addr must be set to prevent NULL pointer exploits".to_string(),
                category: "Memory".to_string(),
                check_ids: vec!["MP-011".to_string()],
                severity: Severity::Medium,
            },
            
            // Network
            ComplianceControl {
                id: "SV-230261".to_string(),
                title: "Firewall - Default deny".to_string(),
                description: "The firewall must have a default deny policy".to_string(),
                category: "Firewall".to_string(),
                check_ids: vec!["NS-001".to_string(), "NS-012".to_string()],
                severity: Severity::Critical,
            },
            ComplianceControl {
                id: "SV-230262".to_string(),
                title: "SSH - Hardened".to_string(),
                description: "SSH daemon must be hardened per STIG requirements".to_string(),
                category: "SSH".to_string(),
                check_ids: vec!["NS-005".to_string()],
                severity: Severity::Critical,
            },
            ComplianceControl {
                id: "SV-230263".to_string(),
                title: "TLS - Strong ciphers".to_string(),
                description: "System must use strong TLS ciphers".to_string(),
                category: "TLS".to_string(),
                check_ids: vec!["NS-006".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "SV-230264".to_string(),
                title: "Open ports - Minimized".to_string(),
                description: "Only required ports must be open".to_string(),
                category: "Network Services".to_string(),
                check_ids: vec!["NS-007".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "SV-230265".to_string(),
                title: "TCP/IP - Hardened".to_string(),
                description: "Kernel network parameters must be hardened".to_string(),
                category: "Network Parameters".to_string(),
                check_ids: vec!["NS-011".to_string()],
                severity: Severity::High,
            },
            
            // Container
            ComplianceControl {
                id: "SV-230271".to_string(),
                title: "Containers - Rootless".to_string(),
                description: "Containers must run rootless".to_string(),
                category: "Containers".to_string(),
                check_ids: vec!["CS-001".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "SV-230272".to_string(),
                title: "Containers - Seccomp".to_string(),
                description: "Containers must use seccomp profiles".to_string(),
                category: "Containers".to_string(),
                check_ids: vec!["CS-002".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "SV-230273".to_string(),
                title: "Containers - Cgroups v2".to_string(),
                description: "Containers must use cgroups v2".to_string(),
                category: "Containers".to_string(),
                check_ids: vec!["CS-004".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "SV-230274".to_string(),
                title: "Containers - User namespaces".to_string(),
                description: "Containers must use user namespace remapping".to_string(),
                category: "Containers".to_string(),
                check_ids: vec!["CS-005".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "SV-230275".to_string(),
                title: "Containers - Image verification".to_string(),
                description: "Container images must be verified".to_string(),
                category: "Containers".to_string(),
                check_ids: vec!["CS-006".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "SV-230276".to_string(),
                title: "Containers - Runtime hardened".to_string(),
                description: "Container runtime must be hardened".to_string(),
                category: "Containers".to_string(),
                check_ids: vec!["CS-007".to_string()],
                severity: Severity::Critical,
            },
            ComplianceControl {
                id: "SV-230277".to_string(),
                title: "Containers - Capabilities dropped".to_string(),
                description: "Containers must drop unnecessary capabilities".to_string(),
                category: "Containers".to_string(),
                check_ids: vec!["CS-008".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "SV-230278".to_string(),
                title: "Containers - Read-only rootfs".to_string(),
                description: "Containers must use read-only root filesystem".to_string(),
                category: "Containers".to_string(),
                check_ids: vec!["CS-010".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "SV-230279".to_string(),
                title: "Containers - Resource limits".to_string(),
                description: "Containers must have resource limits".to_string(),
                category: "Containers".to_string(),
                check_ids: vec!["CS-011".to_string()],
                severity: Severity::Medium,
            },
            
            // Supply Chain
            ComplianceControl {
                id: "SV-230281".to_string(),
                title: "Build - Reproducible".to_string(),
                description: "Builds must be reproducible".to_string(),
                category: "Supply Chain".to_string(),
                check_ids: vec!["SC-001".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "SV-230282".to_string(),
                title: "SBOM - Generated".to_string(),
                description: "Software Bill of Materials must be generated".to_string(),
                category: "Supply Chain".to_string(),
                check_ids: vec!["SC-002".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "SV-230283".to_string(),
                title: "Packages - Signature verified".to_string(),
                description: "Package signatures must be verified".to_string(),
                category: "Supply Chain".to_string(),
                check_ids: vec!["SC-003".to_string()],
                severity: Severity::Critical,
            },
            ComplianceControl {
                id: "SV-230284".to_string(),
                title: "CI/CD - Secured".to_string(),
                description: "CI/CD pipeline must be secured".to_string(),
                category: "Supply Chain".to_string(),
                check_ids: vec!["SC-008".to_string()],
                severity: Severity::Critical,
            },
        ];
        
        Self { controls }
    }
}

impl ComplianceFrameworkImpl for StigFramework {
    fn framework(&self) -> ComplianceFramework {
        ComplianceFramework::Stig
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
            framework: ComplianceFramework::Stig,
            generated_at: chrono::Utc::now(),
            controls: control_results,
            summary: ComplianceSummary {
                framework: ComplianceFramework::Stig,
                total_controls: total,
                passed,
                failed,
                not_applicable: na,
                score,
            },
        })
    }
}