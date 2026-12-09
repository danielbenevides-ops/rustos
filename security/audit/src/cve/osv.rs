use crate::common::types::*;
use crate::common::error::*;
use anyhow::Result;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc, Duration};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct OsvResponse {
    vulns: Vec<OsvVuln>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct OsvVuln {
    id: String,
    summary: Option<String>,
    details: Option<String>,
    aliases: Vec<String>,
    affected: Vec<OsvAffected>,
    references: Vec<OsvReference>,
    published: Option<String>,
    modified: Option<String>,
    severity: Option<Vec<OsvSeverity>>,
    database_specific: Option<OsvDatabaseSpecific>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct OsvAffected {
    package: OsvPackage,
    ranges: Vec<OsvRange>,
    versions: Vec<String>,
    database_specific: Option<OsvDatabaseSpecific>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct OsvPackage {
    name: String,
    ecosystem: String,
    purl: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct OsvRange {
    #[serde(rename = "type")]
    range_type: String,
    events: Vec<OsvEvent>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct OsvEvent {
    introduced: Option<String>,
    fixed: Option<String>,
    last_affected: Option<String>,
    limit: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct OsvReference {
    #[serde(rename = "type")]
    ref_type: Option<String>,
    url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct OsvSeverity {
    #[serde(rename = "type")]
    severity_type: String,
    score: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct OsvDatabaseSpecific {
    severity: Option<String>,
    cvss: Option<OsvCvss>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct OsvCvss {
    score: f64,
    vector: String,
}

pub struct OsvClient {
    client: Client,
    base_url: String,
}

impl OsvClient {
    pub fn new() -> Self {
        Self {
            client: Client::new(),
            base_url: "https://api.osv.dev/v1".to_string(),
        }
    }
    
    pub async fn fetch_recent(&self) -> Result<Vec<CveEntry>> {
        let since = Utc::now() - Duration::days(30);
        self.query_all(Some(since)).await
    }
    
    pub async fn query_all(&self, since: Option<DateTime<Utc>>) -> Result<Vec<CveEntry>> {
        let mut all_cves = Vec::new();
        let mut page_token: Option<String> = None;
        
        loop {
            let mut url = format!("{}/vulns/list", self.base_url);
            
            if let Some(since) = since {
                url.push_str(&format!("?published_after={}", since.format("%Y-%m-%dT%H:%M:%S%.3fZ")));
            }
            
            if let Some(token) = page_token {
                if url.contains('?') {
                    url.push_str(&format!("&page_token={}", token));
                } else {
                    url.push_str(&format!("?page_token={}", token));
                }
            }
            
            let response = self.client.get(&url).send().await?;
            
            if !response.status().is_success() {
                return Err(AuditError::Network(response.error_for_status().unwrap_err()).into());
            }
            
            let data: OsvResponse = response.json().await?;
            
            if data.vulns.is_empty() {
                break;
            }
            
            for vuln in data.vulns {
                if let Some(cve) = self.convert_vuln(vuln) {
                    all_cves.push(cve);
                }
            }
            
            // OSV uses next_page_token for pagination
            // For now, we'll just get the first page
            break;
        }
        
        Ok(all_cves)
    }
    
    pub async fn query_by_package(&self, package: &str, ecosystem: &str) -> Result<Vec<CveEntry>> {
        let url = format!("{}/query", self.base_url);
        
        let query = serde_json::json!({
            "package": {
                "name": package,
                "ecosystem": ecosystem
            }
        });
        
        let response = self.client.post(&url).json(&query).send().await?;
        
        if !response.status().is_success() {
            return Err(AuditError::Network(response.error_for_status().unwrap_err()).into());
        }
        
        let data: OsvResponse = response.json().await?;
        
        let mut cves = Vec::new();
        for vuln in data.vulns {
            if let Some(cve) = self.convert_vuln(vuln) {
                cves.push(cve);
            }
        }
        
        Ok(cves)
    }
    
    fn convert_vuln(&self, vuln: OsvVuln) -> Option<CveEntry> {
        let cve_id = vuln.id.clone();
        let description = vuln.details.or(vuln.summary).unwrap_or_default();
        
        let references: Vec<String> = vuln.references.iter().map(|r| r.url.clone()).collect();
        
        let mut affected_packages = Vec::new();
        let mut fixed_versions = HashMap::new();
        
        for affected in &vuln.affected {
            affected_packages.push(affected.package.name.clone());
            
            for range in &affected.ranges {
                for event in &range.events {
                    if let Some(fixed) = &event.fixed {
                        fixed_versions.insert(affected.package.name.clone(), fixed.clone());
                    }
                }
            }
            
            for version in &affected.versions {
                // These are affected versions
            }
        }
        
        // Determine severity
        let (severity, cvss_score, cvss_vector) = if let Some(db_specific) = &vuln.database_specific {
            if let Some(cvss) = &db_specific.cvss {
                (score_to_severity(cvss.score), Some(cvss.score), Some(cvss.vector.clone()))
            } else if let Some(sev_str) = &db_specific.severity {
                (parse_severity(sev_str), None, None)
            } else {
                (Severity::Medium, None, None)
            }
        } else if let Some(severities) = vuln.severity?.first() {
            let score = severities.score.parse::<f64>().unwrap_or(5.0);
            (score_to_severity(score), Some(score), None)
        } else {
            (Severity::Medium, None, None)
        };
        
        let published = vuln.published
            .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
            .map(|dt| dt.with_timezone(&Utc))
            .unwrap_or_else(|| Utc::now());
        
        let modified = vuln.modified
            .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
            .map(|dt| dt.with_timezone(&Utc))
            .unwrap_or_else(|| Utc::now());
        
        Some(CveEntry {
            id: cve_id,
            description,
            severity,
            cvss_score,
            cvss_vector,
            affected_packages,
            fixed_versions,
            references,
            published,
            modified,
        })
    }
}

fn score_to_severity(score: f64) -> Severity {
    match score {
        s if s >= 9.0 => Severity::Critical,
        s if s >= 7.0 => Severity::High,
        s if s >= 4.0 => Severity::Medium,
        s if s > 0.0 => Severity::Low,
        _ => Severity::Info,
    }
}

fn parse_severity(sev: &str) -> Severity {
    match sev.to_uppercase().as_str() {
        "CRITICAL" => Severity::Critical,
        "HIGH" => Severity::High,
        "MEDIUM" => Severity::Medium,
        "LOW" => Severity::Low,
        _ => Severity::Medium,
    }
}