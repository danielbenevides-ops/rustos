use crate::common::types::*;
use anyhow::Result;

pub fn generate(report: &AuditReport) -> Result<String> {
    let mut md = String::new();
    
    // Header
    md.push_str(&format!("# Security Audit Report: {}\n\n", report.hostname));
    md.push_str(&format!("**Audit ID:** {}\n", report.id));
    md.push_str(&format!("**Started:** {}\n", report.started_at.format("%Y-%m-%d %H:%M:%S UTC")));
    md.push_str(&format!("**Completed:** {}\n", report.completed_at.format("%Y-%m-%d %H:%M:%S UTC")));
    md.push_str(&format!("**Duration:** {} ms\n\n", report.duration_ms));
    
    // System Info
    md.push_str("## System Information\n\n");
    md.push_str(&format!("- **OS:** {} {}\n", report.os.name, report.os.version));
    md.push_str(&format!("- **Architecture:** {}\n", report.os.arch));
    if let Some(dist) = &report.os.distribution {
        md.push_str(&format!("- **Distribution:** {}\n", dist));
    }
    md.push_str(&format!("- **Kernel:** {}\n\n", report.kernel.version));
    
    // Summary
    md.push_str("## Summary\n\n");
    md.push_str(&format!("- **Total Checks:** {}\n", report.summary.total_checks));
    md.push_str(&format!("- **Passed:** {}\n", report.summary.passed));
    md.push_str(&format!("- **Failed:** {}\n", report.summary.failed));
    md.push_str(&format!("- **Warnings:** {}\n", report.summary.warnings));
    md.push_str(&format!("- **Skipped:** {}\n", report.summary.skipped));
    md.push_str(&format!("- **Errors:** {}\n\n", report.summary.errors));
    
    md.push_str("### Findings by Severity\n\n");
    md.push_str(&format!("- **Critical:** {}\n", report.summary.critical_findings));
    md.push_str(&format!("- **High:** {}\n", report.summary.high_findings));
    md.push_str(&format!("- **Medium:** {}\n", report.summary.medium_findings));
    md.push_str(&format!("- **Low:** {}\n", report.summary.low_findings));
    md.push_str(&format!("- **Info:** {}\n\n", report.summary.info_findings));
    
    // Compliance Summary
    if !report.compliance.is_empty() {
        md.push_str("## Compliance Summary\n\n");
        md.push_str("| Framework | Controls | Passed | Failed | N/A | Score |\n");
        md.push_str("|-----------|----------|--------|--------|-----|-------|\n");
        
        for (framework, summary) in &report.compliance {
            md.push_str(&format!(
                "| {:?} | {} | {} | {} | {} | {:.1}% |\n",
                framework,
                summary.total_controls,
                summary.passed,
                summary.failed,
                summary.not_applicable,
                summary.score
            ));
        }
        md.push_str("\n");
    }
    
    // Findings by Category
    md.push_str("## Findings by Category\n\n");
    
    let mut findings_by_category: std::collections::HashMap<CheckCategory, Vec<&Finding>> = std::collections::HashMap::new();
    for finding in &report.findings {
        findings_by_category.entry(finding.category).or_default().push(finding);
    }
    
    let category_order = [
        CheckCategory::KernelHardening,
        CheckCategory::UserspaceHardening,
        CheckCategory::MemoryProtection,
        CheckCategory::NetworkSecurity,
        CheckCategory::ContainerSecurity,
        CheckCategory::SupplyChain,
        CheckCategory::Compliance,
    ];
    
    for category in &category_order {
        if let Some(findings) = findings_by_category.get(category) {
            if !findings.is_empty() {
                md.push_str(&format!("### {:?}\n\n", category));
                md.push_str("| Check ID | Title | Severity | Status | Evidence |\n");
                md.push_str("|----------|-------|----------|--------|----------|\n");
                
                for finding in findings {
                    let severity_emoji = match finding.severity {
                        Severity::Critical => "🔴",
                        Severity::High => "🟠",
                        Severity::Medium => "🟡",
                        Severity::Low => "🟢",
                        Severity::Info => "🔵",
                    };
                    
                    let status_emoji = match finding.status {
                        CheckStatus::Pass => "✅",
                        CheckStatus::Fail => "❌",
                        CheckStatus::Warn => "⚠️",
                        CheckStatus::Skip => "⏭️",
                        CheckStatus::Error => "💥",
                    };
                    
                    let evidence = finding.evidence.as_deref().unwrap_or("No evidence")
                        .lines()
                        .next()
                        .unwrap_or("No evidence")
                        .chars()
                        .take(80)
                        .collect::<String>();
                    
                    md.push_str(&format!(
                        "| {} | {} | {} {} | {} {} | {} |\n",
                        finding.check_id,
                        finding.title,
                        severity_emoji,
                        finding.severity,
                        status_emoji,
                        finding.status,
                        evidence
                    ));
                }
                md.push_str("\n");
            }
        }
    }
    
    // Detailed Findings
    md.push_str("## Detailed Findings\n\n");
    
    for finding in &report.findings {
        md.push_str(&format!("### {} - {}\n\n", finding.check_id, finding.title));
        md.push_str(&format!("**Severity:** {} {}\n\n", severity_emoji(finding.severity), finding.severity));
        md.push_str(&format!("**Status:** {} {}\n\n", status_emoji(finding.status), finding.status));
        md.push_str(&format!("**Category:** {:?}\n\n", finding.category));
        md.push_str(&format!("**Description:** {}\n\n", finding.description));
        
        if let Some(evidence) = &finding.evidence {
            md.push_str("**Evidence:**\n```\n");
            md.push_str(evidence);
            md.push_str("\n```\n\n");
        }
        
        if !finding.references.is_empty() {
            md.push_str("**References:**\n");
            for ref_ in &finding.references {
                md.push_str(&format!("- [{}]({}) ({:?})\n", ref_.title, ref_.url, ref_.source));
            }
            md.push_str("\n");
        }
        
        if !finding.cve_ids.is_empty() {
            md.push_str("**Related CVEs:**\n");
            for cve in &finding.cve_ids {
                md.push_str(&format!("- [{}]\n", cve));
            }
            md.push_str("\n");
        }
        
        if !finding.compliance_refs.is_empty() {
            md.push_str("**Compliance References:**\n");
            for ref_ in &finding.compliance_refs {
                md.push_str(&format!("- {:?} {}: {}\n", ref_.framework, ref_.control_id, ref_.title));
            }
            md.push_str("\n");
        }
        
        if let Some(remediation) = &finding.remediation {
            md.push_str("**Remediation:**\n");
            md.push_str(&format!("{}\n\n", remediation.summary));
            
            if !remediation.steps.is_empty() {
                md.push_str("**Steps:**\n");
                for (i, step) in remediation.steps.iter().enumerate() {
                    md.push_str(&format!("{}. {}\n", i + 1, step));
                }
                md.push_str("\n");
            }
            
            if !remediation.commands.is_empty() {
                md.push_str("**Commands:**\n```bash\n");
                for cmd in &remediation.commands {
                    md.push_str(&format!("{}\n", cmd));
                }
                md.push_str("```\n\n");
            }
            
            if !remediation.config_changes.is_empty() {
                md.push_str("**Configuration Changes:**\n");
                for change in &remediation.config_changes {
                    md.push_str(&format!("- **File:** `{}`\n", change.file));
                    md.push_str(&format!("  - **Setting:** `{}`\n", change.setting));
                    if let Some(current) = &change.current_value {
                        md.push_str(&format!("  - **Current:** `{}`\n", current));
                    }
                    md.push_str(&format!("  - **Recommended:** `{}`\n", change.recommended_value));
                    md.push_str(&format!("  - **Description:** {}\n", change.description));
                }
                md.push_str("\n");
            }
            
            md.push_str(&format!("**Risk Level:** {:?}\n", remediation.risk_level));
            md.push_str(&format!("**Effort:** {:?}\n", remediation.effort));
            md.push_str(&format!("**Reboot Required:** {}\n\n", if remediation.reboot_required { "Yes" } else { "No" }));
        }
        
        md.push_str("---\n\n");
    }
    
    Ok(md)
}

fn severity_emoji(severity: Severity) -> &'static str {
    match severity {
        Severity::Critical => "🔴",
        Severity::High => "🟠",
        Severity::Medium => "🟡",
        Severity::Low => "🟢",
        Severity::Info => "🔵",
    }
}

fn status_emoji(status: CheckStatus) -> &'static str {
    match status {
        CheckStatus::Pass => "✅",
        CheckStatus::Fail => "❌",
        CheckStatus::Warn => "⚠️",
        CheckStatus::Skip => "⏭️",
        CheckStatus::Error => "💥",
    }
}