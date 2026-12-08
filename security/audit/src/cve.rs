//! CVE database integration

use crate::common::*;
use anyhow::{Result, Context};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use reqwest::blocking::Client;

/// CVE database for vulnerability lookups
pub struct CVEDatabase {
    client: Client,
    cache_dir: String,
    nvd_api_key: Option<String>,
    local_cache: HashMap<String, Vec<CVEEntry>>,
    last_update: Option<SystemTime>,
}

impl CVEDatabase {
    pub fn new() -> Self {
        let cache_dir = dirs::cache_dir()
            .map(|p| p.join("rustos-audit").join("cve"))
            .unwrap_or_else(|| Path::new("/tmp").join("rustos-audit").join("cve"))
            .display()
            .to_string();
        
        fs::create_dir_all(&cache_dir).ok();
        
        Self {
            client: Client::builder()
                .timeout(Duration::from_secs(30))
                .build()
                .unwrap(),
            cache_dir,
            nvd_api_key: std::env::var("NVD_API_KEY").ok(),
            local_cache: HashMap::new(),
            last_update: None,
        }
    }
    
    pub fn with_api_key(mut self, key: String) -> Self {
        self.nvd_api_key = Some(key);
        self
    }
    
    /// Find CVEs related to a check ID
    pub fn find_related(&mut self, check_id: &str) -> Vec<String> {
        // Check local cache first
        if let Some(cves) = self.local_cache.get(check_id) {
            return cves.iter().map(|c| c.id.clone()).collect();
        }
        
        // Map check IDs to CVE search terms
        let search_terms = self.check_id_to_search_terms(check_id);
        let mut related = Vec::new();
        
        for term in search_terms {
            if let Ok(cves) = self.search_cves(&term) {
                for cve in cves {
                    if !related.contains(&cve.id) {
                        related.push(cve.id);
                    }
                }
            }
        }
        
        // Cache results
        self.local_cache.insert(check_id.to_string(), related.iter()
            .filter_map(|id| self.get_cve_details(id).ok())
            .collect());
        
        related
    }
    
    /// Search CVEs by keyword
    pub fn search_cves(&self, keyword: &str) -> Result<Vec<CVEEntry>> {
        let cache_file = Path::new(&self.cache_dir).join(format!("search_{}.json", 
            keyword.replace(' ', "_").replace('/', "_")));
        
        // Check cache first (24 hour TTL)
        if cache_file.exists() {
            if let Ok(metadata) = fs::metadata(&cache_file) {
                if let Ok(modified) = metadata.modified() {
                    if modified.elapsed().unwrap_or(Duration::MAX) < Duration::from_secs(86400) {
                        if let Ok(content) = fs::read_to_string(&cache_file) {
                            if let Ok(cves) = serde_json::from_str::<Vec<CVEEntry>>(&content) {
                                return Ok(cves);
                            }
                        }
                    }
                }
            }
        }
        
        // Query NVD API
        let mut url = format!("https://services.nvd.nist.gov/rest/json/cves/2.0?keywordSearch={}", 
            urlencoding::encode(keyword));
        
        if let Some(key) = &self.nvd_api_key {
            url.push_str(&format!("&apiKey={}", key));
        }
        
        let response = self.client.get(&url).send()?;
        
        if !response.status().is_success() {
            return Err(anyhow::anyhow!("NVD API error: {}", response.status()));
        }
        
        let nvd_response: NVDResponse = response.json()?;
        let cves: Vec<CVEEntry> = nvd_response.vulnerabilities.into_iter()
            .map(|v| v.cve)
            .collect();
        
        // Cache results
        if let Ok(json) = serde_json::to_string(&cves) {
            fs::write(&cache_file, json).ok();
        }
        
        Ok(cves)
    }
    
