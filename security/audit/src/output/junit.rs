use crate::common::types::*;
use anyhow::Result;

pub fn generate(report: &AuditReport) -> Result<String> {
    let mut xml = String::new();
    
    xml.push_str(r#"<?xml version="1.0" encoding="UTF-8"?>
<testsuites>
"#);
    
    let total_tests = report.summary.total_checks;
    let failures = report.summary.failed + report.summary.errors;
    let errors = report.summary.errors;
    let skipped = report.summary.skipped;
    let time = report.duration_ms as f64 / 1000.0;
    
    xml.push_str(&format!(r#"  <testsuite name="rustos-security-audit" tests="{}" failures="{}" errors="{}" skipped="{}" time="{:.3}" timestamp="{}">
    <properties>
        <property name="hostname" value="{}"/>
        <property name="os" value="{} {}"/>
        <property name="kernel" value="{}"/>
        <property name="audit_id" value="{}"/>
    </properties>
"#, 
        total_tests, failures, errors, skipped, time,
        report.started_at.format("%Y-%m-%dT%H:%M:%SZ"),
        report.hostname,
        report.os.name, report.os.version,
        report.kernel.version,
        report.id
    ));
    
    for finding in &report.findings {
        let classname = format!("{:?}", finding.category);
        let test_name = format!("{} - {}", finding.check_id, finding.title);
        
        match finding.status {
            CheckStatus::Pass => {
                xml.push_str(&format!(r#"    <testcase classname="{}" name="{}" time="0">
    </testcase>
"#, classname, test_name));
            }
            CheckStatus::Fail => {
                let evidence = finding.evidence.as_deref().unwrap_or("No evidence");
                xml.push_str(&format!(r#"    <testcase classname="{}" name="{}" time="0">
        <failure message="Check failed" type="SecurityCheckFailed"><![CDATA[
Check ID: {}
Title: {}
Severity: {:?}
Category: {:?}
Description: {}
Evidence: {}
References: {}
CVEs: {}
Compliance: {}
]]></failure>
    </testcase>
"#, 
                    classname, test_name,
                    finding.check_id,
                    finding.title,
                    finding.severity,
                    finding.category,
                    finding.description,
                    evidence,
                    finding.references.iter().map(|r| format!("{} ({})", r.title, r.url)).collect::<Vec<_>>().join("\n"),
                    finding.cve_ids.join(", "),
                    finding.compliance_refs.iter().map(|r| format!("{:?} {}", r.framework, r.control_id)).collect::<Vec<_>>().join(", ")
                ));
            }
            CheckStatus::Warn => {
                let evidence = finding.evidence.as_deref().unwrap_or("No evidence");
                xml.push_str(&format!(r#"    <testcase classname="{}" name="{}" time="0">
        <failure message="Check warning" type="SecurityCheckWarning"><![CDATA[
Check ID: {}
Title: {}
Severity: {:?}
Category: {:?}
Description: {}
Evidence: {}
]]></failure>
    </testcase>
"#, 
                    classname, test_name,
                    finding.check_id,
                    finding.title,
                    finding.severity,
                    finding.category,
                    finding.description,
                    evidence
                ));
            }
            CheckStatus::Skip => {
                xml.push_str(&format!(r#"    <testcase classname="{}" name="{}" time="0">
        <skipped message="Check skipped"/>
    </testcase>
"#, classname, test_name));
            }
            CheckStatus::Error => {
                xml.push_str(&format!(r#"    <testcase classname="{}" name="{}" time="0">
        <error message="Check error" type="SecurityCheckError"><![CDATA[
Check ID: {}
Title: {}
Description: {}
]]></error>
    </testcase>
"#, 
                    classname, test_name,
                    finding.check_id,
                    finding.title,
                    finding.description
                ));
            }
        }
    }
    
    xml.push_str(r#"  </testsuite>
</testsuites>
"#);
    
    Ok(xml)
}