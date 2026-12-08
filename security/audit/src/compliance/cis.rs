use crate::common::types::*;
use crate::compliance::*;
use anyhow::Result;

pub struct CisFramework {
    controls: Vec<ComplianceControl>,
}

impl CisFramework {
    pub fn new() -> Self {
        let controls = vec![
            // Kernel Hardening
            ComplianceControl {
                id: "3.1.1".to_string(),
                title: "Ensure hardened usercopy is enabled".to_string(),
                description: "Enable CONFIG_HARDENED_USERCOPY to validate memory copies between kernel and userspace".to_string(),
                category: "Kernel Hardening".to_string(),
                check_ids: vec!["KH-001".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "3.1.2".to_string(),
                title: "Ensure KPTI is enabled".to_string(),
                description: "Enable Kernel Page Table Isolation to mitigate Meltdown vulnerability".to_string(),
                category: "Kernel Hardening".to_string(),
                check_ids: vec!["KH-002".to_string()],
                severity: Severity::Critical,
            },
            ComplianceControl {
                id: "3.1.3".to_string(),
                title: "Ensure kernel lockdown is enabled".to_string(),
                description: "Enable kernel lockdown mode to prevent root from modifying kernel code".to_string(),
                category: "Kernel Hardening".to_string(),
                check_ids: vec!["KH-003".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "3.1.4".to_string(),
                title: "Ensure strict devmem is enabled".to_string(),
                description: "Enable CONFIG_STRICT_DEVMEM to prevent userspace access to physical memory".to_string(),
                category: "Kernel Hardening".to_string(),
                check_ids: vec!["KH-006".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "3.1.5".to_string(),
                title: "Ensure dmesg restrict is enabled".to_string(),
                description: "Enable CONFIG_SECURITY_DMESG_RESTRICT to restrict dmesg access".to_string(),
                category: "Kernel Hardening".to_string(),
                check_ids: vec!["KH-007".to_string()],
                severity: Severity::Medium,
            },
            ComplianceControl {
                id: "3.1.6".to_string(),
                title: "Ensure stack protector strong is enabled".to_string(),
                description: "Enable CONFIG_STACKPROTECTOR_STRONG for kernel stack protection".to_string(),
                category: "Kernel Hardening".to_string(),
                check_ids: vec!["KH-010".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "3.1.7".to_string(),
                title: "Ensure SELinux is enabled".to_string(),
                description: "Enable SELinux in enforcing mode for mandatory access control".to_string(),
                category: "Kernel Hardening".to_string(),
                check_ids: vec!["KH-013".to_string(), "MP-003".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "3.1.8".to_string(),
                title: "Ensure AppArmor is enabled".to_string(),
                description: "Enable AppArmor for mandatory access control".to_string(),
                category: "Kernel Hardening".to_string(),
                check_ids: vec!["KH-014".to_string(), "MP-004".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "3.1.9".to_string(),
                title: "Ensure seccomp is enabled".to_string(),
                description: "Enable seccomp syscall filtering".to_string(),
                category: "Kernel Hardening".to_string(),
                check_ids: vec!["KH-016".to_string(), "MP-006".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "3.1.10".to_string(),
                title: "Ensure module signature verification is enabled".to_string(),
                description: "Enable module signature verification to prevent unsigned module loading".to_string(),
                category: "Kernel Hardening".to_string(),
                check_ids: vec!["KH-018".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "3.1.11".to_string(),
                title: "Ensure KASLR is enabled".to_string(),
                description: "Enable Kernel Address Space Layout Randomization".to_string(),
                category: "Kernel Hardening".to_string(),
                check_ids: vec!["KH-020".to_string()],
                severity: Severity::Critical,
            },
            
            // Userspace Hardening
            ComplianceControl {
                id: "3.2.1".to_string(),
                title: "Ensure PIE is enabled for all binaries".to_string(),
                description: "Enable Position Independent Executable compilation for ASLR effectiveness".to_string(),
                category: "Userspace Hardening".to_string(),
                check_ids: vec!["UH-001".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "3.2.2".to_string(),
                title: "Ensure RELRO is enabled".to_string(),
                description: "Enable full RELRO (Read-Only Relocations) protection".to_string(),
                category: "Userspace Hardening".to_string(),
                check_ids: vec!["UH-002".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "3.2.3".to_string(),
                title: "Ensure FORTIFY_SOURCE is enabled".to_string(),
                description: "Enable FORTIFY_SOURCE for buffer overflow protection".to_string(),
                category: "Userspace Hardening".to_string(),
                check_ids: vec!["UH-003".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "3.2.4".to_string(),
                title: "Ensure stack protector is enabled".to_string(),
                description: "Enable stack smashing protector (SSP)".to_string(),
                category: "Userspace Hardening".to_string(),
                check_ids: vec!["UH-004".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "3.2.5".to_string(),
                title: "Ensure NX bit is enabled".to_string(),
                description: "Ensure No-Execute bit is enforced for stack and heap".to_string(),
                category: "Userspace Hardening".to_string(),
                check_ids: vec!["UH-007".to_string()],
                severity: Severity::Critical,
            },
            ComplianceControl {
                id: "3.2.6".to_string(),
                title: "Ensure ASLR is enabled".to_string(),
                description: "Enable Address Space Layout Randomization with full entropy".to_string(),
                category: "Userspace Hardening".to_string(),
                check_ids: vec!["UH-008".to_string(), "MP-002".to_string()],
                severity: Severity::Critical,
            },
            ComplianceControl {
                id: "3.2.7".to_string(),
                title: "Ensure binary hardening is applied".to_string(),
                description: "Comprehensive binary hardening verification".to_string(),
                category: "Userspace Hardening".to_string(),
                check_ids: vec!["UH-010".to_string()],
                severity: Severity::High,
            },
            
            // Memory Protection
            ComplianceControl {
                id: "3.3.1".to_string(),
                title: "Ensure W^X is enforced".to_string(),
                description: "Verify Write XOR Execute memory protection".to_string(),
                category: "Memory Protection".to_string(),
                check_ids: vec!["MP-001".to_string()],
                severity: Severity::Critical,
            },
            ComplianceControl {
                id: "3.3.2".to_string(),
                title: "Ensure ASLR is fully enabled".to_string(),
                description: "Comprehensive ASLR verification".to_string(),
                category: "Memory Protection".to_string(),
                check_ids: vec!["MP-002".to_string()],
                severity: Severity::Critical,
            },
            ComplianceControl {
                id: "3.3.3".to_string(),
                title: "Ensure SELinux is enforcing".to_string(),
                description: "Verify SELinux is in enforcing mode".to_string(),
                category: "Memory Protection".to_string(),
                check_ids: vec!["MP-003".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "3.3.4".to_string(),
                title: "Ensure AppArmor is enabled".to_string(),
                description: "Verify AppArmor is active with profiles enforced".to_string(),
                category: "Memory Protection".to_string(),
                check_ids: vec!["MP-004".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "3.3.5".to_string(),
                title: "Ensure seccomp is used by services".to_string(),
                description: "Verify critical services use seccomp filters".to_string(),
                category: "Memory Protection".to_string(),
                check_ids: vec!["MP-006".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "3.3.6".to_string(),
                title: "Ensure KPTI is active".to_string(),
                description: "Verify Kernel Page Table Isolation is active".to_string(),
                category: "Memory Protection".to_string(),
                check_ids: vec!["MP-008".to_string()],
                severity: Severity::Critical,
            },
            ComplianceControl {
                id: "3.3.7".to_string(),
                title: "Ensure Spectre/Meltdown mitigations are active".to_string(),
                description: "Verify all speculative execution mitigations are enabled".to_string(),
                category: "Memory Protection".to_string(),
                check_ids: vec!["MP-009".to_string()],
                severity: Severity::Critical,
            },
            ComplianceControl {
                id: "3.3.8".to_string(),
                title: "Ensure mmap_min_addr is set".to_string(),
                description: "Set vm.mmap_min_addr to prevent NULL pointer dereference exploits".to_string(),
                category: "Memory Protection".to_string(),
                check_ids: vec!["MP-011".to_string()],
                severity: Severity::Medium,
            },
            
            // Network Security
            ComplianceControl {
                id: "3.4.1".to_string(),
                title: "Ensure nftables is configured".to_string(),
                description: "Configure nftables firewall with default deny policy".to_string(),
                category: "Network Security".to_string(),
                check_ids: vec!["NS-001".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "3.4.2".to_string(),
                title: "Ensure SSH is hardened".to_string(),
                description: "Hardened SSH daemon configuration".to_string(),
                category: "Network Security".to_string(),
                check_ids: vec!["NS-005".to_string()],
                severity: Severity::Critical,
            },
            ComplianceControl {
                id: "3.4.3".to_string(),
                title: "Ensure TLS is properly configured".to_string(),
                description: "System-wide TLS configuration with strong ciphers".to_string(),
                category: "Network Security".to_string(),
                check_ids: vec!["NS-006".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "3.4.4".to_string(),
                title: "Ensure only required ports are open".to_string(),
                description: "Minimize attack surface by closing unnecessary ports".to_string(),
                category: "Network Security".to_string(),
                check_ids: vec!["NS-007".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "3.4.5".to_string(),
                title: "Ensure TCP/IP stack is hardened".to_string(),
                description: "Harden kernel network parameters".to_string(),
                category: "Network Security".to_string(),
                check_ids: vec!["NS-011".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "3.4.6".to_string(),
                title: "Ensure default deny firewall policy".to_string(),
                description: "Firewall default policy should be deny".to_string(),
                category: "Network Security".to_string(),
                check_ids: vec!["NS-012".to_string()],
                severity: Severity::Critical,
            },
            
            // Container Security
            ComplianceControl {
                id: "3.5.1".to_string(),
                title: "Ensure rootless containers are used".to_string(),
                description: "Run containers without root privileges".to_string(),
                category: "Container Security".to_string(),
                check_ids: vec!["CS-001".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "3.5.2".to_string(),
                title: "Ensure seccomp profiles are used".to_string(),
                description: "Apply seccomp profiles to containers".to_string(),
                category: "Container Security".to_string(),
                check_ids: vec!["CS-002".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "3.5.3".to_string(),
                title: "Ensure cgroups v2 is used".to_string(),
                description: "Use cgroups v2 unified hierarchy for resource control".to_string(),
                category: "Container Security".to_string(),
                check_ids: vec!["CS-004".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "3.5.4".to_string(),
                title: "Ensure user namespace remapping is enabled".to_string(),
                description: "Enable user namespace remapping for containers".to_string(),
                category: "Container Security".to_string(),
                check_ids: vec!["CS-005".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "3.5.5".to_string(),
                title: "Ensure image verification is enabled".to_string(),
                description: "Verify container image signatures".to_string(),
                category: "Container Security".to_string(),
                check_ids: vec!["CS-006".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "3.5.6".to_string(),
                title: "Ensure container runtime is hardened".to_string(),
                description: "Hardened container runtime configuration".to_string(),
                category: "Container Security".to_string(),
                check_ids: vec!["CS-007".to_string()],
                severity: Severity::Critical,
            },
            ComplianceControl {
                id: "3.5.7".to_string(),
                title: "Ensure minimal capabilities are used".to_string(),
                description: "Drop unnecessary capabilities in containers".to_string(),
                category: "Container Security".to_string(),
                check_ids: vec!["CS-008".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "3.5.8".to_string(),
                title: "Ensure read-only root filesystem".to_string(),
                description: "Run containers with read-only root filesystem".to_string(),
                category: "Container Security".to_string(),
                check_ids: vec!["CS-010".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "3.5.9".to_string(),
                title: "Ensure resource limits are set".to_string(),
                description: "Set CPU, memory, and I/O limits for containers".to_string(),
                category: "Container Security".to_string(),
                check_ids: vec!["CS-011".to_string()],
                severity: Severity::Medium,
            },
            
            // Supply Chain
            ComplianceControl {
                id: "3.6.1".to_string(),
                title: "Ensure reproducible builds".to_string(),
                description: "Verify build reproducibility".to_string(),
                category: "Supply Chain".to_string(),
                check_ids: vec!["SC-001".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "3.6.2".to_string(),
                title: "Ensure SBOM is generated".to_string(),
                description: "Generate Software Bill of Materials for artifacts".to_string(),
                category: "Supply Chain".to_string(),
                check_ids: vec!["SC-002".to_string()],
                severity: Severity::High,
            },
            ComplianceControl {
                id: "3.6.3".to_string(),
                title: "Ensure package verification is enabled".to_string(),
                description: "Verify package signatures during installation".to_string(),
                category: "Supply Chain".to_string(),
                check_ids: vec!["SC-003".to_string()],
                severity: Severity::Critical,
            },
            ComplianceControl {
                id: "3.6.4".to_string(),
                title: "Ensure CI/CD pipeline is secured".to_string(),
                description: "Secure CI/CD pipeline with least privilege and secret scanning".to_string(),
                category: "Supply Chain".to_string(),
                check_ids: vec!["SC-008".to_string()],
                severity: Severity::Critical,
            },
        ];
        
        Self { controls }
    }
}

impl ComplianceFrameworkImpl for CisFramework {
    fn framework(&self) -> ComplianceFramework {
        ComplianceFramework::Cis
    }
    
    fn controls(&self) -> Vec<ComplianceControl> {
        self.controls.clone()
    }
    
    async fn generate_report(&self, findings: &[Finding]) -> Result<ComplianceReport> {
        let mut control_results = Vec::new();
        let mut passed = 0;
        let mut failed = 0;
        let mut na = 0;
        
        // Build finding lookup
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
                remediation: None, // Could be populated from remediation engine
            });
        }
        
        let total = self.controls.len();
        let score = if total > 0 {
            (passed as f64 / total as f64) * 100.0
        } else {
            0.0
        };
        
        Ok(ComplianceReport {
            framework: ComplianceFramework::Cis,
            generated_at: chrono::Utc::now(),
            controls: control_results,
            summary: ComplianceSummary {
                framework: ComplianceFramework::Cis,
                total_controls: total,
                passed,
                failed,
                not_applicable: na,
                score,
            },
        })
    }
}