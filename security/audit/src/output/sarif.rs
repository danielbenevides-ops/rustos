use crate::common::types::*;
use anyhow::Result;
use serde_json::json;

pub fn generate(report: &AuditReport) -> Result<String> {
    let mut results = Vec::new();
    
    for finding in &report.findings {
        let level = match finding.severity {
            Severity::Critical => "error",
            Severity::High => "error",
            Severity::Medium => "warning",
            Severity::Low => "note",
            Severity::Info => "note",
        };
        
        let mut message = finding.description.clone();
        if let Some(evidence) = &finding.evidence {
            message.push_str(&format!("\n\nEvidence: {}", evidence));
        }
        
        let mut rule_id = finding.check_id.clone();
        let mut tags = vec![format!("{:?}", finding.category)];
        tags.extend(finding.cve_ids.clone());
        tags.extend(finding.compliance_refs.iter().map(|r| format!("{:?}-{}", r.framework, r.control_id)));
        
        let result = json!({
            "ruleId": rule_id,
            "level": level,
            "message": {
                "text": message
            },
            "locations": [{
                "physicalLocation": {
                    "artifactLocation": {
                        "uri": "system://audit",
                        "description": {
                            "text": format!("Check: {}", finding.title)
                        }
                    }
                }
            }],
            "properties": {
                "severity": format!("{:?}", finding.severity),
                "status": format!("{:?}", finding.status),
                "category": format!("{:?}", finding.category),
                "tags": tags,
                "references": finding.references.iter().map(|r| json!({
                    "title": r.title,
                    "url": r.url,
                    "source": format!("{:?}", r.source)
                })).collect::<Vec<_>>(),
                "cvss": finding.cve_ids.len(),
                "remediation": finding.remediation.as_ref().map(|rem| json!({
                    "summary": rem.summary,
                    "steps": rem.steps,
                    "commands": rem.commands,
                    "riskLevel": format!("{:?}", rem.risk_level),
                    "effort": format!("{:?}", rem.effort),
                    "rebootRequired": rem.reboot_required
                }))
            }
        });
        
        results.push(result);
    }
    
    let sarif = json!({
        "$schema": "https://schemastore.azurewebsites.net/schemas/json/sarif-2.1.0-rtm.5.json",
        "version": "2.1.0",
        "runs": [{
            "tool": {
                "driver": {
                    "name": "rustos-security-audit",
                    "version": env!("CARGO_PKG_VERSION"),
                    "informationUri": "https://github.com/rustos/security-audit",
                    "rules": report.findings.iter().map(|f| json!({
                        "id": f.check_id,
                        "name": f.title,
                        "shortDescription": {
                            "text": f.description
                        },
                        "defaultConfiguration": {
                            "level": match f.severity {
                                Severity::Critical => "error",
                                Severity::High => "error",
                                Severity::Medium => "warning",
                                Severity::Low => "note",
                                Severity::Info => "note",
                            }
                        },
                        "properties": {
                            "category": format!("{:?}", f.category),
                            "severity": format!("{:?}", f.severity)
                        }
                    })).collect::<Vec<_>>()
                }
            },
            "results": results,
            "invocations": [{
                "executionSuccessful": true,
                "startTimeUtc": report.started_at.to_rfc3339(),
                "endTimeUtc": report.completed_at.to_rfc3339(),
                "toolExecutionArguments": std::env::args().collect::<Vec<_>>()
            }]
        }]
    });
    
    Ok(serde_json::to_string_pretty(&sarif)?)
}