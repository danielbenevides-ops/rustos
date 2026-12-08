#!/usr/bin/env rust
//! SBOM Generator supporting CycloneDX, SPDX, and Syft formats

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use serde::{Deserialize, Serialize};
use anyhow::{Result, Context};
use chrono::Utc;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "format")]
pub enum SbomFormat {
    CycloneDx(CycloneDxSbom),
    Spdx(SpdxSbom),
    Syft(SyftSbom),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CycloneDxSbom {
    #[serde(rename = "bomFormat")]
    pub bom_format: String,
    #[serde(rename = "specVersion")]
    pub spec_version: String,
    #[serde(rename = "serialNumber")]
    pub serial_number: String,
    pub version: i32,
    pub metadata: CycloneDxMetadata,
    pub components: Vec<CycloneDxComponent>,
    pub services: Vec<CycloneDxService>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CycloneDxMetadata {
    pub timestamp: String,
    pub tools: Vec<CycloneDxTool>,
    pub component: Option<CycloneDxComponent>,
    pub authors: Vec<CycloneDxAuthor>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CycloneDxTool {
    pub vendor: String,
    pub name: String,
    pub version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CycloneDxAuthor {
    pub name: String,
    pub email: Option<String>,
    pub url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CycloneDxComponent {
    #[serde(rename = "type")]
    pub component_type: String,
    #[serde(rename = "bom-ref")]
    pub bom_ref: String,
    pub name: String,
    pub version: String,
    pub description: Option<String>,
    pub scope: Option<String>,
    pub hashes: Vec<CycloneDxHash>,
    pub licenses: Vec<CycloneDxLicense>,
    pub purl: Option<String>,
    pub external_references: Vec<CycloneDxExternalReference>,
    pub properties: Vec<CycloneDxProperty>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CycloneDxHash {
    #[serde(rename = "alg")]
    pub algorithm: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CycloneDxLicense {
    pub license: CycloneDxLicenseInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CycloneDxLicenseInfo {
    pub id: Option<String>,
    pub name: Option<String>,
    pub url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CycloneDxExternalReference {
    #[serde(rename = "type")]
    pub ref_type: String,
    pub url: String,
    pub comment: Option<String>,
    pub hashes: Option<Vec<CycloneDxHash>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CycloneDxProperty {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CycloneDxService {
    #[serde(rename = "bom-ref")]
    pub bom_ref: String,
    pub name: String,
    pub version: Option<String>,
    pub description: Option<String>,
    pub endpoints: Vec<String>,
    pub authenticated: bool,
    pub x_trust_boundary: bool,
    pub data: Vec<CycloneDxDataClassification>,
    pub services: Vec<CycloneDxService>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CycloneDxDataClassification {
    #[serde(rename = "type")]
    pub classification_type: String,
    pub classification: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpdxSbom {
    #[serde(rename = "spdxVersion")]
    pub spdx_version: String,
    #[serde(rename = "dataLicense")]
    pub data_license: String,
    #[serde(rename = "SPDXID")]
    pub spdx_id: String,
    pub name: String,
    #[serde(rename = "documentNamespace")]
    pub document_namespace: String,
    #[serde(rename = "creationInfo")]
    pub creation_info: SpdxCreationInfo,
    pub packages: Vec<SpdxPackage>,
    pub relationships: Vec<SpdxRelationship>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpdxCreationInfo {
    pub created: String,
    pub creators: Vec<String>,
    #[serde(rename = "licenseListVersion")]
    pub license_list_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpdxPackage {
    #[serde(rename = "SPDXID")]
    pub spdx_id: String,
    pub name: String,
    #[serde(rename = "downloadLocation")]
    pub download_location: String,
    #[serde(rename = "filesAnalyzed")]
    pub files_analyzed: bool,
    #[serde(rename = "licenseConcluded")]
    pub license_concluded: String,
    #[serde(rename = "licenseDeclared")]
    pub license_declared: String,
    #[serde(rename = "copyrightText")]
    pub copyright_text: String,
    pub version: Option<String>,
    #[serde(rename = "supplier")]
    pub supplier: Option<String>,
    #[serde(rename = "originator")]
    pub originator: Option<String>,
    #[serde(rename = "homepage")]
    pub homepage: Option<String>,
    #[serde(rename = "sourceInfo")]
    pub source_info: Option<String>,
    #[serde(rename = "licenseComments")]
    pub license_comments: Option<String>,
    #[serde(rename = "licenseInfoFromFiles")]
    pub license_info_from_files: Vec<String>,
    #[serde(rename = "checksums")]
    pub checksums: Vec<SpdxChecksum>,
    #[serde(rename = "externalRefs")]
    pub external_refs: Vec<SpdxExternalRef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpdxChecksum {
    pub algorithm: String,
    #[serde(rename = "checksumValue")]
    pub checksum_value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpdxExternalRef {
    #[serde(rename = "referenceCategory")]
    pub reference_category: String,
    #[serde(rename = "referenceType")]
    pub reference_type: String,
    #[serde(rename = "referenceLocator")]
    pub reference_locator: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpdxRelationship {
    #[serde(rename = "spdxElementId")]
    pub spdx_element_id: String,
    #[serde(rename = "relationshipType")]
    pub relationship_type: String,
    #[serde(rename = "relatedSpdxElement")]
    pub related_spdx_element: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyftSbom {
    pub artifacts: Vec<SyftArtifact>,
    #[serde(rename = "artifactRelationships")]
    pub artifact_relationships: Vec<SyftRelationship>,
    pub source: SyftSource,
    pub descriptor: SyftDescriptor,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyftArtifact {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(rename = "type")]
    pub artifact_type: String,
    pub locations: Vec<SyftLocation>,
    pub licenses: Vec<SyftLicense>,
    pub language: Option<String>,
    pub cpes: Vec<String>,
    pub purl: Option<String>,
    pub metadata: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyftLocation {
    pub path: String,
    #[serde(rename = "accessPath")]
    pub access_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyftLicense {
    pub value: String,
    #[serde(rename = "type")]
    pub license_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyftRelationship {
    pub parent: String,
    pub child: String,
    #[serde(rename = "type")]
    pub relationship_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyftSource {
    #[serde(rename = "type")]
    pub source_type: String,
    pub target: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyftDescriptor {
    pub name: String,
    pub version: String,
    pub configuration: serde_json::Value,
}

pub struct SbomGenerator {
    image: String,
    cache_dir: PathBuf,
}

impl SbomGenerator {
    pub fn new(image: String, cache_dir: PathBuf) -> Self {
        Self { image, cache_dir }
    }

    pub fn generate(&self, format: &str) -> Result<SbomFormat> {
        match format {
            "cyclonedx" => self.generate_cyclonedx(),
            "spdx" => self.generate_spdx(),
            "syft" => self.generate_syft(),
            _ => anyhow::bail!("Unsupported format: {}", format),
        }
    }

    fn generate_cyclonedx(&self) -> Result<SbomFormat> {
        let output = self.cache_dir.join("sbom-cyclonedx.json");
        let mut cmd = Command::new("syft");
        cmd.args([
            "-o", "cyclonedx-json",
            &self.image,
            "-o", output.to_str().unwrap()
        ]);
        let status = cmd.status().context("Failed to run syft")?;
        if !status.success() {
            anyhow::bail!("syft failed");
        }
        
        let content = std::fs::read_to_string(&output)?;
        let sbom: CycloneDxSbom = serde_json::from_str(&content)?;
        Ok(SbomFormat::CycloneDx(sbom))
    }

    fn generate_spdx(&self) -> Result<SbomFormat> {
        let output = self.cache_dir.join("sbom-spdx.json");
        let mut cmd = Command::new("syft");
        cmd.args([
            "-o", "spdx-json",
            &self.image,
            "-o", output.to_str().unwrap()
        ]);
        let status = cmd.status().context("Failed to run syft")?;
        if !status.success() {
            anyhow::bail!("syft failed");
        }
        
        let content = std::fs::read_to_string(&output)?;
        let sbom: SpdxSbom = serde_json::from_str(&content)?;
        Ok(SbomFormat::Spdx(sbom))
    }

    fn generate_syft(&self) -> Result<SbomFormat> {
        let output = self.cache_dir.join("sbom-syft.json");
        let mut cmd = Command::new("syft");
        cmd.args([
            "-o", "json",
            &self.image,
            "-o", output.to_str().unwrap()
        ]);
        let status = cmd.status().context("Failed to run syft")?;
        if !status.success() {
            anyhow::bail!("syft failed");
        }
        
        let content = std::fs::read_to_string(&output)?;
        let sbom: SyftSbom = serde_json::from_str(&content)?;
        Ok(SbomFormat::Syft(sbom))
    }

    pub fn generate_all(&self) -> Result<HashMap<String, SbomFormat>> {
        let mut results = HashMap::new();
        for format in ["cyclonedx", "spdx", "syft"] {
            results.insert(format.to_string(), self.generate(format)?);
        }
        Ok(results)
    }

    pub fn generate_from_xbps_template(&self, template_path: &Path) -> Result<SbomFormat> {
        let content = std::fs::read_to_string(template_path)?;
        let template: serde_yaml::Value = serde_yaml::from_str(&content)?;
        
        let mut sbom = CycloneDxSbom {
            bom_format: "CycloneDX".to_string(),
            spec_version: "1.5".to_string(),
            serial_number: format!("urn:uuid:{}", uuid::Uuid::new_v4()),
            version: 1,
            metadata: CycloneDxMetadata {
                timestamp: Utc::now().to_rfc3339(),
                tools: vec![
                    CycloneDxTool {
                        vendor: "rustos".to_string(),
                        name: "oci-builder".to_string(),
                        version: env!("CARGO_PKG_VERSION").to_string(),
                    }
                ],
                component: None,
                authors: vec![],
            },
            components: vec![],
            services: vec![],
        };

        if let Some(pkg) = template.get("package") {
            sbom.metadata.component = Some(self.package_to_component(pkg)?);
        }

        if let Some(deps) = template.get("dependencies").and_then(|d| d.as_sequence()) {
            for dep in deps {
                sbom.components.push(self.dependency_to_component(dep)?);
            }
        }

        Ok(SbomFormat::CycloneDx(sbom))
    }

    fn package_to_component(&self, pkg: &serde_yaml::Value) -> Result<CycloneDxComponent> {
        Ok(CycloneDxComponent {
            component_type: "application".to_string(),
            bom_ref: format!("pkg:{}", pkg["name"].as_str().unwrap_or("unknown")),
            name: pkg["name"].as_str().unwrap_or("unknown").to_string(),
            version: pkg["version"].as_str().unwrap_or("0.0.0").to_string(),
            description: pkg["description"].as_str().map(|s| s.to_string()),
            scope: Some("required".to_string()),
            hashes: vec![],
            licenses: vec![CycloneDxLicense {
                license: CycloneDxLicenseInfo {
                    id: pkg["license"].as_str().map(|s| s.to_string()),
                    name: None,
                    url: pkg["homepage"].as_str().map(|s| s.to_string()),
                }
            }],
            purl: Some(format!("pkg:generic/{}@{}", 
                pkg["name"].as_str().unwrap_or("unknown"),
                pkg["version"].as_str().unwrap_or("0.0.0")
            )),
            external_references: vec![],
            properties: vec![],
        })
    }

    fn dependency_to_component(&self, dep: &serde_yaml::Value) -> Result<CycloneDxComponent> {
        Ok(CycloneDxComponent {
            component_type: "library".to_string(),
            bom_ref: format!("pkg:{}", dep["name"].as_str().unwrap_or("unknown")),
            name: dep["name"].as_str().unwrap_or("unknown").to_string(),
            version: dep["version"].as_str().unwrap_or("").to_string(),
            description: None,
            scope: Some(match dep["kind"].as_str().unwrap_or("runtime") {
                "build" => "build",
                "test" => "test",
                _ => "required",
            }.to_string()),
            hashes: vec![],
            licenses: vec![],
            purl: Some(format!("pkg:xbps/{}@{}", 
                dep["name"].as_str().unwrap_or("unknown"),
                dep["version"].as_str().unwrap_or("")
            )),
            external_references: vec![],
            properties: vec![],
        })
    }
}

pub fn merge_sboms(sboms: Vec<SbomFormat>) -> Result<SbomFormat> {
    let mut merged = CycloneDxSbom {
        bom_format: "CycloneDX".to_string(),
        spec_version: "1.5".to_string(),
        serial_number: format!("urn:uuid:{}", uuid::Uuid::new_v4()),
        version: 1,
        metadata: CycloneDxMetadata {
            timestamp: Utc::now().to_rfc3339(),
            tools: vec![],
            component: None,
            authors: vec![],
        },
        components: vec![],
        services: vec![],
    };

    for sbom in sboms {
        match sbom {
            SbomFormat::CycloneDx(cdx) => {
                merged.components.extend(cdx.components);
                if merged.metadata.tools.is_empty() {
                    merged.metadata.tools = cdx.metadata.tools;
                }
            }
            _ => {}
        }
    }

    Ok(SbomFormat::CycloneDx(merged))
}

pub fn validate_sbom(sbom: &SbomFormat) -> Result<ValidationResult> {
    let mut result = ValidationResult {
        valid: true,
        errors: vec![],
        warnings: vec![],
    };

    match sbom {
        SbomFormat::CycloneDx(cdx) => {
            if cdx.bom_format != "CycloneDX" {
                result.errors.push("Invalid bomFormat".to_string());
                result.valid = false;
            }
            if cdx.spec_version != "1.5" && cdx.spec_version != "1.4" {
                result.warnings.push(format!("Unexpected specVersion: {}", cdx.spec_version));
            }
            if cdx.metadata.timestamp.is_empty() {
                result.errors.push("Missing timestamp".to_string());
                result.valid = false;
            }
            for comp in &cdx.components {
                if comp.name.is_empty() {
                    result.errors.push("Component missing name".to_string());
                    result.valid = false;
                }
                if comp.version.is_empty() {
                    result.warnings.push(format!("Component {} missing version", comp.name));
                }
            }
        }
        SbomFormat::Spdx(spdx) => {
            if spdx.spdx_version != "SPDX-2.3" {
                result.warnings.push(format!("Unexpected SPDX version: {}", spdx.spdx_version));
            }
        }
        SbomFormat::Syft(_) => {}
    }

    Ok(result)
}

#[derive(Debug, Serialize)]
pub struct ValidationResult {
    pub valid: bool,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

pub fn convert_sbom(sbom: SbomFormat, target_format: &str) -> Result<SbomFormat> {
    match (sbom, target_format) {
        (SbomFormat::CycloneDx(cdx), "spdx") => Ok(SbomFormat::Spdx(cyclonedx_to_spdx(cdx)?)),
        (SbomFormat::Spdx(spdx), "cyclonedx") => Ok(SbomFormat::CycloneDx(spdx_to_cyclonedx(spdx)?)),
        (sbom, fmt) if format!("{:?}", sbom).to_lowercase().contains(fmt) => Ok(sbom),
        _ => anyhow::bail!("Conversion not supported"),
    }
}

fn cyclonedx_to_spdx(cdx: CycloneDxSbom) -> Result<SpdxSbom> {
    let mut packages = Vec::new();
    let mut relationships = Vec::new();
    
    for (i, comp) in cdx.components.iter().enumerate() {
        let spdx_id = format!("SPDXRef-Package-{}", i);
        packages.push(SpdxPackage {
            spdx_id: spdx_id.clone(),
            name: comp.name.clone(),
            download_location: comp.purl.clone().unwrap_or_else(|| "NOASSERTION".to_string()),
            files_analyzed: false,
            license_concluded: comp.licenses.first()
                .and_then(|l| l.license.id.clone())
                .unwrap_or_else(|| "NOASSERTION".to_string()),
            license_declared: comp.licenses.first()
                .and_then(|l| l.license.id.clone())
                .unwrap_or_else(|| "NOASSERTION".to_string()),
            copyright_text: "NOASSERTION".to_string(),
            version: Some(comp.version.clone()),
            supplier: None,
            originator: None,
            homepage: comp.external_references.first().map(|r| r.url.clone()),
            source_info: None,
            license_comments: None,
            license_info_from_files: vec![],
            checksums: comp.hashes.iter().map(|h| SpdxChecksum {
                algorithm: h.algorithm.clone(),
                checksum_value: h.content.clone(),
            }).collect(),
            external_refs: comp.external_references.iter().map(|r| SpdxExternalRef {
                reference_category: "PACKAGE-MANAGER".to_string(),
                reference_type: r.ref_type.clone(),
                reference_locator: r.url.clone(),
            }).collect(),
        });
        
        if let Some(main) = &cdx.metadata.component {
            if comp.bom_ref != main.bom_ref {
                relationships.push(SpdxRelationship {
                    spdx_element_id: format!("SPDXRef-Package-main"),
                    relationship_type: "DEPENDS_ON".to_string(),
                    related_spdx_element: spdx_id,
                });
            }
        }
    }

    Ok(SpdxSbom {
        spdx_version: "SPDX-2.3".to_string(),
        data_license: "CC0-1.0".to_string(),
        spdx_id: "SPDXRef-DOCUMENT".to_string(),
        name: cdx.metadata.component.as_ref().map(|c| c.name.clone()).unwrap_or_else(|| "Unknown".to_string()),
        document_namespace: format!("https://rustos.org/sbom/{}", uuid::Uuid::new_v4()),
        creation_info: SpdxCreationInfo {
            created: cdx.metadata.timestamp,
            creators: vec!["Tool: rustos-oci-builder".to_string()],
            license_list_version: "3.21".to_string(),
        },
        packages,
        relationships,
    })
}

fn spdx_to_cyclonedx(spdx: SpdxSbom) -> Result<CycloneDxSbom> {
    let mut components = Vec::new();
    
    for pkg in spdx.packages {
        components.push(CycloneDxComponent {
            component_type: "library".to_string(),
            bom_ref: pkg.spdx_id.clone(),
            name: pkg.name,
            version: pkg.version.unwrap_or_default(),
            description: pkg.source_info,
            scope: Some("required".to_string()),
            hashes: pkg.checksums.iter().map(|c| CycloneDxHash {
                algorithm: c.algorithm.clone(),
                content: c.checksum_value.clone(),
            }).collect(),
            licenses: vec![CycloneDxLicense {
                license: CycloneDxLicenseInfo {
                    id: Some(pkg.license_declared),
                    name: None,
                    url: pkg.homepage,
                }
            }],
            purl: pkg.external_refs.first().map(|r| r.reference_locator.clone()),
            external_references: pkg.external_refs.iter().map(|r| CycloneDxExternalReference {
                ref_type: r.reference_type.clone(),
                url: r.reference_locator.clone(),
                comment: None,
                hashes: None,
            }).collect(),
            properties: vec![],
        });
    }

    Ok(CycloneDxSbom {
        bom_format: "CycloneDX".to_string(),
        spec_version: "1.5".to_string(),
        serial_number: format!("urn:uuid:{}", uuid::Uuid::new_v4()),
        version: 1,
        metadata: CycloneDxMetadata {
            timestamp: spdx.creation_info.created,
            tools: vec![CycloneDxTool {
                vendor: "rustos".to_string(),
                name: "oci-builder".to_string(),
                version: env!("CARGO_PKG_VERSION").to_string(),
            }],
            component: None,
            authors: vec![],
        },
        components,
        services: vec![],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cyclonedx_component() {
        let comp = CycloneDxComponent {
            component_type: "library".to_string(),
            bom_ref: "pkg:test@1.0".to_string(),
            name: "test".to_string(),
            version: "1.0".to_string(),
            description: None,
            scope: Some("required".to_string()),
            hashes: vec![],
            licenses: vec![],
            purl: Some("pkg:generic/test@1.0".to_string()),
            external_references: vec![],
            properties: vec![],
        };
        assert_eq!(comp.name, "test");
    }
}