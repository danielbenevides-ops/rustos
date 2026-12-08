#!/usr/bin/env rust
//! Vulnerability Scanning with Trivy and Grype
//! Supports multiple scanners, severity filtering, and CI/CD integration

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use serde::{Deserialize, Serialize};
use anyhow::{Result, Context};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanOptions {
    pub image: String,
    pub scanner: ScannerType,
    pub severity: Severity,
    pub output_format: OutputFormat,
    pub output_path: Option<PathBuf>,
    pub ignore_unfixed: bool,
    pub skip_db_update: bool,
    pub timeout: u64,
    pub config_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScannerType {
    Trivy,
    Grype,
    Both,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Critical,
    High,
    Medium,
    Low,
    Unknown,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OutputFormat {
    Json,
    Table,
    Sarif,
    CycloneDx,
    Spdx,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanResult {
    pub image: String,
    pub scanner: ScannerType,
    pub scanned_at: String,
    pub vulnerabilities: Vec<Vulnerability>,
    pub summary: ScanSummary,
    pub metadata: ScanMetadata,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Vulnerability {
    pub id: String,
    pub title: Option<String>,
    pub description: Option<String>,
    pub severity: Severity,
    pub cvss: Option<CvssScore>,
    pub package: PackageInfo,
    pub fixed_version: Option<String>,
    pub references: Vec<String>,
    pub cwe_ids: Vec<String>,
    pub published_date: Option<String>,
    pub last_modified_date: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CvssScore {
    pub version: String,
    pub vector: String,
    pub score: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageInfo {
    pub name: String,
    pub version: String,
    pub ecosystem: String,
    pub license: Option<String>,
    pub location: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanSummary {
    pub total: usize,
    pub critical: usize,
    pub high: usize,
    pub medium: usize,
    pub low: usize,
    pub unknown: usize,
    pub fixable: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanMetadata {
    pub db_version: Option<String>,
    pub scanner_version: String,
    pub scan_duration: u64,
}

pub struct VulnerabilityScanner {
    cache_dir: PathBuf,
}

impl VulnerabilityScanner {
    pub fn new(cache_dir: PathBuf) -> Self {
        Self { cache_dir }
    }

    pub fn scan(&self, options: ScanOptions) -> Result<ScanResult> {
        match options.scanner {
            ScannerType::Trivy => self.scan_trivy(options),
            ScannerType::Grype => self.scan_grype(options),
            ScannerType::Both => {
                let trivy = self.scan_trivy(options.clone())?;
                let grype = self.scan_grype(options)?;
                Ok(self.merge_results(trivy, grype))
            }
        }
    }

    fn scan_trivy(&self, options: ScanOptions) -> Result<ScanResult> {
        let output_file = options.output_path.clone().unwrap_or_else(|| {
            self.cache_dir.join(format!("trivy-{}.json", uuid::Uuid::new_v4()))
        });

        let mut cmd = Command::new("trivy");
        cmd.args([
            "image",
            "--format", "json",
            "--output", output_file.to_str().unwrap(),
            "--severity", &self.severity_to_string(options.severity),
        ]);

        if options.ignore_unfixed {
            cmd.arg("--ignore-unfixed");
        }

        if options.skip_db_update {
            cmd.arg("--skip-db-update");
        }

        if let Some(config) = options.config_path {
            cmd.args(["--config", config.to_str().unwrap()]);
        }

        cmd.arg(&options.image);

        let start = std::time::Instant::now();
        let output = cmd.output().context("Failed to run trivy")?;
        let duration = start.elapsed().as_secs();

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            if !stderr.contains("No vulnerabilities found") {
                anyhow::bail!("Trivy scan failed: {}", stderr);
            }
        }

        let content = std::fs::read_to_string(&output_file)?;
        let trivy_report: TrivyReport = serde_json::from_str(&content)?;
        
        Ok(self.convert_trivy_report(trivy_report, options.image, duration))
    }

    fn scan_grype(&self, options: ScanOptions) -> Result<ScanResult> {
        let output_file = options.output_path.clone().unwrap_or_else(|| {
            self.cache_dir.join(format!("grype-{}.json", uuid::Uuid::new_v4()))
        });

        let mut cmd = Command::new("grype");
        cmd.args([
            &options.image,
            "-o", "json",
            "--file", output_file.to_str().unwrap(),
        ]);

        if options.ignore_unfixed {
            cmd.arg("--only-fixed");
        }

        let start = std::time::Instant::now();
        let output = cmd.output().context("Failed to run grype")?;
        let duration = start.elapsed().as_secs();

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            if !stderr.contains("no vulnerabilities found") {
                anyhow::bail!("Grype scan failed: {}", stderr);
            }
        }

        let content = std::fs::read_to_string(&output_file)?;
        let grype_report: GrypeReport = serde_json::from_str(&content)?;
        
        Ok(self.convert_grype_report(grype_report, options.image, duration))
    }

    fn convert_trivy_report(&self, report: TrivyReport, image: String, duration: u64) -> ScanResult {
        let mut vulnerabilities = Vec::new();
        let mut summary = ScanSummary::default();

        for result in report.results {
            for vuln in result.vulnerabilities {
                let severity = self.parse_severity(&vuln.severity);
                summary.increment(severity);
                
                vulnerabilities.push(Vulnerability {
                    id: vuln.vulnerability_id,
                    title: vuln.title,
                    description: vuln.description,
                    severity,
                    cvss: vuln.cvss.map(|c| CvssScore {
                        version: c.version.unwrap_or_default(),
                        vector: c.vector.unwrap_or_default(),
                        score: c.score.unwrap_or(0.0),
                    }),
                    package: PackageInfo {
                        name: vuln.pkg_name,
                        version: vuln.installed_version,
                        ecosystem: result.class.clone(),
                        license: None,
                        location: vuln.pkg_path,
                    },
                    fixed_version: vuln.fixed_version,
                    references: vuln.references.unwrap_or_default(),
                    cwe_ids: vuln.cwe_ids.unwrap_or_default(),
                    published_date: vuln.published_date,
                    last_modified_date: vuln.last_modified_date,
                });
            }
        }

        ScanResult {
            image,
            scanner: ScannerType::Trivy,
            scanned_at: chrono::Utc::now().to_rfc3339(),
            vulnerabilities,
            summary,
            metadata: ScanMetadata {
                db_version: report.metadata.db_version,
                scanner_version: "trivy".to_string(),
                scan_duration: duration,
            },
        }
    }

    fn convert_grype_report(&self, report: GrypeReport, image: String, duration: u64) -> ScanResult {
        let mut vulnerabilities = Vec::new();
        let mut summary = ScanSummary::default();

        for vuln in report.matches {
            let severity = self.parse_severity(&vuln.vulnerability.severity);
            summary.increment(severity);
            
            vulnerabilities.push(Vulnerability {
                id: vuln.vulnerability.id,
                title: None,
                description: vuln.vulnerability.description,
                severity,
                cvss: vuln.vulnerability.cvss.first().map(|c| CvssScore {
                    version: c.version.clone(),
                    vector: c.vector.clone(),
                    score: c.metrics.base_score.unwrap_or(0.0),
                }),
                package: PackageInfo {
                    name: vuln.artifact.name,
                    version: vuln.artifact.version,
                    ecosystem: vuln.artifact.ecosystem,
                    license: vuln.artifact.licenses.first().cloned(),
                    location: vuln.artifact.locations.first().map(|l| l.path.clone()),
                },
                fixed_version: vuln.vulnerability.fix.versions.first().cloned(),
                references: vuln.vulnerability.urls.unwrap_or_default(),
                cwe_ids: vuln.vulnerability.cwe_ids.unwrap_or_default(),
                published_date: vuln.vulnerability.published,
                last_modified_date: vuln.vulnerability.modified,
            });
        }

        ScanResult {
            image,
            scanner: ScannerType::Grype,
            scanned_at: chrono::Utc::now().to_rfc3339(),
            vulnerabilities,
            summary,
            metadata: ScanMetadata {
                db_version: Some(report.db.version),
                scanner_version: "grype".to_string(),
                scan_duration: duration,
            },
        }
    }

    fn merge_results(&self, trivy: ScanResult, grype: ScanResult) -> ScanResult {
        let mut vuln_map: HashMap<String, Vulnerability> = HashMap::new();
        
        for v in trivy.vulnerabilities {
            vuln_map.insert(v.id.clone(), v);
        }
        
        for v in grype.vulnerabilities {
            vuln_map.entry(v.id.clone())
                .and_modify(|existing| {
                    existing.references.extend(v.references.clone());
                    if existing.fixed_version.is_none() {
                        existing.fixed_version = v.fixed_version.clone();
                    }
                })
                .or_insert(v);
        }

        let mut vulnerabilities: Vec<_> = vuln_map.into_values().collect();
        vulnerabilities.sort_by(|a, b| b.severity.cmp(&a.severity));

        let mut summary = ScanSummary::default();
        for v in &vulnerabilities {
            summary.increment(v.severity);
        }

        ScanResult {
            image: trivy.image,
            scanner: ScannerType::Both,
            scanned_at: chrono::Utc::now().to_rfc3339(),
            vulnerabilities,
            summary,
            metadata: ScanMetadata {
                db_version: None,
                scanner_version: format!("trivy+grype"),
                scan_duration: trivy.metadata.scan_duration + grype.metadata.scan_duration,
            },
        }
    }

    fn severity_to_string(&self, severity: Severity) -> String {
        match severity {
            Severity::Critical => "CRITICAL".to_string(),
            Severity::High => "HIGH".to_string(),
            Severity::Medium => "MEDIUM".to_string(),
            Severity::Low => "LOW".to_string(),
            Severity::Unknown => "UNKNOWN".to_string(),
        }
    }

    fn parse_severity(&self, s: &str) -> Severity {
        match s.to_uppercase().as_str() {
            "CRITICAL" => Severity::Critical,
            "HIGH" => Severity::High,
            "MEDIUM" => Severity::Medium,
            "LOW" => Severity::Low,
            _ => Severity::Unknown,
        }
    }

    pub fn scan_filesystem(&self, path: &Path, scanner: ScannerType) -> Result<ScanResult> {
        let options = ScanOptions {
            image: format!("dir:{}", path.display()),
            scanner,
            severity: Severity::Low,
            output_format: OutputFormat::Json,
            output_path: None,
            ignore_unfixed: false,
            skip_db_update: false,
            timeout: 300,
            config_path: None,
        };
        self.scan(options)
    }

    pub fn scan_sbom(&self, sbom_path: &Path, scanner: ScannerType) -> Result<ScanResult> {
        let options = ScanOptions {
            image: format!("sbom:{}", sbom_path.display()),
            scanner,
            severity: Severity::Low,
            output_format: OutputFormat::Json,
            output_path: None,
            ignore_unfixed: false,
            skip_db_update: false,
            timeout: 300,
            config_path: None,
        };
        self.scan(options)
    }

    pub fn generate_sarif(&self, result: &ScanResult, output: &Path) -> Result<()> {
        let sarif = SarifReport {
            version: "2.1.0".to_string(),
            schema: "https://json.schemastore.org/sarif-2.1.0.json".to_string(),
            runs: vec![SarifRun {
                tool: SarifTool {
                    driver: SarifDriver {
                        name: format!("{:?}", result.scanner),
                        version: Some(result.metadata.scanner_version.clone()),
                        information_uri: Some("https://github.com/rustos/oci-builder".to_string()),
                        rules: result.vulnerabilities.iter().map(|v| SarifRule {
                            id: v.id.clone(),
                            name: v.id.clone(),
                            short_description: SarifMessage { text: v.title.clone().unwrap_or_default() },
                            full_description: SarifMessage { text: v.description.clone().unwrap_or_default() },
                            default_configuration: SarifConfig { level: self.severity_to_sarif_level(v.severity) },
                            properties: SarifProperties { 
                                severity: format!("{:?}", v.severity),
                                cvss: v.cvss.as_ref().map(|c| c.score),
                                package: v.package.name.clone(),
                            },
                        }).collect(),
                    },
                },
                results: result.vulnerabilities.iter().map(|v| SarifResult {
                    rule_id: v.id.clone(),
                    level: self.severity_to_sarif_level(v.severity),
                    message: SarifMessage { text: v.description.clone().unwrap_or_default() },
                    locations: vec![SarifLocation {
                        physical_location: SarifPhysicalLocation {
                            artifact_location: SarifArtifactLocation {
                                uri: v.package.location.clone().unwrap_or_default(),
                            },
                        },
                    }],
                    properties: SarifProperties {
                        severity: format!("{:?}", v.severity),
                        cvss: v.cvss.as_ref().map(|c| c.score),
                        package: v.package.name.clone(),
                    },
                }).collect(),
            }],
        };

        std::fs::write(output, serde_json::to_string_pretty(&sarif)?)?;
        Ok(())
    }

    fn severity_to_sarif_level(&self, severity: Severity) -> String {
        match severity {
            Severity::Critical => "error".to_string(),
            Severity::High => "error".to_string(),
            Severity::Medium => "warning".to_string(),
            Severity::Low => "note".to_string(),
            Severity::Unknown => "none".to_string(),
        }
    }
}

impl Default for ScanSummary {
    fn default() -> Self {
        Self {
            total: 0,
            critical: 0,
            high: 0,
            medium: 0,
            low: 0,
            unknown: 0,
            fixable: 0,
        }
    }
}

impl ScanSummary {
    fn increment(&mut self, severity: Severity) {
        self.total += 1;
        match severity {
            Severity::Critical => self.critical += 1,
            Severity::High => self.high += 1,
            Severity::Medium => self.medium += 1,
            Severity::Low => self.low += 1,
            Severity::Unknown => self.unknown += 1,
        }
    }
}

#[derive(Debug, Deserialize)]
struct TrivyReport {
    results: Vec<TrivyResult>,
    metadata: TrivyMetadata,
}

#[derive(Debug, Deserialize)]
struct TrivyResult {
    target: String,
    class: String,
    vulnerabilities: Vec<TrivyVulnerability>,
}

#[derive(Debug, Deserialize)]
struct TrivyVulnerability {
    vulnerability_id: String,
    title: Option<String>,
    description: Option<String>,
    severity: String,
    cvss: Option<TrivyCvss>,
    pkg_name: String,
    installed_version: String,
    fixed_version: Option<String>,
    references: Option<Vec<String>>,
    cwe_ids: Option<Vec<String>>,
    published_date: Option<String>,
    last_modified_date: Option<String>,
    pkg_path: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TrivyCvss {
    version: Option<String>,
    vector: Option<String>,
    score: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct TrivyMetadata {
    db_version: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GrypeReport {
    matches: Vec<GrypeMatch>,
    db: GrypeDb,
}

#[derive(Debug, Deserialize)]
struct GrypeMatch {
    vulnerability: GrypeVulnerability,
    artifact: GrypeArtifact,
}

#[derive(Debug, Deserialize)]
struct GrypeVulnerability {
    id: String,
    severity: String,
    description: Option<String>,
    cvss: Vec<GrypeCvss>,
    fix: GrypeFix,
    urls: Option<Vec<String>>,
    cwe_ids: Option<Vec<String>>,
    published: Option<String>,
    modified: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GrypeCvss {
    version: String,
    vector: String,
    metrics: GrypeMetrics,
}

#[derive(Debug, Deserialize)]
struct GrypeMetrics {
    base_score: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct GrypeFix {
    versions: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct GrypeArtifact {
    name: String,
    version: String,
    ecosystem: String,
    licenses: Vec<String>,
    locations: Vec<GrypeLocation>,
}

#[derive(Debug, Deserialize)]
struct GrypeLocation {
    path: String,
}

#[derive(Debug, Deserialize)]
struct GrypeDb {
    version: String,
}

#[derive(Debug, Serialize)]
struct SarifReport {
    version: String,
    #[serde(rename = "$schema")]
    schema: String,
    runs: Vec<SarifRun>,
}

#[derive(Debug, Serialize)]
struct SarifRun {
    tool: SarifTool,
    results: Vec<SarifResult>,
}

#[derive(Debug, Serialize)]
struct SarifTool {
    driver: SarifDriver,
}

#[derive(Debug, Serialize)]
struct SarifDriver {
    name: String,
    version: Option<String>,
    information_uri: Option<String>,
    rules: Vec<SarifRule>,
}

#[derive(Debug, Serialize)]
struct SarifRule {
    id: String,
    name: String,
    short_description: SarifMessage,
    full_description: SarifMessage,
    default_configuration: SarifConfig,
    properties: SarifProperties,
}

#[derive(Debug, Serialize)]
struct SarifConfig {
    level: String,
}

#[derive(Debug, Serialize)]
struct SarifMessage {
    text: String,
}

#[derive(Debug, Serialize)]
struct SarifResult {
    rule_id: String,
    level: String,
    message: SarifMessage,
    locations: Vec<SarifLocation>,
    properties: SarifProperties,
}

#[derive(Debug, Serialize)]
struct SarifLocation {
    physical_location: SarifPhysicalLocation,
}

#[derive(Debug, Serialize)]
struct SarifPhysicalLocation {
    artifact_location: SarifArtifactLocation,
}

#[derive(Debug, Serialize)]
struct SarifArtifactLocation {
    uri: String,
}

#[derive(Debug, Serialize)]
struct SarifProperties {
    severity: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    cvss: Option<f64>,
    package: String,
}

pub fn create_trivy_config(output: &Path) -> Result<()> {
    let config = r#"# Trivy configuration
db:
  repository: ghcr.io/aquasecurity/trivy-db:2
  skip-update: false
  download-timeout: 10m

cache:
  dir: /tmp/trivy-cache

vulnerability:
  scanners:
    - vuln
    - secret
    - misconfig
  severity:
    - CRITICAL
    - HIGH
    - MEDIUM
  ignore-unfixed: false
  ignorefile: .trivyignore

misconfig:
  scanners:
    - kubernetes
    - dockerfile
  severity:
    - CRITICAL
    - HIGH
    - MEDIUM

secret:
  config: /etc/trivy/trivy-secret.yaml

report:
  format: json
  output: trivy-report.json
"#;
    std::fs::write(output, config)?;
    Ok(())
}

pub fn create_grype_config(output: &Path) -> Result<()> {
    let config = r#"# Grype configuration
db:
  auto-update: true
  update-url: https://raw.githubusercontent.com/anchore/grype-db/main/listing.json

search:
  scope: all
  exclude:
    - "*/test/*"
    - "*/vendor/*"

output:
  format: json
  file: grype-report.json

match:
  type: signature
  only-fixed: false

ignore:
  - cve-2020-12345
"#;
    std::fs::write(output, config)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_severity_ordering() {
        assert!(Severity::Critical > Severity::High);
        assert!(Severity::High > Severity::Medium);
        assert!(Severity::Medium > Severity::Low);
        assert!(Severity::Low > Severity::Unknown);
    }

    #[test]
    fn test_scan_summary() {
        let mut summary = ScanSummary::default();
        summary.increment(Severity::Critical);
        summary.increment(Severity::High);
        summary.increment(Severity::Medium);
        assert_eq!(summary.total, 3);
        assert_eq!(summary.critical, 1);
    }
}