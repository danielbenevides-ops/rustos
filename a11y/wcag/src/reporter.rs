//! WCAG reporter implementation

use std::sync::Arc;
use tokio::sync::RwLock;
use a11y_core::Result;
use crate::types::{ComplianceReport, ReportFormat, ReportMetadata};
use crate::config::ReporterConfig;
use tracing::{info, debug};

/// WCAG reporter implementation
pub struct WcagReporterImpl {
    config: Arc<RwLock<ReporterConfig>>,
    running: Arc<tokio::sync::RwLock<bool>>,
}

impl WcagReporterImpl {
    /// Create a new WCAG reporter
    pub fn new() -> Self {
        Self {
            config: Arc::new(RwLock::new(ReporterConfig::default())),
            running: Arc::new(tokio::sync::RwLock::new(false)),
        }
    }
}

#[async_trait::async_trait]
impl crate::traits::WcagReporter for WcagReporterImpl {
    async fn initialize(&self, config: &ReporterConfig) -> Result<()> {
        *self.config.write().await = config.clone();
        info!("WCAG reporter initialized");
        Ok(())
    }

    async fn start(&self) -> Result<()> {
        *self.running.write().await = true;
        info!("WCAG reporter started");
        Ok(())
    }

    async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;
        info!("WCAG reporter stopped");
        Ok(())
    }

    async fn generate_report(&self, report: &ComplianceReport) -> Result<String> {
        let config = self.config.read().await;
        
        match config.format {
            ReportFormat::Json => self.generate_json(report).await,
            ReportFormat::Html => self.generate_html(report).await,
            ReportFormat::Markdown => self.generate_markdown(report).await,
            ReportFormat::Csv => self.generate_csv(report).await,
        }
    }

    async fn save_report(&self, report: &ComplianceReport, path: &str) -> Result<()> {
        let content = self.generate_report(report).await?;
        std::fs::write(path, content)?;
        info!("Report saved to: {}", path);
        Ok(())
    }

    async fn generate_json(&self, report: &ComplianceReport) -> Result<String> {
        serde_json::to_string_pretty(report)
            .map_err(|e| a11y_core::A11yError::Internal(e.to_string()))
    }

    async fn generate_html(&self, report: &ComplianceReport) -> Result<String> {
        let config = self.config.read().await;
        let include_passed = config.include_passed;
        let include_metadata = config.include_metadata;
        drop(config);

        let mut html = String::new();
        html.push_str(r#"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>WCAG Compliance Report</title>
    <style>
        body { font-family: system-ui, sans-serif; margin: 2rem; line-height: 1.6; }
        .header { border-bottom: 2px solid #333; padding-bottom: 1rem; margin-bottom: 2rem; }
        .summary { display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: 1rem; margin-bottom: 2rem; }
        .summary-card { padding: 1rem; border-radius: 8px; background: #f5f5f5; }
        .summary-card.pass { border-left: 4px solid #28a745; }
        .summary-card.fail { border-left: 4px solid #dc3545; }
        .summary-card.warn { border-left: 4px solid #ffc107; }
        .criterion { border: 1px solid #ddd; border-radius: 8px; margin-bottom: 1rem; padding: 1rem; }
        .criterion.pass { border-left: 4px solid #28a745; }
        .criterion.fail { border-left: 4px solid #dc3545; }
        .criterion.na { border-left: 4px solid #6c757d; }
        .criterion.cant-tell { border-left: 4px solid #ffc107; }
        .criterion-header { display: flex; justify-content: space-between; align-items: center; margin-bottom: 0.5rem; }
        .criterion-id { font-weight: bold; color: #333; }
        .criterion-result { padding: 0.25rem 0.5rem; border-radius: 4px; font-size: 0.875rem; }
        .result-pass { background: #d4edda; color: #155724; }
        .result-fail { background: #f8d7da; color: #721c24; }
        .result-na { background: #e2e3e5; color: #383d41; }
        .result-cant-tell { background: #fff3cd; color: #856404; }
        .evidence { margin-top: 1rem; padding: 0.5rem; background: #f8f9fa; border-radius: 4px; font-size: 0.875rem; }
        .metadata { margin-top: 2rem; padding: 1rem; background: #f8f9fa; border-radius: 8px; font-size: 0.875rem; color: #6c757d; }
    </style>
</head>
<body>
    <div class="header">
        <h1>WCAG Compliance Report</h1>
        <p>Target: "#;
        html.push_str(&format!("{:?}", report.target));
        html.push_str(r#"</p>
        <p>WCAG Version: "#);
        html.push_str(&format!("{:?}", report.version));
        html.push_str(r#"</p>
        <p>Target Level: "#);
        html.push_str(&format!("{:?}", report.target_level));
        html.push_str(r#"</p>
        <p>Generated: "#);
        html.push_str(&chrono::DateTime::from_timestamp(report.timestamp as i64, 0).map(|d| d.format("%Y-%m-%d %H:%M:%S UTC").to_string()).unwrap_or_default());
        html.push_str(r#"</p>
    </div>

    <div class="summary">
        <div class="summary-card pass">
            <h3>Passed</h3>
            <p style="font-size: 2rem; font-weight: bold;">"#);
        html.push_str(&report.summary.passed.to_string());
        html.push_str(r#"</p>
        </div>
        <div class="summary-card fail">
            <h3>Failed</h3>
            <p style="font-size: 2rem; font-weight: bold;">"#);
        html.push_str(&report.summary.failed.to_string());
        html.push_str(r#"</p>
        </div>
        <div class="summary-card warn">
            <h3>Cannot Tell</h3>
            <p style="font-size: 2rem; font-weight: bold;">"#);
        html.push_str(&report.summary.cannot_tell.to_string());
        html.push_str(r#"</p>
        </div>
        <div class="summary-card">
            <h3>Not Applicable</h3>
            <p style="font-size: 2rem; font-weight: bold;">"#);
        html.push_str(&report.summary.not_applicable.to_string());
        html.push_str(r#"</p>
        </div>
        <div class="summary-card">
            <h3>Conformance</h3>
            <p style="font-size: 2rem; font-weight: bold;">"#);
        html.push_str(&format!("{:?}", report.summary.conformance));
        html.push_str(r#"</p>
        </div>
    </div>

    <h2>Criterion Results</h2>
"#);

        for result in &report.results {
            let result_class = match result.result {
                crate::types::EvaluationResult::Pass => "pass",
                crate::types::EvaluationResult::Fail => "fail",
                crate::types::EvaluationResult::NotApplicable => "na",
                crate::types::EvaluationResult::CannotTell => "cant-tell",
            };

            let result_text = match result.result {
                crate::types::EvaluationResult::Pass => "PASS",
                crate::types::EvaluationResult::Fail => "FAIL",
                crate::types::EvaluationResult::NotApplicable => "N/A",
                crate::types::EvaluationResult::CannotTell => "CANNOT TELL",
            };

            html.push_str(&format!(r#"
    <div class="criterion {}">
        <div class="criterion-header">
            <span class="criterion-id">{}</span>
            <span class="criterion-result result-{}">{}</span>
        </div>
        <p>{}</p>
"#, result_class, result.criterion_id, result_class, result_text, result.criterion_id));

            if !result.notes.is_empty() {
                html.push_str("<ul>");
                for note in &result.notes {
                    html.push_str(&format!("<li>{}</li>", note));
                }
                html.push_str("</ul>");
            }

            if !result.evidence.is_empty() {
                html.push_str("<div class=\"evidence\"><strong>Evidence:</strong><ul>");
                for ev in &result.evidence {
                    html.push_str(&format!("<li>{}: {}</li>", ev.evidence_type, ev.description));
                }
                html.push_str("</ul></div>");
            }

            html.push_str("</div>");
        }

        if let Some(metadata) = &report.metadata {
            html.push_str(&format!(r#"
    <div class="metadata">
        <strong>Report Metadata:</strong><br>
        Tool: {}<br>
        WCAG Version: {:?}<br>
        Target Level: {:?}<br>
        Generated: {}
    </div>
"#, metadata.generated_by, metadata.wcag_version, metadata.target_level, 
chrono::DateTime::from_timestamp(metadata.generation_time as i64, 0).map(|d| d.format("%Y-%m-%d %H:%M:%S UTC").to_string()).unwrap_or_default()));
        }

        html.push_str("</body></html>");
        Ok(html)
    }

    async fn generate_markdown(&self, report: &ComplianceReport) -> Result<String> {
        let mut md = String::new();
        
        md.push_str("# WCAG Compliance Report\n\n");
        md.push_str(&format!("**Target:** {:?}\n", report.target));
        md.push_str(&format!("**WCAG Version:** {:?}\n", report.version));
        md.push_str(&format!("**Target Level:** {:?}\n", report.target_level));
        md.push_str(&format!("**Generated:** {}\n\n", chrono::DateTime::from_timestamp(report.timestamp as i64, 0).map(|d| d.format("%Y-%m-%d %H:%M:%S UTC").to_string()).unwrap_or_default()));
        
        md.push_str("## Summary\n\n");
        md.push_str(&format!("- **Total:** {}\n", report.summary.total));
        md.push_str(&format!("- **Passed:** {}\n", report.summary.passed));
        md.push_str(&format!("- **Failed:** {}\n", report.summary.failed));
        md.push_str(&format!("- **Not Applicable:** {}\n", report.summary.not_applicable));
        md.push_str(&format!("- **Cannot Tell:** {}\n", report.summary.cannot_tell));
        md.push_str(&format!("- **Conformance:** {:?}\n\n", report.summary.conformance));
        
        md.push_str("## Criterion Results\n\n");
        
        for result in &report.results {
            let status = match result.result {
                crate::types::EvaluationResult::Pass => "✅ PASS",
                crate::types::EvaluationResult::Fail => "❌ FAIL",
                crate::types::EvaluationResult::NotApplicable => "⏭️ N/A",
                crate::types::EvaluationResult::CannotTell => "⚠️ CANNOT TELL",
            };
            
            md.push_str(&format!("### {} {}\n\n", status, result.criterion_id));
            
            if !result.notes.is_empty() {
                md.push_str("**Notes:**\n");
                for note in &result.notes {
                    md.push_str(&format!("- {}\n", note));
                }
                md.push_str("\n");
            }
        }
        
        Ok(md)
    }

    async fn generate_csv(&self, report: &ComplianceReport) -> Result<String> {
        let mut csv = String::new();
        csv.push_str("Criterion ID,Result,Severity,Notes\n");
        
        for result in &report.results {
            let notes = result.notes.join("; ");
            csv.push_str(&format!("{},{},{},{}\n", 
                result.criterion_id,
                match result.result {
                    crate::types::EvaluationResult::Pass => "PASS",
                    crate::types::EvaluationResult::Fail => "FAIL",
                    crate::types::EvaluationResult::NotApplicable => "N/A",
                    crate::types::EvaluationResult::CannotTell => "CANNOT TELL",
                },
                format!("{:?}", result.severity),
                notes.replace(',', ";")
            ));
        }
        
        Ok(csv)
    }
}

impl Default for WcagReporterImpl {
    fn default() -> Self {
        Self::new()
    }
}