    /// Get detailed CVE information
    pub fn get_cve_details(&self, cve_id: &str) -> Result<CVEEntry> {
        let cache_file = Path::new(&self.cache_dir).join(format!("{}.json", cve_id));
        
        // Check cache
        if cache_file.exists() {
            if let Ok(content) = fs::read_to_string(&cache_file) {
                if let Ok(cve) = serde_json::from_str::<CVEEntry>(&content) {
                    return Ok(cve);
                }
            }
        }
        
        // Query NVD API
        let mut url = format!("https://services.nvd.nist.gov/rest/json/cves/2.0?cveId={}", cve_id);
        
        if let Some(key) = &self.nvd_api_key {
            url.push_str(&format!("&apiKey={}", key));
        }
        
        let response = self.client.get(&url).send()?;
        
        if !response.status().is_success() {
            return Err(anyhow::anyhow!("NVD API error: {}", response.status()));
        }
        
        let nvd_response: NVDResponse = response.json()?;
        
        if let Some(vuln) = nvd_response.vulnerabilities.into_iter().next() {
            let cve = vuln.cve;
            
            // Cache
            if let Ok(json) = serde_json::to_string(&cve) {
                fs::write(&cache_file, json).ok();
            }
            
            Ok(cve)
        } else {
            Err(anyhow::anyhow!("CVE not found: {}", cve_id))
        }
    }
    
    /// Get CVEs for a specific package/version
    pub fn get_cves_for_package(&self, package: &str, version: &str, ecosystem: &str) -> Result<Vec<CVEEntry>> {
        let keyword = format!("{} {} {}", ecosystem, package, version);
        self.search_cves(&keyword)
    }
    
    /// Update local CVE database (download recent CVEs)
    pub fn update(&mut self) -> Result<()> {
        let now = Utc::now();
        let last_year = now - chrono::Duration::days(365);
        let date_str = last_year.format("%Y-%m-%d").to_string();
        
        let mut url = format!("https://services.nvd.nist.gov/rest/json/cves/2.0?pubStartDate={}T00:00:00.000", date_str);
        
        if let Some(key) = &self.nvd_api_key {
            url.push_str(&format!("&apiKey={}", key));
        }
        
        let response = self.client.get(&url).send()?;
        
        if !response.status().is_success() {
            return Err(anyhow::anyhow!("NVD API error: {}", response.status()));
        }
        
        let nvd_response: NVDResponse = response.json()?;
        
        // Store in local database
        let db_file = Path::new(&self.cache_dir).join("cve_database.json");
        let cves: Vec<CVEEntry> = nvd_response.vulnerabilities.into_iter()
            .map(|v| v.cve)
            .collect();
        
        if let Ok(json) = serde_json::to_string(&cves) {
            fs::write(&db_file, json)?;
        }
        
        self.last_update = Some(SystemTime::now());
        
        Ok(())
    }
    
    /// Load local CVE database
    pub fn load_local(&mut self) -> Result<()> {
        let db_file = Path::new(&self.cache_dir).join("cve_database.json");
        
        if db_file.exists() {
            let content = fs::read_to_string(&db_file)?;
            let cves: Vec<CVEEntry> = serde_json::from_str(&content)?;
            
            for cve in cves {
                // Index by keywords
                let desc = cve.descriptions.iter()
                    .find(|d| d.lang == "en")
                    .map(|d| d.value.clone())
                    .unwrap_or_default();
                
                let keywords: Vec<&str> = desc.split_whitespace()
                    .filter(|w| w.len() > 3)
                    .collect();
                
                for keyword in keywords {
                    self.local_cache.entry(keyword.to_lowercase())
                        .or_default()
                        .push(cve.clone());
                }
            }
        }
        
        Ok(())
    }
    
