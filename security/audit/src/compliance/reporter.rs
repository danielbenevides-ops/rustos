use crate::common::types::*;
use crate::compliance::*;
use anyhow::Result;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

pub struct ComplianceReporter {
    output_dir: String,
}

impl ComplianceReporter {
    pub fn new(output_dir: &str) -> Self {
        Self {
            output_dir: output_dir.to_string(),
        }
    }
    
    pub fn generate_all(&self, reports: &HashMap<ComplianceFramework, ComplianceReport>) -> Result<()> {
        fs::create_dir_all(&self.output_dir)?;
        
        for (framework, report) in reports {
            let filename = format!("{}/compliance_{:?}.json", self.output_dir, framework);
            self.write_json(&filename, report)?;
            
            let filename = format!("{}/compliance_{:?}.md", self.output_dir, framework);
            self.write_markdown(&filename, report)?;
            
            let filename = format!("{}/compliance_{:?}.csv", self.output_dir, framework);
            self.write_csv(&filename, report)?;
        }
        
        // Generate summary report
        let summary_file = format!("{}/compliance_summary.json", self.output_dir);
        self.write_summary_json(&summary_file, reports)?;
        
        let summary_file = format!("{}/compliance_summary.md", self.output_dir);
        self.write_summary_markdown(&summary_file, reports)?;
        
        Ok(())
    }
    
    fn write_json(&self, path: &str, report: &ComplianceReport) -> Result<()> {
        let json = serde_json::to_string_pretty(report)?;
        fs::write(path, json)?;
        Ok(())
    }
    
    fn write_markdown(&self, path: &str, report: &ComplianceReport) -> Result<()> {
        let mut md = String::new();
        
        md.push_str(&format!("# {} Compliance Report\n\n", report.framework));
        md.push_str(&format!("**Generated:** {}\n", report.generated_at.format("%Y-%m-%d %H:%M:%S UTC")));
        md.push_str(&format!("**Score:** {:.1}%\n\n", report.summary.score));
        
        md.push_str("## Summary\n\n");
        md.push_str(&format!("- **Total Controls:** {}\n", report.summary.total_controls));
        md.push_str(&format!("- **Passed:** {}\n", report.summary.passed));
        md.push_str(&format!("- **Failed:** {}\n", report.summary.failed));
        md.push_str(&format!("- **Not Applicable:** {}\n\n", report.summary.not_applicable));
        
        md.push_str("## Control Results\n\n");
        md.push_str("| Control ID | Title | Status | Findings |\n");
        md.push_str("|------------|-------|--------|----------|\n");
        
        for control in &report.controls {
            let status_emoji = match control.status {
                ComplianceStatus::Pass => "✅",
                ComplianceStatus::Fail => "❌",
                ComplianceStatus::NotApplicable => "⚪",
                ComplianceStatus::NotChecked => "❓",
            };
            
            md.push_str(&format!(
                "| {} | {} | {} {} | {} |\n",
                control.control_id,
                control.title,
                status_emoji,
                control.status,
                control.findings.len()
            ));
        }
        
        md.push_str("\n## Failed Controls Details\n\n");
        
        for control in &report.controls {
            if control.status == ComplianceStatus::Fail {
                md.push_str(&format!("### {} - {}\n\n", control.control_id, control.title));
                md.push_str(&format!("**Evidence:**\n```\n{}\n```\n\n", control.evidence));
                
                if let Some(remediation) = &control.remediation {
                    md.push_str(&format!("**Remediation:**\n{}\n\n", remediation));
                }
            }
        }
        
        fs::write(path, md)?;
        Ok(())
    }
    
    fn write_csv(&self, path: &str, report: &ComplianceReport) -> Result<()> {
        let mut csv = String::new();
        csv.push_str("Control ID,Title,Status,Category,Severity,Findings Count,Evidence\n");
        
        for control in &report.controls {
            let evidence = control.evidence.replace('\n', " ").replace(',', ";");
            csv.push_str(&format!(
                "\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",{},\"{}\"\n",
                control.control_id,
                control.title,
                control.status,
                // We'd need to add category to ControlResult
                "Unknown",
                "Unknown",
                control.findings.len(),
                evidence
            ));
        }
        
        fs::write(path, csv)?;
        Ok(())
    }
    
    fn write_summary_json(&self, path: &str, reports: &HashMap<ComplianceFramework, ComplianceReport>) -> Result<()> {
        let mut summary = serde_json::Map::new();
        
        for (framework, report) in reports {
            let mut fw_summary = serde_json::Map::new();
            fw_summary.insert("total_controls".to_string(), serde_json::json!(report.summary.total_controls));
            fw_summary.insert("passed".to_string(), serde_json::json!(report.summary.passed));
            fw_summary.insert("failed".to_string(), serde_json::json!(report.summary.failed));
            fw_summary.insert("not_applicable".to_string(), serde_json::json!(report.summary.not_applicable));
            fw_summary.insert("score".to_string(), serde_json::json!(report.summary.score));
            summary.insert(format!("{:?}", framework), serde_json::Value::Object(fw_summary));
        }
        
        let json = serde_json::to_string_pretty(&summary)?;
        fs::write(path, json)?;
        Ok(())
    }
    
    fn write_summary_markdown(&self, path: &str, reports: &HashMap<ComplianceFramework, ComplianceReport>) -> Result<()> {
        let mut md = String::new();
        
        md.push_str("# Compliance Summary Report\n\n");
        md.push_str(&format!("**Generated:** {}\n\n", chrono::Utc::now().format("%Y-%m-%d %H:%M:%S UTC")));
        
        md.push_str("| Framework | Total Controls | Passed | Failed | N/A | Score |\n");
        md.push_str("|-----------|----------------|--------|--------|-----|-------|\n");
        
        for (framework, report) in reports {
            md.push_str(&format!(
                "| {:?} | {} | {} | {} | {} | {:.1}% |\n",
                framework,
                report.summary.total_controls,
                report.summary.passed,
                report.summary.failed,
                report.summary.not_applicable,
                report.summary.score
            ));
        }
        
        md.push_str("\n## Framework Details\n\n");
        
        for (framework, report) in reports {
            md.push_str(&format!("### {:?}\n\n", framework));
            md.push_str(&format!("**Score:** {:.1}%\n\n", report.summary.score));
            
            let failed_controls: Vec<_> = report.controls.iter()
                .filter(|c| c.status == ComplianceStatus::Fail)
                .collect();
            
            if !failed_controls.is_empty() {
                md.push_str("**Failed Controls:**\n\n");
                for control in failed_controls {
                    md.push_str(&format!("- {} - {}\n", control.control_id, control.title));
                }
            } else {
                md.push_str("All controls passed! ✅\n");
            }
            md.push_str("\n");
        }
        
        fs::write(path, md)?;
        Ok(())
    }
}