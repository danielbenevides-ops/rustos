use crate::common::types::*;
use anyhow::Result;

pub fn generate(report: &AuditReport) -> Result<String> {
    let mut csv = String::new();
    
    // Header
    csv.push_str("Audit ID,Hostname,Started,Completed,Duration (ms),OS,Kernel\n");
    csv.push_str(&format!(
        "{},{},{},{},{},{},{}\n",
        report.id,
        report.hostname,
        report.started_at.format("%Y-%m-%d %H:%M:%S UTC"),
        report.completed_at.format("%Y-%m-%d %H:%M:%S UTC"),
        report.duration_ms,
        format!("{} {}", report.os.name, report.os.version).replace(',', ";"),
        report.kernel.version.replace(',', ";")
    ));
    csv.push_str("\n");
    
    // Summary
    csv.push_str("Summary\n");
    csv.push_str("Metric,Value\n");
    csv.push_str(&format!("Total Checks,{}\n", report.summary.total_checks));
    csv.push_str(&format!("Passed,{}\n", report.summary.passed));
    csv.push_str(&format!("Failed,{}\n", report.summary.failed));
    csv.push_str(&format!("Warnings,{}\n", report.summary.warnings));
    csv.push_str(&format!("Skipped,{}\n", report.summary.skipped));
    csv.push_str(&format!("Errors,{}\n", report.summary.errors));
    csv.push_str(&format!("Critical Findings,{}\n", report.summary.critical_findings));
    csv.push_str(&format!("High Findings,{}\n", report.summary.high_findings));
    csv.push_str(&format!("Medium Findings,{}\n", report.summary.medium_findings));
    csv.push_str(&format!("Low Findings,{}\n", report.summary.low_findings));
    csv.push_str(&format!("Info Findings,{}\n", report.summary.info_findings));
    csv.push_str("\n");
    
    // Compliance
    if !report.compliance.is_empty() {
        csv.push_str("Compliance Summary\n");
        csv.push_str("Framework,Total Controls,Passed,Failed,N/A,Score\n");
        for (framework, summary) in &report.compliance {
            csv.push_str(&format!(
                "{:?},{},{},{},{},{:.2}\n",
                framework,
                summary.total_controls,
                summary.passed,
                summary.failed,
                summary.not_applicable,
                summary.score
            ));
        }
        csv.push_str("\n");
    }
    
    // Findings
    csv.push_str("Findings\n");
    csv.push_str("Check ID,Title,Category,Severity,Status,Description,Evidence,References,CVEs,Compliance Refs,Remediation Summary,Remediation Steps,Remediation Commands,Config Changes,Reboot Required,Risk Level,Effort\n");
    
    for finding in &report.findings {
        let evidence = finding.evidence.as_deref().unwrap_or("").replace('\n', " | ").replace(',', ";");
        let description = finding.description.replace('\n', " | ").replace(',', ";");
        let references = finding.references.iter()
            .map(|r| format!("{} ({})", r.title, r.url))
            .collect::<Vec<_>>()
            .join(" | ")
            .replace(',', ";");
        let cves = finding.cve_ids.join(" | ");
        let compliance_refs = finding.compliance_refs.iter()
            .map(|r| format!("{:?} {}", r.framework, r.control_id))
            .collect::<Vec<_>>()
            .join(" | ")
            .replace(',', ";");
        
        let (rem_summary, rem_steps, rem_commands, rem_config, rem_reboot, rem_risk, rem_effort) = if let Some(rem) = &finding.remediation {
            (
                rem.summary.replace('\n', " | ").replace(',', ";"),
                rem.steps.join(" | ").replace(',', ";"),
                rem.commands.join(" | ").replace(',', ";"),
                rem.config_changes.iter()
                    .map(|c| format!("{} {}={}", c.file, c.setting, c.recommended_value))
                    .collect::<Vec<_>>()
                    .join(" | ")
                    .replace(',', ";"),
                rem.reboot_required.to_string(),
                format!("{:?}", rem.risk_level),
                format!("{:?}", rem.effort),
            )
        } else {
            (String::new(), String::new(), String::new(), String::new(), String::new(), String::new(), String::new())
        };
        
        csv.push_str(&format!(
            "\"{}\",\"{}\",\"{:?}\",\"{:?}\",\"{:?}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\"\n",
            finding.check_id,
            finding.title.replace('"', "\"\""),
            finding.category,
            finding.severity,
            finding.status,
            description,
            evidence,
            references,
            cves,
            compliance_refs,
            rem_summary,
            rem_steps,
            rem_commands,
            rem_config,
            rem_reboot,
            rem_risk,
            rem_effort
        ));
    }
    
    Ok(csv)
}