    fn check_id_to_search_terms(&self, check_id: &str) -> Vec<String> {
        let mut terms = Vec::new();
        
        // Kernel checks
        if check_id.starts_with("KERNEL-") {
            match check_id {
                "KERNEL-HARDENED-USERCOPY" => terms.push("hardened usercopy".to_string()),
                "KERNEL-KPTI" | "KERNEL-PTI" => terms.push("kernel page table isolation".to_string()),
                "KERNEL-LOCKDOWN" => terms.push("kernel lockdown".to_string()),
                "KERNEL-MODULE-SIGNING" => terms.push("kernel module signing".to_string()),
                "KERNEL-STRICT-DEVMEM" => terms.push("strict devmem".to_string()),
                "KERNEL-SETUID-DUMPABLE" => terms.push("suid dumpable".to_string()),
                "KERNEL-UNPRIV-BPF" => terms.push("unprivileged bpf".to_string()),
                "KERNEL-UNPRIV-USERNS" => terms.push("unprivileged user namespace".to_string()),
                "KERNEL-SPECTRE-V1" => terms.push("spectre v1".to_string()),
                "KERNEL-SPECTRE-V2" => terms.push("spectre v2".to_string()),
                "KERNEL-MELTDOWN" => terms.push("meltdown".to_string()),
                "KERNEL-L1TF" => terms.push("l1tf".to_string()),
                "KERNEL-MDS" => terms.push("microarchitectural data sampling".to_string()),
                "KERNEL-TAA" => terms.push("tsx asynchronous abort".to_string()),
                "KERNEL-ITLB-MULTIHIT" => terms.push("itlb multihit".to_string()),
                "KERNEL-SRBDS" => terms.push("special register buffer data sampling".to_string()),
                "KERNEL-MMIO-STALE-DATA" => terms.push("mmio stale data".to_string()),
                "KERNEL-REG-FILE-DATA-SAMPLING" => terms.push("register file data sampling".to_string()),
                "KERNEL-GDS" => terms.push("gather data sampling".to_string()),
                _ => terms.push(check_id.replace("KERNEL-", "").to_lowercase()),
            }
        }
        
        // Userspace checks
        else if check_id.starts_with("USERSPACE-") {
            match check_id {
                "USERSPACE-PIE" => terms.push("position independent executable".to_string()),
                "USERSPACE-RELRO" => terms.push("relro".to_string()),
                "USERSPACE-FORTIFY-SOURCE" => terms.push("fortify source".to_string()),
                "USERSPACE-STACK-PROTECTOR" => terms.push("stack protector".to_string()),
                "USERSPACE-STACK-CLASH" => terms.push("stack clash".to_string()),
                "USERSPACE-CET" => terms.push("control flow enforcement technology".to_string()),
                "USERSPACE-NOEXEC-STACK" => terms.push("executable stack".to_string()),
                _ => terms.push(check_id.replace("USERSPACE-", "").to_lowercase()),
            }
        }
        
        // Memory checks
        else if check_id.starts_with("MEMORY-") {
            match check_id {
                "MEMORY-ASLR" => terms.push("aslr".to_string()),
                "MEMORY-SELINUX" => terms.push("selinux".to_string()),
                "MEMORY-APPARMOR" => terms.push("apparmor".to_string()),
                "MEMORY-LANDLOCK" => terms.push("landlock".to_string()),
                "MEMORY-SECCOMP" => terms.push("seccomp".to_string()),
                "MEMORY-MMAP-MIN-ADDR" => terms.push("mmap min addr".to_string()),
                _ => terms.push(check_id.replace("MEMORY-", "").to_lowercase()),
            }
        }
        
        // Network checks
        else if check_id.starts_with("NETWORK-") {
            match check_id {
                "NETWORK-NFTABLES" => terms.push("nftables".to_string()),
                "NETWORK-WIREGUARD" => terms.push("wireguard".to_string()),
                "NETWORK-DOH-DOT" => terms.push("dns over https".to_string()),
                "NETWORK-TLS-CONFIG" => terms.push("tls configuration".to_string()),
                "NETWORK-SSH-CONFIG" => terms.push("ssh hardening".to_string()),
                _ => terms.push(check_id.replace("NETWORK-", "").to_lowercase()),
            }
        }
        
        // Container checks
        else if check_id.starts_with("CONTAINER-") {
            match check_id {
                "CONTAINER-ROOTLESS" => terms.push("rootless container".to_string()),
                "CONTAINER-SECCOMP-PROFILE" => terms.push("container seccomp".to_string()),
                "CONTAINER-LANDLOCK" => terms.push("container landlock".to_string()),
                "CONTAINER-CGROUPS-V2" => terms.push("cgroups v2 container".to_string()),
                "CONTAINER-USER-NS" => terms.push("container user namespace".to_string()),
                "CONTAINER-CAPABILITIES" => terms.push("container capabilities".to_string()),
                "CONTAINER-READONLY-ROOTFS" => terms.push("readonly rootfs".to_string()),
                "CONTAINER-PRIVILEGED" => terms.push("privileged container".to_string()),
                "CONTAINER-HOST-NETWORK" => terms.push("host network container".to_string()),
                "CONTAINER-HOST-PID" => terms.push("host pid namespace".to_string()),
                "CONTAINER-HOST-IPC" => terms.push("host ipc namespace".to_string()),
                "CONTAINER-IMAGE-SIGNING" => terms.push("container image signing".to_string()),
                "CONTAINER-IMAGE-VULN-SCAN" => terms.push("container vulnerability scan".to_string()),
                _ => terms.push(check_id.replace("CONTAINER-", "").to_lowercase()),
            }
        }
        
        // Supply chain checks
        else if check_id.starts_with("SUPPLY-CHAIN-") {
            match check_id {
                "SUPPLY-CHAIN-REPRODUCIBLE" => terms.push("reproducible builds".to_string()),
                "SUPPLY-CHAIN-SBOM" => terms.push("software bill of materials".to_string()),
                "SUPPLY-CHAIN-PACKAGE-SIGNING" => terms.push("package signing".to_string()),
                "SUPPLY-CHAIN-DEPENDENCY" => terms.push("dependency vulnerability".to_string()),
                "SUPPLY-CHAIN-LOCKFILE" => terms.push("lockfile integrity".to_string()),
                "SUPPLY-CHAIN-VENDOR" => terms.push("vendoring dependencies".to_string()),
                "SUPPLY-CHAIN-SOURCE-VERIFICATION" => terms.push("source verification".to_string()),
                "SUPPLY-CHAIN-BUILD-ENV" => terms.push("build environment security".to_string()),
                "SUPPLY-CHAIN-ARTIFACT-INTEGRITY" => terms.push("artifact integrity".to_string()),
                "SUPPLY-CHAIN-PROVENANCE" => terms.push("build provenance".to_string()),
                "SUPPLY-CHAIN-SLSA" => terms.push("slsa".to_string()),
                "SUPPLY-CHAIN-SIGSTORE" => terms.push("sigstore".to_string()),
                "SUPPLY-CHAIN-UPDATE-VERIFICATION" => terms.push("update verification".to_string()),
                "SUPPLY-CHAIN-PINNING" => terms.push("dependency pinning".to_string()),
                _ => terms.push(check_id.replace("SUPPLY-CHAIN-", "").to_lowercase()),
            }
        }
        
        if terms.is_empty() {
            terms.push(check_id.to_lowercase());
        }
        
        terms
    }
}

