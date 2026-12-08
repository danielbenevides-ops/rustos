use crate::common::types::*;
use anyhow::Result;

pub fn generate(report: &AuditReport) -> Result<String> {
    let mut html = String::new();
    
    html.push_str(r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>Security Audit Report</title>
    <style>
        * { box-sizing: border-box; }
        body { font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif; line-height: 1.6; color: #333; max-width: 1200px; margin: 0 auto; padding: 20px; background: #f5f5f5; }
        .container { background: white; padding: 30px; border-radius: 8px; box-shadow: 0 2px 10px rgba(0,0,0,0.1); }
        h1 { color: #2c3e50; border-bottom: 3px solid #3498db; padding-bottom: 10px; }
        h2 { color: #34495e; margin-top: 30px; }
        h3 { color: #2c3e50; }
        .meta { display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: 15px; margin-bottom: 30px; }
        .meta-item { background: #ecf0f1; padding: 15px; border-radius: 5px; }
        .meta-label { font-weight: bold; color: #7f8c8d; font-size: 0.9em; }
        .meta-value { font-family: monospace; }
        .summary-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: 15px; margin-bottom: 30px; }
        .summary-card { background: #ecf0f1; padding: 20px; border-radius: 5px; text-align: center; }
        .summary-card.critical { background: #e74c3c; color: white; }
        .summary-card.high { background: #e67e22; color: white; }
        .summary-card.medium { background: #f39c12; color: white; }
        .summary-card.low { background: #27ae60; color: white; }
        .summary-card.info { background: #3498db; color: white; }
        .summary-card.passed { background: #27ae60; color: white; }
        .summary-card.failed { background: #e74c3c; color: white; }
        .summary-card.warn { background: #f39c12; color: white; }
        .summary-value { font-size: 2em; font-weight: bold; }
        .summary-label { font-size: 0.9em; opacity: 0.9; }
        table { width: 100%; border-collapse: collapse; margin: 20px 0; }
        th, td { padding: 12px; text-align: left; border-bottom: 1px solid #ecf0f1; }
        th { background: #34495e; color: white; }
        tr:hover { background: #f8f9fa; }
        .status { display: inline-block; padding: 4px 8px; border-radius: 4px; font-size: 0.85em; font-weight: bold; }
        .status-pass { background: #d4edda; color: #155724; }
        .status-fail { background: #f8d7da; color: #721c24; }
        .status-warn { background: #fff3cd; color: #856404; }
        .status-skip { background: #e2e3e5; color: #383d41; }
        .status-error { background: #f8d7da; color: #721c24; }
        .severity { display: inline-block; padding: 4px 8px; border-radius: 4px; font-size: 0.85em; font-weight: bold; }
        .severity-critical { background: #e74c3c; color: white; }
        .severity-high { background: #e67e22; color: white; }
        .severity-medium { background: #f39c12; color: white; }
        .severity-low { background: #27ae60; color: white; }
        .severity-info { background: #3498db; color: white; }
        .finding { margin-bottom: 30px; padding: 20px; border: 1px solid #ecf0f1; border-radius: 5px; }
        .finding-header { display: flex; justify-content: space-between; align-items: flex-start; margin-bottom: 15px; }
        .evidence { background: #f8f9fa; padding: 15px; border-radius: 5px; font-family: monospace; font-size: 0.9em; white-space: pre-wrap; overflow-x: auto; }
        .references { margin-top: 15px; }
        .references a { margin-right: 15px; }
        .remediation { background: #e8f4fd; border-left: 4px solid #3498db; padding: 15px; margin-top: 15px; border-radius: 0 5px 5px 0; }
        .remediation h4 { margin-top: 0; color: #2980b9; }
        .config-change { background: white; padding: 10px; margin: 10px 0; border-radius: 5px; border: 1px solid #d6eaf8; }
        .config-change code { background: #f8f9fa; padding: 2px 6px; border-radius: 3px; }
        .category-section { margin-top: 40px; }
        .compliance-table { font-size: 0.9em; }
        .footer { text-align: center; color: #7f8c8d; margin-top: 40px; padding-top: 20px; border-top: 1px solid #ecf0f1; }
    </style>
</head>
<body>
    <div class="container">
"#);
    
    // Header
    html.push_str(&format!(r#"
        <h1>Security Audit Report: {}</h1>
        <div class="meta">
            <div class="meta-item"><div class="meta-label">Audit ID</div><div class="meta-value">{}</div></div>
            <div class="meta-item"><div class="meta-label">Hostname</div><div class="meta-value">{}</div></div>
            <div class="meta-item"><div class="meta-label">Started</div><div class="meta-value">{}</div></div>
            <div class="meta-item"><div class="meta-label">Completed</div><div class="meta-value">{}</div></div>
            <div class="meta-item"><div class="meta-label">Duration</div><div class="meta-value">{} ms</div></div>
        </div>
    "#, 
        report.hostname, report.id, report.hostname,
        report.started_at.format("%Y-%m-%d %H:%M:%S UTC"),
        report.completed_at.format("%Y-%m-%d %H:%M:%S UTC"),
        report.duration_ms
    ));
    
    // System Info
    html.push_str(&format!(r#"
        <h2>System Information</h2>
        <div class="meta">
            <div class="meta-item"><div class="meta-label">OS</div><div class="meta-value">{} {}</div></div>
            <div class="meta-item"><div class="meta-label">Architecture</div><div class="meta-value">{}</div></div>
            <div class="meta-item"><div class="meta-label">Kernel</div><div class="meta-value">{}</div></div>
        </div>
    "#, 
        report.os.name, report.os.version, report.os.arch, report.kernel.version
    ));
    
    // Summary
    html.push_str(r#"
        <h2>Summary</h2>
        <div class="summary-grid">
    "#);
    
    html.push_str(&format!(r#"
            <div class="summary-card passed"><div class="summary-value">{}</div><div class="summary-label">Passed</div></div>
            <div class="summary-card failed"><div class="summary-value">{}</div><div class="summary-label">Failed</div></div>
            <div class="summary-card warn"><div class="summary-value">{}</div><div class="summary-label">Warnings</div></div>
            <div class="summary-card"><div class="summary-value">{}</div><div class="summary-label">Total Checks</div></div>
        </div>
        <div class="summary-grid">
            <div class="summary-card critical"><div class="summary-value">{}</div><div class="summary-label">Critical</div></div>
            <div class="summary-card high"><div class="summary-value">{}</div><div class="summary-label">High</div></div>
            <div class="summary-card medium"><div class="summary-value">{}</div><div class="summary-label">Medium</div></div>
            <div class="summary-card low"><div class="summary-value">{}</div><div class="summary-label">Low</div></div>
            <div class="summary-card info"><div class="summary-value">{}</div><div class="summary-label">Info</div></div>
        </div>
    "#,
        report.summary.passed, report.summary.failed, report.summary.warnings, report.summary.total_checks,
        report.summary.critical_findings, report.summary.high_findings,
        report.summary.medium_findings, report.summary.low_findings, report.summary.info_findings
    ));
    
    // Compliance
    if !report.compliance.is_empty() {
        html.push_str(r#"
        <h2>Compliance Summary</h2>
        <table class="compliance-table">
            <thead><tr><th>Framework</th><th>Controls</th><th>Passed</th><th>Failed</th><th>N/A</th><th>Score</th></tr></thead>
            <tbody>
        "#);
        
        for (framework, summary) in &report.compliance {
            html.push_str(&format!(r#"
                <tr>
                    <td>{:?}</td>
                    <td>{}</td>
                    <td>{}</td>
                    <td>{}</td>
                    <td>{}</td>
                    <td>{:.1}%</td>
                </tr>
            "#, framework, summary.total_controls, summary.passed, summary.failed, summary.not_applicable, summary.score));
        }
        
        html.push_str("</tbody></table>\n");
    }
    
    // Findings by Category
    html.push_str("<h2>Findings by Category</h2>\n");
    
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
                html.push_str(&format!(r#"
                    <div class="category-section">
                        <h3>{:?}</h3>
                        <table>
                            <thead><tr><th>Check ID</th><th>Title</th><th>Severity</th><th>Status</th><th>Evidence</th></tr></thead>
                            <tbody>
                "#, category));
                
                for finding in findings {
                    let evidence = finding.evidence.as_deref().unwrap_or("No evidence")
                        .lines()
                        .next()
                        .unwrap_or("No evidence")
                        .chars()
                        .take(100)
                        .collect::<String>()
                        .replace('<', "&lt;")
                        .replace('>', "&gt;");
                    
                    html.push_str(&format!(r#"
                        <tr>
                            <td><code>{}</code></td>
                            <td>{}</td>
                            <td><span class="severity severity-{:?}">{:?}</span></td>
                            <td><span class="status status-{:?}">{:?}</span></td>
                            <td>{}</td>
                        </tr>
                    "#, 
                        finding.check_id, finding.title,
                        finding.severity, finding.severity,
                        finding.status, finding.status,
                        evidence
                    ));
                }
                
                html.push_str("</tbody></table></div>\n");
            }
        }
    }
    
    // Detailed Findings
    html.push_str("<h2>Detailed Findings</h2>\n");
    
    for finding in &report.findings {
        html.push_str(&format!(r#"
            <div class="finding">
                <div class="finding-header">
                    <div>
                        <h3>{} - {}</h3>
                        <div><span class="severity severity-{:?}">{:?}</span> <span class="status status-{:?}">{:?}</span></div>
                    </div>
                </div>
                <p><strong>Category:</strong> {:?}</p>
                <p><strong>Description:</strong> {}</p>
        "#, 
            finding.check_id, finding.title,
            finding.severity, finding.severity,
            finding.status, finding.status,
            finding.category, finding.description
        ));
        
        if let Some(evidence) = &finding.evidence {
            html.push_str(&format!(r#"
                <p><strong>Evidence:</strong></p>
                <div class="evidence">{}</div>
            "#, evidence.replace('<', "&lt;").replace('>', "&gt;")));
        }
        
        if !finding.references.is_empty() {
            html.push_str("<div class=\"references\"><strong>References:</strong><br>");
            for ref_ in &finding.references {
                html.push_str(&format!("<a href=\"{}\" target=\"_blank\">{}</a> ({:?}) ", ref_.url, ref_.title, ref_.source));
            }
            html.push_str("</div>");
        }
        
        if !finding.cve_ids.is_empty() {
            html.push_str("<p><strong>CVEs:</strong> ");
            for cve in &finding.cve_ids {
                html.push_str(&format!("<code>{}</code> ", cve));
            }
            html.push_str("</p>");
        }
        
        if !finding.compliance_refs.is_empty() {
            html.push_str("<p><strong>Compliance:</strong><br>");
            for ref_ in &finding.compliance_refs {
                html.push_str(&format!("{:?} {}: {}<br>", ref_.framework, ref_.control_id, ref_.title));
            }
            html.push_str("</p>");
        }
        
        if let Some(remediation) = &finding.remediation {
            html.push_str(&format!(r#"
                <div class="remediation">
                    <h4>Remediation</h4>
                    <p>{}</p>
            "#, remediation.summary));
            
            if !remediation.steps.is_empty() {
                html.push_str("<strong>Steps:</strong><ol>");
                for step in &remediation.steps {
                    html.push_str(&format!("<li>{}</li>", step));
                }
                html.push_str("</ol>");
            }
            
            if !remediation.commands.is_empty() {
                html.push_str("<strong>Commands:</strong><pre><code>");
                for cmd in &remediation.commands {
                    html.push_str(&format!("{}\n", html_escape(cmd)));
                }
                html.push_str("</code></pre>");
            }
            
            if !remediation.config_changes.is_empty() {
                html.push_str("<strong>Configuration Changes:</strong>");
                for change in &remediation.config_changes {
                    html.push_str(&format!(r#"
                        <div class="config-change">
                            <strong>File:</strong> <code>{}</code><br>
                            <strong>Setting:</strong> <code>{}</code><br>
                    "#, change.file, change.setting));
                    
                    if let Some(current) = &change.current_value {
                        html.push_str(&format!("<strong>Current:</strong> <code>{}</code><br>", current));
                    }
                    
                    html.push_str(&format!(r#"
                            <strong>Recommended:</strong> <code>{}</code><br>
                            <strong>Description:</strong> {}
                        </div>
                    "#, change.recommended_value, change.description));
                }
            }
            
            html.push_str(&format!(r#"
                    <p><strong>Risk Level:</strong> {:?} | <strong>Effort:</strong> {:?} | <strong>Reboot Required:</strong> {}</p>
                </div>
            "#, remediation.risk_level, remediation.effort, if remediation.reboot_required { "Yes" } else { "No" }));
        }
        
        html.push_str("</div>\n");
    }
    
    // Footer
    html.push_str(r#"
        <div class="footer">
            <p>Generated by rustos-security-audit</p>
        </div>
    </div>
</body>
</html>
    "#);
    
    Ok(html)
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
     .replace('<', "&lt;")
     .replace('>', "&gt;")
     .replace('"', "&quot;")
     .replace('\'', "&#39;")
}