//! Compliance reporting (CIS, STIG, NIST, etc.)

use crate::common::*;
use anyhow::Result;
use std::collections::HashMap;
use serde::{Deserialize, Serialize};

/// Compliance framework mapper
pub struct ComplianceMapper {
    mappings: HashMap<String, Vec<ComplianceControl>>,
}

impl ComplianceMapper {
    pub fn new() -> Self {
        let mut mapper = Self {
            mappings: HashMap::new(),
        };
        mapper.populate_cis();
        mapper.populate_stig();
        mapper.populate_nist();
        mapper
    }
    
    fn populate_cis(&mut self) {
        // CIS Linux Benchmark mappings
        let cis_controls = vec![
            // Kernel hardening
            ("KERNEL-HARDENED-USERCOPY", "CIS", "3.1.1", "Ensure kernel hardening is enabled"),
            ("KERNEL-KPTI", "CIS", "3.1.2", "Ensure KPTI is enabled"),
            ("KERNEL-LOCKDOWN", "CIS", "3.1.3", "Ensure kernel lockdown is enabled"),
            ("KERNEL-MODULE-SIGNING", "CIS", "3.1.4", "Ensure module signing is enforced"),
            ("KERNEL-STRICT-DEVMEM", "CIS", "3.1.5", "Ensure strict devmem is enabled"),
            ("KERNEL-SETUID-DUMPABLE", "CIS", "3.1.6", "Ensure suid_dumpable is restricted"),
            ("KERNEL-UNPRIV-BPF", "CIS", "3.1.7", "Ensure unprivileged BPF is disabled"),
            ("KERNEL-UNPRIV-USERNS", "CIS", "3.1.8", "Ensure unprivileged user namespaces are restricted"),
            ("KERNEL-PERF-PARANOID", "CIS", "3.1.9", "Ensure perf_event_paranoid is set to 2"),
            ("KERNEL-KPTR-RESTRICT", "CIS", "3.1.10", "Ensure kptr_restrict is set to 2"),
            ("KERNEL-DMESG-RESTRICT", "CIS", "3.1.11", "Ensure dmesg_restrict is enabled"),
            ("KERNEL-SYSCTL-HARDENING", "CIS", "3.2.1", "Ensure sysctl hardening parameters are set"),
            
            // Userspace hardening
            ("USERSPACE-PIE", "CIS", "3.3.1", "Ensure PIE is enabled"),
            ("USERSPACE-RELRO", "CIS", "3.3.2", "Ensure RELRO is enabled"),
            ("USERSPACE-BIND-NOW", "CIS", "3.3.3", "Ensure BIND_NOW is enabled"),
            ("USERSPACE-FORTIFY-SOURCE", "CIS", "3.3.4", "Ensure FORTIFY_SOURCE is enabled"),
            ("USERSPACE-STACK-PROTECTOR", "CIS", "3.3.5", "Ensure stack protector is enabled"),
            ("USERSPACE-CET", "CIS", "3.3.6", "Ensure CET is enabled"),
            
            // Memory protection
            ("MEMORY-ASLR", "CIS", "3.4.1", "Ensure ASLR is enabled"),
            ("MEMORY-MMAP-MIN-ADDR", "CIS", "3.4.2", "Ensure mmap_min_addr is set"),
            ("MEMORY-SELINUX", "CIS", "3.4.3", "Ensure SELinux is enabled and enforcing"),
            ("MEMORY-APPARMOR", "CIS", "3.4.4", "Ensure AppArmor is enabled"),
            ("MEMORY-SECCOMP", "CIS", "3.4.5", "Ensure seccomp is enabled"),
            
            // Network security
            ("NETWORK-NFTABLES", "CIS", "3.5.1", "Ensure nftables is configured"),
            ("NETWORK-SSH-CONFIG", "CIS", "3.5.2", "Ensure SSH is hardened"),
            ("NETWORK-TCP-HARDENING", "CIS", "3.5.3", "Ensure TCP SYN cookies are enabled"),
            ("NETWORK-RP-FILTER", "CIS", "3.5.4", "Ensure reverse path filtering is enabled"),
            ("NETWORK-IP-FORWARDING", "CIS", "3.5.5", "Ensure IP forwarding is disabled"),
            ("NETWORK-ICMP-HARDENING", "CIS", "3.5.6", "Ensure ICMP redirects are disabled"),
            
            // Container security
            ("CONTAINER-ROOTLESS", "CIS", "3.6.1", "Ensure containers run rootless"),
            ("CONTAINER-SECCOMP-PROFILE", "CIS", "3.6.2", "Ensure containers use seccomp profiles"),
            ("CONTAINER-READONLY-ROOTFS", "CIS", "3.6.3", "Ensure containers use read-only rootfs"),
            ("CONTAINER-PRIVILEGED", "CIS", "3.6.4", "Ensure privileged containers are not used"),
            ("CONTAINER-CAPABILITIES", "CIS", "3.6.5", "Ensure containers drop all capabilities"),
            ("CONTAINER-USER-NS", "CIS", "3.6.6", "Ensure containers use user namespaces"),
            
            // Supply chain
            ("SUPPLY-CHAIN-SBOM", "CIS", "3.7.1", "Ensure SBOM is generated"),
            ("SUPPLY-CHAIN-PACKAGE-SIGNING", "CIS", "3.7.2", "Ensure packages are signed"),
            ("SUPPLY-CHAIN-DEPENDENCY", "CIS", "3.7.3", "Ensure dependencies are scanned"),
            ("SUPPLY-CHAIN-LOCKFILE", "CIS", "3.7.4", "Ensure lockfiles are used"),
            ("SUPPLY-CHAIN-PROVENANCE", "CIS", "3.7.5", "Ensure build provenance is generated"),
        ];
        
        for (check_id, framework, control_id, title) in cis_controls {
            self.mappings.entry(check_id.to_string()).or_default().push(ComplianceControl {
                framework: ComplianceFramework::CIS,
                control_id: control_id.to_string(),
                title: title.to_string(),
                url: Some(format!("https://www.cisecurity.org/benchmark/{}", control_id.to_lowercase().replace('.', "_"))),
            });
        }
    }
    
