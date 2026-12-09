use crate::common::types::*;
use crate::common::error::*;
use anyhow::Result;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc, Duration};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct NvdResponse {
    #[serde(rename = "CVE_Items")]
    cve_items: Vec<NvdCveItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct NvdCveItem {
    cve: NvdCve,
    impact: Option<NvdImpact>,
    published_date: String,
    last_modified_date: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct NvdCve {
    #[serde(rename = "CVE_data_meta")]
    data_meta: NvdDataMeta,
    description: NvdDescription,
    references: NvdReferences,
    configurations: Option<NvdConfigurations>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct NvdDataMeta {
    id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct NvdDescription {
    description_data: Vec<NvdDescriptionData>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct NvdDescriptionData {
    value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct NvdReferences {
    reference_data: Vec<NvdReferenceData>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct NvdReferenceData {
    url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct NvdImpact {
    base_metric_v3: Option<NvdBaseMetricV3>,
    base_metric_v2: Option<NvdBaseMetricV2>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct NvdBaseMetricV3 {
    cvss_v3: NvdCvssV3,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct NvdCvssV3 {
    base_score: f64,
    vector_string: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct NvdBaseMetricV2 {
    cvss_v2: NvdCvssV2,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct NvdCvssV2 {
    base_score: f64,
    vector_string: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct NvdConfigurations {
    nodes: Vec<NvdNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct NvdNode {
    cpe_match: Vec<NvdCpeMatch>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct NvdCpeMatch {
    cpe23_uri: String,
    vulnerable: bool,
}

pub struct NvdClient {
    client: Client,
    api_key: Option<String>,
    base_url: String,
}

impl NvdClient {
    pub fn new() -> Self {
        Self {
            client: Client::new(),
            api_key: std::env::var("NVD_API_KEY").ok(),
            base_url: "https://services.nvd.nist.gov/rest/json/cves/2.0".to_string(),
        }
    }
    
    pub async fn fetch_recent(&self) -> Result<Vec<CveEntry>> {
        let since = Utc::now() - Duration::days(30);
        self.fetch_since(since).await
    }
    
    pub async fn fetch_since(&self, since: DateTime<Utc>) -> Result<Vec<CveEntry>> {
        let mut all_cves = Vec::new();
        let mut start_index = 0;
        let results_per_page = 2000;
        
        loop {
            let mut url = format!("{}?pubStartDate={}&resultsPerPage={}&startIndex={}", 
                self.base_url, 
                since.format("%Y-%m-%dT%H:%M:%S%.3fZ"),
                results_per_page,
                start_index
            );
            
            if let Some(key) = &self.api_key {
                url.push_str(&format!("&apiKey={}", key));
            }
            
            let response = self.client.get(&url).send().await?;
            
            if !response.status().is_success() {
                return Err(AuditError::Network(response.error_for_status().unwrap_err()).into());
            }
            
            let data: NvdResponse = response.json().await?;
            
            if data.cve_items.is_empty() {
                break;
            }
            
            let items_len = data.cve_items.len();
            for item in data.cve_items {
                if let Some(cve) = self.convert_item(item) {
                    all_cves.push(cve);
                }
            }
            
            if items_len < results_per_page {
                break;
            }
            
            start_index += results_per_page;
            
            // Rate limiting - be nice to NVD
            tokio::time::sleep(tokio::time::Duration::from_millis(1000)).await;
        }
        
        Ok(all_cves)
    }
    
    fn convert_item(&self, item: NvdCveItem) -> Option<CveEntry> {
        let cve_id = item.cve.data_meta.id.clone();
        let description = item.cve.description.description_data
            .first()
            .map(|d| d.value.clone())
            .unwrap_or_default();
        
        let references: Vec<String> = item.cve.references.reference_data
            .iter()
            .map(|r| r.url.clone())
            .collect();
        
        let (severity, cvss_score, cvss_vector) = if let Some(impact) = item.impact {
            if let Some(v3) = impact.base_metric_v3 {
                let score = v3.cvss_v3.base_score;
                let vector = v3.cvss_v3.vector_string.clone();
                let severity = score_to_severity(score);
                (severity, Some(score), Some(vector))
            } else if let Some(v2) = impact.base_metric_v2 {
                let score = v2.cvss_v2.base_score;
                let vector = v2.cvss_v2.vector_string.clone();
                let severity = score_to_severity(score);
                (severity, Some(score), Some(vector))
            } else {
                (Severity::Medium, None, None)
            }
        } else {
            (Severity::Medium, None, None)
        };
        
        let affected_packages = extract_packages_from_config(&item.cve.configurations);
        
        let published = DateTime::parse_from_rfc3339(&item.published_date)
            .map(|dt| dt.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now());
        
        let modified = DateTime::parse_from_rfc3339(&item.last_modified_date)
            .map(|dt| dt.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now());
        
        Some(CveEntry {
            id: cve_id,
            description,
            severity,
            cvss_score,
            cvss_vector,
            affected_packages,
            fixed_versions: HashMap::new(),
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

fn extract_packages_from_config(config: &Option<NvdConfigurations>) -> Vec<String> {
    let mut packages = Vec::new();
    
    if let Some(config) = config {
        for node in &config.nodes {
            for cpe in &node.cpe_match {
                if cpe.vulnerable {
                    // Extract package name from CPE URI
                    // cpe:2.3:a:vendor:product:version:...
                    let parts: Vec<&str> = cpe.cpe23_uri.split(':').collect();
                    if parts.len() >= 5 {
                        packages.push(parts[4].to_string());
                    }
                }
            }
        }
    }
    
    packages.dedup();
    packages
}