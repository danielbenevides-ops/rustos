// JSON output is handled directly by serde_json in the OutputGenerator
// This module exists for potential future extensions

use crate::common::types::*;
use anyhow::Result;

pub fn generate_compact(report: &AuditReport) -> Result<String> {
    Ok(serde_json::to_string(report)?)
}

pub fn generate_pretty(report: &AuditReport) -> Result<String> {
    Ok(serde_json::to_string_pretty(report)?)
}

pub fn generate_summary(report: &AuditReport) -> Result<String> {
    let summary = serde_json::json!({
        "audit_id": report.id,
        "hostname": report.hostname,
        "timestamp": report.completed_at,
        "duration_ms": report.duration_ms,
        "summary": report.summary,
        "compliance": report.compliance,
    });
    Ok(serde_json::to_string_pretty(&summary)?)
}