    fn populate_stig(&mut self) {
        // DISA STIG mappings (RHEL/Ubuntu STIG)
        let stig_controls = vec![
            ("KERNEL-HARDENED-USERCOPY", "STIG", "RHEL-08-010370", "Kernel must enable hardened usercopy"),
            ("KERNEL-KPTI", "STIG", "RHEL-08-010380", "Kernel must enable KPTI"),
            ("KERNEL-LOCKDOWN", "STIG", "RHEL-08-010390", "Kernel must enable lockdown mode"),
            ("KERNEL-MODULE-SIGNING", "STIG", "RHEL-08-010400", "Kernel must enforce module signing"),
            ("KERNEL-STRICT-DEVMEM", "STIG", "RHEL-08-010410", "Kernel must restrict /dev/mem"),
            ("KERNEL-SETUID-DUMPABLE", "STIG", "RHEL-08-010420", "System must restrict core dumps"),
            ("KERNEL-UNPRIV-BPF", "STIG", "RHEL-08-010430", "System must disable unprivileged BPF"),
            ("KERNEL-UNPRIV-USERNS", "STIG", "RHEL-08-010440", "System must restrict user namespaces"),
            ("KERNEL-PERF-PARANOID", "STIG", "RHEL-08-010450", "System must set perf_event_paranoid"),
            ("KERNEL-KPTR-RESTRICT", "STIG", "RHEL-08-010460", "System must set kptr_restrict"),
            ("KERNEL-DMESG-RESTRICT", "STIG", "RHEL-08-010470", "System must restrict dmesg"),
            
            ("USERSPACE-PIE", "STIG", "RHEL-08-020010", "Applications must be compiled with PIE"),
            ("USERSPACE-RELRO", "STIG", "RHEL-08-020020", "Applications must use RELRO"),
            ("USERSPACE-FORTIFY-SOURCE", "STIG", "RHEL-08-020030", "Applications must use FORTIFY_SOURCE"),
            ("USERSPACE-STACK-PROTECTOR", "STIG", "RHEL-08-020040", "Applications must use stack protector"),
            ("USERSPACE-CET", "STIG", "RHEL-08-020050", "Applications must use CET"),
            
            ("MEMORY-ASLR", "STIG", "RHEL-08-030010", "System must enable ASLR"),
            ("MEMORY-MMAP-MIN-ADDR", "STIG", "RHEL-08-030020", "System must set mmap_min_addr"),
            ("MEMORY-SELINUX", "STIG", "RHEL-08-030030", "SELinux must be enforcing"),
            ("MEMORY-APPARMOR", "STIG", "RHEL-08-030040", "AppArmor must be enabled"),
            ("MEMORY-SECCOMP", "STIG", "RHEL-08-030050", "Seccomp must be enabled"),
            
            ("NETWORK-NFTABLES", "STIG", "RHEL-08-040010", "Firewall must be configured"),
            ("NETWORK-SSH-CONFIG", "STIG", "RHEL-08-040020", "SSH must be hardened"),
            ("NETWORK-TCP-HARDENING", "STIG", "RHEL-08-040030", "TCP SYN cookies must be enabled"),
            ("NETWORK-RP-FILTER", "STIG", "RHEL-08-040040", "Reverse path filtering must be enabled"),
            ("NETWORK-IP-FORWARDING", "STIG", "RHEL-08-040050", "IP forwarding must be disabled"),
            
            ("CONTAINER-ROOTLESS", "STIG", "RHEL-08-050010", "Containers must run rootless"),
            ("CONTAINER-SECCOMP-PROFILE", "STIG", "RHEL-08-050020", "Containers must use seccomp"),
            ("CONTAINER-READONLY-ROOTFS", "STIG", "RHEL-08-050030", "Containers must use read-only rootfs"),
            ("CONTAINER-PRIVILEGED", "STIG", "RHEL-08-050040", "Containers must not be privileged"),
            ("CONTAINER-CAPABILITIES", "STIG", "RHEL-08-050050", "Containers must drop capabilities"),
            
            ("SUPPLY-CHAIN-SBOM", "STIG", "RHEL-08-060010", "SBOM must be generated"),
            ("SUPPLY-CHAIN-PACKAGE-SIGNING", "STIG", "RHEL-08-060020", "Packages must be signed"),
            ("SUPPLY-CHAIN-DEPENDENCY", "STIG", "RHEL-08-060030", "Dependencies must be scanned"),
        ];
        
        for (check_id, framework, control_id, title) in stig_controls {
            self.mappings.entry(check_id.to_string()).or_default().push(ComplianceControl {
                framework: ComplianceFramework::STIG,
                control_id: control_id.to_string(),
                title: title.to_string(),
                url: Some(format!("https://public.cyber.mil/stigs/{}", control_id.to_lowercase().replace('-', "_"))),
            });
        }
    }
    