impl Default for CVEDatabase {
    fn default() -> Self {
        Self::new()
    }
}

/// NVD API response structures
#[derive(Debug, Deserialize)]
struct NVDResponse {
    vulnerabilities: Vec<NVDVulnerability>,
}

#[derive(Debug, Deserialize)]
struct NVDVulnerability {
    cve: CVEEntry,
}

/// CVE entry from NVD
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CVEEntry {
    pub id: String,
    pub source_identifier: String,
    pub published: DateTime<Utc>,
    pub last_modified: DateTime<Utc>,
    pub vuln_status: String,
    pub descriptions: Vec<CVEDescription>,
    pub metrics: Option<CVEMetrics>,
    pub weaknesses: Vec<CVEWeakness>,
    pub configurations: Vec<CVEConfiguration>,
    pub references: Vec<CVEReference>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CVEDescription {
    pub lang: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CVEMetrics {
    pub cvss_metric_v31: Option<Vec<CVSSMetricV31>>,
    pub cvss_metric_v30: Option<Vec<CVSSMetricV30>>,
    pub cvss_metric_v2: Option<Vec<CVSSMetricV2>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CVSSMetricV31 {
    pub source: String,
    pub type_: String,
    pub cvss_data: CVSSDataV31,
    pub exploitability_score: f64,
    pub impact_score: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CVSSDataV31 {
    pub version: String,
    pub vector_string: String,
    pub attack_vector: String,
    pub attack_complexity: String,
    pub privileges_required: String,
    pub user_interaction: String,
    pub scope: String,
    pub confidentiality_impact: String,
    pub integrity_impact: String,
    pub availability_impact: String,
    pub base_score: f64,
    pub base_severity: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CVSSMetricV30 {
    pub source: String,
    pub type_: String,
    pub cvss_data: CVSSDataV30,
    pub exploitability_score: f64,
    pub impact_score: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CVSSDataV30 {
    pub version: String,
    pub vector_string: String,
    pub attack_vector: String,
    pub attack_complexity: String,
    pub privileges_required: String,
    pub user_interaction: String,
    pub scope: String,
    pub confidentiality_impact: String,
    pub integrity_impact: String,
    pub availability_impact: String,
    pub base_score: f64,
    pub base_severity: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CVSSMetricV2 {
    pub source: String,
    pub type_: String,
    pub cvss_data: CVSSDataV2,
    pub base_severity: String,
    pub exploitability_score: f64,
    pub impact_score: f64,
    pub ac_insuf_info: bool,
    pub obtain_all_privilege: bool,
    pub obtain_user_privilege: bool,
    pub obtain_other_privilege: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CVSSDataV2 {
    pub version: String,
    pub vector_string: String,
    pub access_vector: String,
    pub access_complexity: String,
    pub authentication: String,
    pub confidentiality_impact: String,
    pub integrity_impact: String,
    pub availability_impact: String,
    pub base_score: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CVEWeakness {
    pub source: String,
    pub type_: String,
    pub description: Vec<CVEDescription>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CVEConfiguration {
    pub nodes: Vec<CVENode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CVENode {
    pub operator: String,
    pub negate: bool,
    pub cpe_match: Vec<CPEMatch>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CPEMatch {
    pub vulnerable: bool,
    pub criteria: String,
    pub match_criteria_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CVEReference {
    pub url: String,
    pub source: String,
    pub tags: Vec<String>,
}

/// CVE sync utility for scheduled updates
pub struct CVESync {
    db: CVEDatabase,
    interval_hours: u64,
}

impl CVESync {
    pub fn new(db: CVEDatabase, interval_hours: u64) -> Self {
        Self { db, interval_hours }
    }
    
    pub fn run_once(&mut self) -> Result<()> {
        println!("Updating CVE database...");
        self.db.update()?;
        println!("CVE database updated successfully");
        Ok(())
    }
    
    pub fn run_daemon(&mut self) -> Result<()> {
        loop {
            if let Err(e) = self.run_once() {
                eprintln!("CVE sync error: {}", e);
            }
            std::thread::sleep(Duration::from_secs(self.interval_hours * 3600));
        }
    }
}

/// CVE report generator
pub struct CVEReportGenerator {
    db: CVEDatabase,
}

impl CVEReportGenerator {
    pub fn new(db: CVEDatabase) -> Self {
        Self { db }
    }
    
    pub fn generate_report(&mut self, findings: &[Finding], format: OutputFormat) -> Result<String> {
        let mut all_cves = Vec::new();
        
        for finding in findings {
            for cve_id in &finding.related_cves {
                if let Ok(cve) = self.db.get_cve_details(cve_id) {
                    all_cves.push((finding.check_id.clone(), cve));
                }
            }
        }
        
        match format {
            OutputFormat::Json => self.format_json(&all_cves),
            OutputFormat::Markdown => self.format_markdown(&all_cves),
            OutputFormat::Html => self.format_html(&all_cves),
            OutputFormat::Csv => self.format_csv(&all_cves),
            _ => Err(anyhow::anyhow!("Unsupported format for CVE report")),
        }
    }
    
    fn format_json(&self, cves: &[(String, CVEEntry)]) -> Result<String> {
        let mut json = json!({
            "generated": Utc::now(),
            "cve_count": cves.len(),
            "cves": []
        });
        
        for (check_id, cve) in cves {
            json["cves"].as_array_mut().unwrap().push(json!({
                "check_id": check_id,
                "cve": cve,
            }));
        }
        
        Ok(serde_json::to_string_pretty(&json)?)
    }
    
    fn format_markdown(&self, cves: &[(String, CVEEntry)]) -> Result<String> {
        let mut md = String::new();
        
        md.push_str("# CVE Report\n\n");
        md.push_str(&format!("**Generated:** {}\n", Utc::now().format("%Y-%m-%d %H:%M:%S UTC")));
        md.push_str(&format!("**Total CVEs:** {}\n\n", cves.len()));
        
        for (check_id, cve) in cves {
            md.push_str(&format!("## {} ({})\n\n", cve.id, check_id));
            
            if let Some(desc) = cve.descriptions.iter().find(|d| d.lang == "en") {
                md.push_str(&format!("{}\n\n", desc.value));
            }
            
            if let Some(metrics) = &cve.metrics {
                if let Some(v31) = &metrics.cvss_metric_v31 {
                    if let Some(metric) = v31.first() {
                        md.push_str(&format!("**CVSS v3.1 Score:** {} ({})\n", metric.cvss_data.base_score, metric.cvss_data.base_severity));
                        md.push_str(&format!("**Vector:** {}\n\n", metric.cvss_data.vector_string));
                    }
                }
            }
            
            md.push_str("### References\n\n");
            for ref_ in &cve.references {
                md.push_str(&format!("- [{}]({})\n", ref_.source, ref_.url));
            }
            md.push_str("\n---\n\n");
        }
        
        Ok(md)
    }
    
    fn format_html(&self, cves: &[(String, CVEEntry)]) -> Result<String> {
        let mut html = String::new();
        html.push_str("<!DOCTYPE html>\n<html>\n<head>\n<title>CVE Report</title>\n");
        html.push_str("<style>body{font-family:sans-serif;margin:2em} .cve{border:1px solid #ccc;padding:1em;margin:1em 0} .severity-critical{background:#ffebee} .severity-high{background:#fff3e0} .severity-medium{background:#fff8e1} .severity-low{background:#e8f5e9}</style>");
        html.push_str("</head>\n<body>\n");
        html.push_str(&format!("<h1>CVE Report</h1><p>Generated: {}</p><p>Total CVEs: {}</p>", Utc::now().format("%Y-%m-%d %H:%M:%S UTC"), cves.len()));
        
        for (check_id, cve) in cves {
            let severity_class = cve.metrics.as_ref()
                .and_then(|m| m.cvss_metric_v31.as_ref())
                .and_then(|v| v.first())
                .map(|m| format!("severity-{}", m.cvss_data.base_severity.to_lowercase()))
                .unwrap_or_default();
            
            html.push_str(&format!("<div class='cve {}'><h2>{} ({})</h2>", severity_class, cve.id, check_id));
            
            if let Some(desc) = cve.descriptions.iter().find(|d| d.lang == "en") {
                html.push_str(&format!("<p>{}</p>", desc.value));
            }
            
            if let Some(metrics) = &cve.metrics {
                if let Some(v31) = &metrics.cvss_metric_v31 {
                    if let Some(metric) = v31.first() {
                        html.push_str(&format!("<p><strong>CVSS v3.1:</strong> {} ({})</p>", metric.cvss_data.base_score, metric.cvss_data.base_severity));
                        html.push_str(&format!("<p><strong>Vector:</strong> {}</p>", metric.cvss_data.vector_string));
                    }
                }
            }
            
            html.push_str("<h3>References</h3><ul>");
            for ref_ in &cve.references {
                html.push_str(&format!("<li><a href='{}'>{}</a></li>", ref_.url, ref_.source));
            }
            html.push_str("</ul></div>");
        }
        
        html.push_str("</body>\n</html>");
        Ok(html)
    }
    
    fn format_csv(&self, cves: &[(String, CVEEntry)]) -> Result<String> {
        let mut csv = String::new();
        csv.push_str("check_id,cve_id,published,modified,status,description,cvss_score,cvss_severity,vector\n");
        
        for (check_id, cve) in cves {
            let desc = cve.descriptions.iter().find(|d| d.lang == "en")
                .map(|d| d.value.replace('"', "\"\""))
                .unwrap_or_default();
            
            let (score, severity, vector) = cve.metrics.as_ref()
                .and_then(|m| m.cvss_metric_v31.as_ref())
                .and_then(|v| v.first())
                .map(|m| (m.cvss_data.base_score.to_string(), m.cvss_data.base_severity.clone(), m.cvss_data.vector_string.clone()))
                .unwrap_or(("".to_string(), "".to_string(), "".to_string()));
            
            csv.push_str(&format!("\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\"\n",
                check_id, cve.id, cve.published, cve.last_modified, cve.vuln_status, desc, score, severity, vector));
        }
        
        Ok(csv)
    }
}