    fn populate_nist(&mut self) {
        // NIST 800-53 mappings
        let nist_controls = vec![
            ("KERNEL-HARDENED-USERCOPY", "NIST", "CM-7", "Least Functionality"),
            ("KERNEL-KPTI", "NIST", "SC-3", "Security Function Isolation"),
            ("KERNEL-LOCKDOWN", "NIST", "SC-3", "Security Function Isolation"),
            ("KERNEL-MODULE-SIGNING", "NIST", "SI-7", "Software, Firmware, and Information Integrity"),
            ("KERNEL-STRICT-DEVMEM", "NIST", "AC-6", "Least Privilege"),
            ("KERNEL-SETUID-DUMPABLE", "NIST", "SC-28", "Protection of Information at Rest"),
            ("KERNEL-UNPRIV-BPF", "NIST", "AC-6", "Least Privilege"),
            ("KERNEL-UNPRIV-USERNS", "NIST", "AC-6", "Least Privilege"),
            
            ("USERSPACE-PIE", "NIST", "SC-3", "Security Function Isolation"),
            ("USERSPACE-RELRO", "NIST", "SI-7", "Software, Firmware, and Information Integrity"),
            ("USERSPACE-FORTIFY-SOURCE", "NIST", "SI-7", "Software, Firmware, and Information Integrity"),
            ("USERSPACE-STACK-PROTECTOR", "NIST", "SI-7", "Software, Firmware, and Information Integrity"),
            ("USERSPACE-CET", "NIST", "SI-7", "Software, Firmware, and Information Integrity"),
            
            ("MEMORY-ASLR", "NIST", "SC-3", "Security Function Isolation"),
            ("MEMORY-MMAP-MIN-ADDR", "NIST", "SC-3", "Security Function Isolation"),
            ("MEMORY-SELINUX", "NIST", "AC-3", "Access Enforcement"),
            ("MEMORY-APPARMOR", "NIST", "AC-3", "Access Enforcement"),
            ("MEMORY-SECCOMP", "NIST", "AC-6", "Least Privilege"),
            
            ("NETWORK-NFTABLES", "NIST", "SC-7", "Boundary Protection"),
            ("NETWORK-SSH-CONFIG", "NIST", "IA-2", "Identification and Authentication"),
            ("NETWORK-TCP-HARDENING", "NIST", "SC-7", "Boundary Protection"),
            ("NETWORK-RP-FILTER", "NIST", "SC-7", "Boundary Protection"),
            ("NETWORK-IP-FORWARDING", "NIST", "SC-7", "Boundary Protection"),
            
            ("CONTAINER-ROOTLESS", "NIST", "AC-6", "Least Privilege"),
            ("CONTAINER-SECCOMP-PROFILE", "NIST", "AC-6", "Least Privilege"),
            ("CONTAINER-READONLY-ROOTFS", "NIST", "SI-7", "Software, Firmware, and Information Integrity"),
            ("CONTAINER-PRIVILEGED", "NIST", "AC-6", "Least Privilege"),
            ("CONTAINER-CAPABILITIES", "NIST", "AC-6", "Least Privilege"),
            
            ("SUPPLY-CHAIN-SBOM", "NIST", "SA-10", "Developer Configuration Management"),
            ("SUPPLY-CHAIN-PACKAGE-SIGNING", "NIST", "SI-7", "Software, Firmware, and Information Integrity"),
            ("SUPPLY-CHAIN-DEPENDENCY", "NIST", "SA-11", "Developer Security Testing and Evaluation"),
            ("SUPPLY-CHAIN-LOCKFILE", "NIST", "CM-8", "Information System Component Inventory"),
            ("SUPPLY-CHAIN-PROVENANCE", "NIST", "SA-10", "Developer Configuration Management"),
        ];
        
        for (check_id, framework, control_id, title) in nist_controls {
            self.mappings.entry(check_id.to_string()).or_default().push(ComplianceControl {
                framework: ComplianceFramework::NIST,
                control_id: control_id.to_string(),
                title: title.to_string(),
                url: Some(format!("https://csrc.nist.gov/publications/detail/sp/800-53/rev-5/final")),
            });
        }
    }
    
    pub fn map_check(&self, check_id: &str) -> Vec<ComplianceReference> {
        self.mappings.get(check_id)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|c| ComplianceReference {
                framework: c.framework,
                control_id: c.control_id,
                title: c.title,
                url: c.url,
            })
            .collect()
    }
    
    pub fn get_frameworks(&self) -> Vec<ComplianceFramework> {
        let mut frameworks = std::collections::HashSet::new();
        for controls in self.mappings.values() {
            for control in controls {
                frameworks.insert(control.framework);
            }
        }
        frameworks.into_iter().collect()
    }
    
    pub fn get_controls_for_framework(&self, framework: ComplianceFramework) -> Vec<ComplianceControl> {
        let mut controls = Vec::new();
        for (check_id, mapped_controls) in &self.mappings {
            for control in mapped_controls {
                if control.framework == framework {
                    controls.push(control.clone());
                }
            }
        }
        controls
    }
}

impl Default for ComplianceMapper {
    fn default() -> Self {
        Self::new()
    }
}

/// Compliance control definition
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ComplianceControl {
    framework: ComplianceFramework,
    control_id: String,
    title: String,
    url: Option<String>,
}

/// Compliance report generator
pub struct ComplianceReporter {
    mapper: ComplianceMapper,
}

impl ComplianceReporter {
    pub fn new() -> Self {
        Self {
            mapper: ComplianceMapper::new(),
        }
    }
    
    pub fn generate_report(&self, findings: &[Finding], framework: ComplianceFramework, format: OutputFormat) -> Result<String> {
        let controls = self.mapper.get_controls_for_framework(framework);
        
        let mut control_results = Vec::new();
        
        for control in controls {
            let check_findings: Vec<_> = findings.iter()
                .filter(|f| self.mapper.mappings.get(&f.check_id)
                    .map(|m| m.iter().any(|c| c.control_id == control.control_id))
                    .unwrap_or(false))
                .collect();
            
            let passed = check_findings.iter().all(|f| f.passed);
            let severity = if check_findings.is_empty() { Severity::Info }
                else { check_findings.iter().map(|f| f.severity).max().unwrap() };
            
            control_results.push(ControlResult {
                framework,
                control_id: control.control_id,
                title: control.title,
                passed,
                severity,
                findings: check_findings.into_iter().map(|f| f.check_id.clone()).collect(),
                url: control.url,
            });
        }
        
        match format {
            OutputFormat::Json => self.format_json(&control_results),
            OutputFormat::Markdown => self.format_markdown(&control_results, framework),
            OutputFormat::Html => self.format_html(&control_results, framework),
            OutputFormat::Csv => self.format_csv(&control_results),
            _ => Err(anyhow::anyhow!("Unsupported format")),
        }
    }
    
    pub fn generate_summary(&self, findings: &[Finding]) -> ComplianceSummary {
        let frameworks = self.mapper.get_frameworks();
        let mut framework_summaries = HashMap::new();
        
        for framework in frameworks {
            let controls = self.mapper.get_controls_for_framework(framework);
            let mut passed = 0;
            let mut failed = 0;
            let mut not_applicable = 0;
            
            for control in controls {
                let check_findings: Vec<_> = findings.iter()
                    .filter(|f| self.mapper.mappings.get(&f.check_id)
                        .map(|m| m.iter().any(|c| c.control_id == control.control_id))
                        .unwrap_or(false))
                    .collect();
                
                if check_findings.is_empty() {
                    not_applicable += 1;
                } else if check_findings.iter().all(|f| f.passed) {
                    passed += 1;
                } else {
                    failed += 1;
                }
            }
            
            let total = passed + failed + not_applicable;
            let score = if total > 0 { (passed as f64 / total as f64) * 100.0 } else { 0.0 };
            
            framework_summaries.insert(framework, FrameworkSummary {
                framework,
                total_controls: total,
                passed,
                failed,
                not_applicable,
                score,
            });
        }
        
        ComplianceSummary {
            frameworks: framework_summaries,
            overall_score: framework_summaries.values().map(|f| f.score).sum::<f64>() / framework_summaries.len().max(1) as f64,
        }
    }
    
    fn format_json(&self, results: &[ControlResult]) -> Result<String> {
        Ok(serde_json::to_string_pretty(&json!({
            "framework": results.first().map(|r| r.framework),
            "generated": Utc::now(),
            "controls": results,
        }))?)
    }
    
    fn format_markdown(&self, results: &[ControlResult], framework: ComplianceFramework) -> Result<String> {
        let mut md = String::new();
        
        md.push_str(&format!("# {} Compliance Report\n\n", framework));
        md.push_str(&format!("**Generated:** {}\n\n", Utc::now().format("%Y-%m-%d %H:%M:%S UTC")));
        
        let passed = results.iter().filter(|r| r.passed).count();
        let failed = results.iter().filter(|r| !r.passed).count();
        let na = results.iter().filter(|r| r.findings.is_empty()).count();
        let score = if results.is_empty() { 0.0 } else { (passed as f64 / results.len() as f64) * 100.0 };
        
        md.push_str("## Summary\n\n");
        md.push_str(&format!("- **Total Controls:** {}\n", results.len()));
        md.push_str(&format!("- **Passed:** {}\n", passed));
        md.push_str(&format!("- **Failed:** {}\n", failed));
        md.push_str(&format!("- **Not Applicable:** {}\n", na));
        md.push_str(&format!("- **Compliance Score:** {:.1}%\n\n", score));
        
        md.push_str("## Control Details\n\n");
        
        for result in results {
            let status = if result.findings.is_empty() { "➖ N/A" } 
                else if result.passed { "✅ PASS" } 
                else { "❌ FAIL" };
            
            md.push_str(&format!("### {} {} [{}]\n\n", status, result.control_id, result.title));
            
            if !result.findings.is_empty() {
                md.push_str("**Related Checks:**\n");
                for check_id in &result.findings {
                    md.push_str(&format!("- `{}`\n", check_id));
                }
                md.push_str("\n");
            }
            
            if let Some(url) = &result.url {
                md.push_str(&format!("**Reference:** [{}]\n\n", url));
            }
        }
        
        Ok(md)
    }
    
    fn format_html(&self, results: &[ControlResult], framework: ComplianceFramework) -> Result<String> {
        let mut html = String::new();
        html.push_str("<!DOCTYPE html>\n<html>\n<head>\n<title>Compliance Report</title>\n");
        html.push_str("<style>body{font-family:sans-serif;margin:2em} .control{border:1px solid #ccc;padding:1em;margin:1em 0} .pass{background:#e8f5e9} .fail{background:#ffebee} .na{background:#f5f5f5}</style>");
        html.push_str("</head>\n<body>\n");
        html.push_str(&format!("<h1>{} Compliance Report</h1>", framework));
        
        let passed = results.iter().filter(|r| r.passed).count();
        let failed = results.iter().filter(|r| !r.passed).count();
        let score = if results.is_empty() { 0.0 } else { (passed as f64 / results.len() as f64) * 100.0 };
        
        html.push_str(&format!("<p>Generated: {}</p>", Utc::now().format("%Y-%m-%d %H:%M:%S UTC")));
        html.push_str(&format!("<p>Score: {:.1}% ({}/{} passed)</p>", score, passed, results.len()));
        
        for result in results {
            let class = if result.findings.is_empty() { "na" } else if result.passed { "pass" } else { "fail" };
            let status = if result.findings.is_empty() { "N/A" } else if result.passed { "PASS" } else { "FAIL" };
            
            html.push_str(&format!("<div class='control {}'><h3>{} {} [{}]</h3>", class, status, result.control_id, result.title));
            
            if !result.findings.is_empty() {
                html.push_str("<p><strong>Related Checks:</strong></p><ul>");
                for check_id in &result.findings {
                    html.push_str(&format!("<li><code>{}</code></li>", check_id));
                }
                html.push_str("</ul>");
            }
            
            if let Some(url) = &result.url {
                html.push_str(&format!("<p><a href='{}'>Reference</a></p>", url));
            }
            
            html.push_str("</div>");
        }
        
        html.push_str("</body>\n</html>");
        Ok(html)
    }
    
    fn format_csv(&self, results: &[ControlResult]) -> Result<String> {
        let mut csv = String::new();
        csv.push_str("framework,control_id,title,passed,severity,findings\n");
        
        for result in results {
            let findings = result.findings.join(";");
            csv.push_str(&format!("\"{}\",\"{}\",\"{}\",{},\"{}\",\"{}\"\n",
                result.framework, result.control_id, result.title, result.passed, result.severity, findings));
        }
        
        Ok(csv)
    }
}

/// Control result for compliance reporting
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ControlResult {
    framework: ComplianceFramework,
    control_id: String,
    title: String,
    passed: bool,
    severity: Severity,
    findings: Vec<String>,
    url: Option<String>,
}

/// Framework summary
#[derive(Debug, Clone, Serialize, Deserialize)]
struct FrameworkSummary {
    framework: ComplianceFramework,
    total_controls: u32,
    passed: u32,
    failed: u32,
    not_applicable: u32,
    score: f64,
}

/// Compliance summary across all frameworks
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComplianceSummary {
    pub frameworks: HashMap<ComplianceFramework, FrameworkSummary>,
    pub overall_score: f64,
}

impl Default for ComplianceReporter {
    fn default() -> Self {
        Self::new()
    }
}