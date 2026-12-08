//! Supply chain security checks

use crate::common::*;
use async_trait::async_trait;
use anyhow::{Result, Context};
use std::collections::HashMap;
use std::path::Path;

/// Supply chain security check suite
pub struct SupplyChainChecks {
    checks: Vec<Box<dyn SupplyChainCheck>>,
}

impl SupplyChainChecks {
    pub fn new() -> Self {
        let mut checks: Vec<Box<dyn SupplyChainCheck>> = Vec::new();
        
        checks.push(Box::new(ReproducibleBuildsCheck));
        checks.push(Box::new(SbomCheck));
        checks.push(Box::new(PackageSigningCheck));
        checks.push(Box::new(DependencyCheck));
        checks.push(Box::new(LockfileCheck));
        checks.push(Box::new(VendorCheck));
        checks.push(Box::new(SourceVerificationCheck));
        checks.push(Box::new(BuildEnvironmentCheck));
        checks.push(Box::new(ArtifactIntegrityCheck));
        checks.push(Box::new(ProvenanceCheck));
        checks.push(Box::new(SlsaCheck));
        checks.push(Box::new(SigstoreCheck));
        checks.push(Box::new(UpdateVerificationCheck));
        checks.push(Box::new(PinningCheck));
        
        Self { checks }
    }

    pub fn all_checks(&self) -> &[Box<dyn SupplyChainCheck>] {
        &self.checks
    }
}

#[async_trait]
pub trait SupplyChainCheck: Send + Sync {
    fn metadata(&self) -> CheckMetadata;
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>>;
}

/// Helper to find project files
fn find_project_files() -> Vec<ProjectFile> {
    let mut files = Vec::new();
    let search_paths = vec!["."];
    
    for path in search_paths {
        if let Ok(entries) = walkdir::WalkDir::new(path).max_depth(3).into_iter().filter_map(|e| e.ok()) {
            for entry in entries {
                let path = entry.path();
                if path.is_file() {
                    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                    if matches!(name, 
                        "Cargo.toml" | "Cargo.lock" | "package.json" | "package-lock.json" | "yarn.lock" | "pnpm-lock.yaml" |
                        "go.mod" | "go.sum" | "pom.xml" | "build.gradle" | "build.gradle.kts" | "gradle.lockfile" |
                        "requirements.txt" | "requirements.lock" | "Pipfile" | "Pipfile.lock" | "poetry.lock" |
                        "composer.json" | "composer.lock" | "Gemfile" | "Gemfile.lock" |
                        "setup.py" | "setup.cfg" | "pyproject.toml" | "setup.py" |
                        "Makefile" | "CMakeLists.txt" | "meson.build" |
                        "Dockerfile" | "Containerfile" | "docker-compose.yml" | "docker-compose.yaml" |
                        "SBOM.json" | "sbom.json" | "sbom.spdx.json" | "sbom.cyclonedx.json" |
                        ".sigstore" | "cosign.pub" | "cosign.key"
                    ) {
                        files.push(ProjectFile {
                            path: path.to_path_buf(),
                            name: name.to_string(),
                            content: std::fs::read_to_string(path).ok(),
                        });
                    }
                }
            }
        }
    }
    
    files
}

#[derive(Debug, Clone)]
struct ProjectFile {
    path: PathBuf,
    name: String,
    content: Option<String>,
}

use std::path::PathBuf;

// ============================================================================
// Individual Checks
// ============================================================================

pub struct ReproducibleBuildsCheck;
#[async_trait]
impl SupplyChainCheck for ReproducibleBuildsCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "SUPPLY-CHAIN-REPRODUCIBLE".to_string(),
            name: "Reproducible Builds".to_string(),
            description: "Checks for reproducible build configuration".to_string(),
            category: AuditCategory::SupplyChain,
            severity: Severity::High,
            references: vec!["https://reproducible-builds.org/".to_string()],
            tags: vec!["reproducible".to_string(), "build".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let files = find_project_files();
        let mut issues = Vec::new();
        let mut good = Vec::new();
        
        for file in &files {
            if let Some(content) = &file.content {
                match file.name.as_str() {
                    "Cargo.toml" => {
                        if content.contains("CARGO_BUILD_RUSTFLAGS") || content.contains("RUSTFLAGS") {
                            if content.contains("-Z reproducible") || content.contains("-Ztrim-diagnostics") {
                                good.push("Rust: Reproducible flags found".to_string());
                            } else {
                                issues.push("Rust: Consider adding reproducible build flags".to_string());
                            }
                        }
                        if content.contains("strip = true") || content.contains("strip = \"debuginfo\"") {
                            good.push("Rust: Strip enabled".to_string());
                        }
                    }
                    "Dockerfile" | "Containerfile" => {
                        if content.contains("SOURCE_DATE_EPOCH") {
                            good.push("Docker: SOURCE_DATE_EPOCH used".to_string());
                        } else {
                            issues.push("Docker: Consider using SOURCE_DATE_EPOCH".to_string());
                        }
                        if content.contains("--reproducible") || content.contains("reproducible=true") {
                            good.push("Docker: Reproducible flag used".to_string());
                        }
                    }
                    "Makefile" => {
                        if content.contains("SOURCE_DATE_EPOCH") {
                            good.push("Make: SOURCE_DATE_EPOCH used".to_string());
                        }
                    }
                    _ => {}
                }
            }
        }
        
        // Check for tools
        let reprotest = which::which("reprotest").is_ok();
        let diffoscope = which::which("diffoscope").is_ok();
        let strip = which::which("strip").is_ok();
        
        let passed = issues.is_empty() && (reprotest || diffoscope);
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Reproducible Builds: issues={}, tools(reprotest={}, diffoscope={})", 
                issues.len(), reprotest, diffoscope),
            details: Some(serde_json::json!({
                "issues": issues,
                "good": good,
                "tools": {
                    "reprotest": reprotest,
                    "diffoscope": diffoscope,
                    "strip": strip,
                },
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct SbomCheck;
#[async_trait]
impl SupplyChainCheck for SbomCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "SUPPLY-CHAIN-SBOM".to_string(),
            name: "Software Bill of Materials (SBOM)".to_string(),
            description: "Checks for SBOM generation and availability".to_string(),
            category: AuditCategory::SupplyChain,
            severity: Severity::High,
            references: vec!["https://ntia.gov/SBOM".to_string()],
            tags: vec!["sbom".to_string(), "inventory".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let files = find_project_files();
        let mut sbom_files = Vec::new();
        let mut generators = Vec::new();
        
        for file in &files {
            if file.name.starts_with("SBOM") || file.name.starts_with("sbom") {
                sbom_files.push(file.path.display().to_string());
            }
            if file.name == "Cargo.toml" {
                if let Some(content) = &file.content {
                    if content.contains("cargo-sbom") || content.contains("cargo-audit") {
                        generators.push("cargo-sbom".to_string());
                    }
                }
            }
            if file.name == "package.json" {
                if let Some(content) = &file.content {
                    if content.contains("@cyclonedx/bom") || content.contains("@spdx/tools") {
                        generators.push("npm-sbom".to_string());
                    }
                }
            }
        }
        
        // Check for tools
        let syft = which::which("syft").is_ok();
        let cyclonedx = which::which("cyclonedx-cli").is_ok() || which::which("cyclonedx-go").is_ok();
        let spdx = which::which("spdx-sbom-generator").is_ok();
        let trivy = which::which("trivy").is_ok(); // trivy can generate SBOM
        
        let passed = !sbom_files.is_empty() || syft || cyclonedx || spdx || trivy;
        let severity = if !sbom_files.is_empty() { Severity::Info }
            else if syft || cyclonedx || spdx || trivy { Severity::Medium }
            else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("SBOM: files={}, tools(syft={}, cyclonedx={}, spdx={}, trivy={})",
                sbom_files.len(), syft, cyclonedx, spdx, trivy),
            details: Some(serde_json::json!({
                "sbom_files": sbom_files,
                "generators": generators,
                "tools": {
                    "syft": syft,
                    "cyclonedx": cyclonedx,
                    "spdx": spdx,
                    "trivy": trivy,
                },
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct PackageSigningCheck;
#[async_trait]
impl SupplyChainCheck for PackageSigningCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "SUPPLY-CHAIN-PACKAGE-SIGNING".to_string(),
            name: "Package Signing".to_string(),
            description: "Checks if packages/artifacts are signed".to_string(),
            category: AuditCategory::SupplyChain,
            severity: Severity::Critical,
            references: vec![],
            tags: vec!["signing".to_string(), "verification".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let files = find_project_files();
        let mut signing_configs = Vec::new();
        
        for file in &files {
            if let Some(content) = &file.content {
                match file.name.as_str() {
                    "Cargo.toml" => {
                        if content.contains("signing") || content.contains("gpg") {
                            signing_configs.push("Cargo: signing config found".to_string());
                        }
                    }
                    "package.json" => {
                        if content.contains("\"sign\"") || content.contains("npm sign") {
                            signing_configs.push("npm: signing script found".to_string());
                        }
                    }
                    "pom.xml" => {
                        if content.contains("gpg:sign") || content.contains("pgp:sign") {
                            signing_configs.push("Maven: GPG signing found".to_string());
                        }
                    }
                    "build.gradle" | "build.gradle.kts" => {
                        if content.contains("signing") && content.contains("pgp") {
                            signing_configs.push("Gradle: PGP signing found".to_string());
                        }
                    }
                    _ => {}
                }
            }
        }
        
        // Check for cosign/sigstore
        let cosign = which::which("cosign").is_ok();
        let sigstore = Path::new(".sigstore").exists();
        let gpg = which::which("gpg").is_ok() || which::which("gpg2").is_ok();
        
        // Check for signed artifacts in dist/target
        let mut signed_artifacts = 0;
        for dir in &["target", "dist", "build", "out"] {
            if let Ok(entries) = std::fs::read_dir(dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.extension().map(|e| e == "asc" || e == "sig" || e == "signature").unwrap_or(false) {
                        signed_artifacts += 1;
                    }
                }
            }
        }
        
        let passed = signed_artifacts > 0 || cosign || sigstore;
        let severity = if signed_artifacts > 0 { Severity::Info }
            else if cosign || sigstore { Severity::Medium }
            else { Severity::Critical };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Package Signing: artifacts={}, cosign={}, sigstore={}, gpg={}",
                signed_artifacts, cosign, sigstore, gpg),
            details: Some(serde_json::json!({
                "signing_configs": signing_configs,
                "signed_artifacts": signed_artifacts,
                "tools": {
                    "cosign": cosign,
                    "sigstore": sigstore,
                    "gpg": gpg,
                },
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct DependencyCheck;
#[async_trait]
impl SupplyChainCheck for DependencyCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "SUPPLY-CHAIN-DEPENDENCY".to_string(),
            name: "Dependency Security".to_string(),
            description: "Checks for vulnerable or outdated dependencies".to_string(),
            category: AuditCategory::SupplyChain,
            severity: Severity::High,
            references: vec![],
            tags: vec!["dependencies".to_string(), "vulnerabilities".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        // Check for vulnerability scanners
        let cargo_audit = which::which("cargo-audit").is_ok();
        let npm_audit = which::which("npm").is_ok();
        let pip_audit = which::which("pip-audit").is_ok();
        let osv_scanner = which::which("osv-scanner").is_ok();
        let trivy = which::which("trivy").is_ok();
        let grype = which::which("grype").is_ok();
        let dependabot = Path::new(".github/dependabot.yml").exists() || Path::new(".github/dependabot.yaml").exists();
        
        let mut vuln_count = 0;
        let mut details = Vec::new();
        
        // Run cargo audit if available
        if cargo_audit {
            if let Ok(output) = std::process::Command::new("cargo-audit")
                .args(["--json"]).output() {
                if let Ok(json) = serde_json::from_slice::<serde_json::Value>(&output.stdout) {
                    if let Some(vulns) = json.get("vulnerabilities").and_then(|v| v.as_array()) {
                        vuln_count += vulns.len();
                        details.push(serde_json::json!({
                            "scanner": "cargo-audit",
                            "vulnerabilities": vulns.len(),
                        }));
                    }
                }
            }
        }
        
        // Run npm audit
        if npm_audit && Path::new("package.json").exists() {
            if let Ok(output) = std::process::Command::new("npm")
                .args(["audit", "--json"]).output() {
                if let Ok(json) = serde_json::from_slice::<serde_json::Value>(&output.stdout) {
                    if let Some(metadata) = json.get("metadata").and_then(|v| v.get("vulnerabilities")).and_then(|v| v.as_object()) {
                        let count: usize = metadata.values().filter_map(|v| v.as_u64()).sum::<u64>() as usize;
                        vuln_count += count;
                        details.push(serde_json::json!({
                            "scanner": "npm-audit",
                            "vulnerabilities": count,
                        }));
                    }
                }
            }
        }
        
        // Run pip-audit
        if pip_audit && Path::new("requirements.txt").exists() {
            if let Ok(output) = std::process::Command::new("pip-audit")
                .args(["-f", "json"]).output() {
                if let Ok(json) = serde_json::from_slice::<serde_json::Value>(&output.stdout) {
                    if let Some(vulns) = json.as_array() {
                        vuln_count += vulns.len();
                        details.push(serde_json::json!({
                            "scanner": "pip-audit",
                            "vulnerabilities": vulns.len(),
                        }));
                    }
                }
            }
        }
        
        let passed = vuln_count == 0;
        let severity = if passed { Severity::Info }
            else if vuln_count <= 5 { Severity::Medium }
            else if vuln_count <= 20 { Severity::High }
            else { Severity::Critical };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Dependencies: {} vulnerabilities found, scanners(cargo-audit={}, npm={}, pip={}, osv={}, trivy={}, grype={}, dependabot={})",
                vuln_count, cargo_audit, npm_audit, pip_audit, osv_scanner, trivy, grype, dependabot),
            details: Some(serde_json::json!({
                "vulnerability_count": vuln_count,
                "scanners": {
                    "cargo_audit": cargo_audit,
                    "npm_audit": npm_audit,
                    "pip_audit": pip_audit,
                    "osv_scanner": osv_scanner,
                    "trivy": trivy,
                    "grype": grype,
                    "dependabot": dependabot,
                },
                "details": details,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct LockfileCheck;
#[async_trait]
impl SupplyChainCheck for LockfileCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "SUPPLY-CHAIN-LOCKFILE".to_string(),
            name: "Lockfile Integrity".to_string(),
            description: "Checks for lockfile presence and integrity verification".to_string(),
            category: AuditCategory::SupplyChain,
            severity: Severity::High,
            references: vec![],
            tags: vec!["lockfile".to_string(), "integrity".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let lockfiles = vec![
            ("Cargo.lock", "Rust"),
            ("package-lock.json", "npm"),
            ("yarn.lock", "Yarn"),
            ("pnpm-lock.yaml", "pnpm"),
            ("go.sum", "Go"),
            ("poetry.lock", "Poetry"),
            ("Pipfile.lock", "Pipenv"),
            ("composer.lock", "Composer"),
            ("Gemfile.lock", "Bundler"),
            ("gradle.lockfile", "Gradle"),
        ];
        
        let mut present = Vec::new();
        let mut missing = Vec::new();
        let mut with_integrity = 0;
        
        for (name, ecosystem) in lockfiles {
            if Path::new(name).exists() {
                present.push(format!("{} ({})", name, ecosystem));
                
                // Check for integrity hashes
                if let Ok(content) = std::fs::read_to_string(name) {
                    if content.contains("sha256") || content.contains("sha512") || 
                       content.contains("integrity") || content.contains("checksum") {
                        with_integrity += 1;
                    }
                }
            } else {
                missing.push(format!("{} ({})", name, ecosystem));
            }
        }
        
        let passed = missing.is_empty() && with_integrity == present.len();
        let severity = if missing.is_empty() && with_integrity == present.len() { Severity::Info }
            else if missing.is_empty() { Severity::Medium }
            else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Lockfiles: present={}, with_integrity={}, missing={}",
                present.len(), with_integrity, missing.len()),
            details: Some(serde_json::json!({
                "present": present,
                "with_integrity": with_integrity,
                "missing": missing,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct VendorCheck;
#[async_trait]
impl SupplyChainCheck for VendorCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "SUPPLY-CHAIN-VENDOR".to_string(),
            name: "Vendor Directory".to_string(),
            description: "Checks for vendored dependencies (reduces supply chain risk)".to_string(),
            category: AuditCategory::SupplyChain,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["vendor".to_string(), "vendoring".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let vendor_dirs = vec!["vendor", "vendor/", "third_party", "third-party", "deps", "dependencies"];
        let mut found = Vec::new();
        
        for dir in vendor_dirs {
            if Path::new(dir).exists() {
                found.push(dir.to_string());
            }
        }
        
        // Check for cargo vendor
        let cargo_vendor = Path::new("Cargo.toml").exists() && 
            which::which("cargo").is_ok() &&
            std::process::Command::new("cargo").args(["vendor", "--help"]).output().map(|o| o.status.success()).unwrap_or(false);
        
        // Check for go mod vendor
        let go_vendor = Path::new("go.mod").exists() && Path::new("vendor").exists();
        
        // Check for npm/yarn offline mirror
        let npm_offline = Path::new(".npm-offline").exists() || Path::new(".yarn-offline").exists();
        
        let passed = !found.is_empty() || cargo_vendor || go_vendor || npm_offline;
        let severity = if passed { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Vendor: dirs={}, cargo_vendor={}, go_vendor={}, npm_offline={}",
                found.len(), cargo_vendor, go_vendor, npm_offline),
            details: Some(serde_json::json!({
                "vendor_dirs": found,
                "cargo_vendor": cargo_vendor,
                "go_vendor": go_vendor,
                "npm_offline": npm_offline,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct SourceVerificationCheck;
#[async_trait]
impl SupplyChainCheck for SourceVerificationCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "SUPPLY-CHAIN-SOURCE-VERIFICATION".to_string(),
            name: "Source Verification".to_string(),
            description: "Checks for source code verification (checksums, signatures)".to_string(),
            category: AuditCategory::SupplyChain,
            severity: Severity::High,
            references: vec![],
            tags: vec!["verification".to_string(), "checksums".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let files = find_project_files();
        let mut verification = Vec::new();
        
        for file in &files {
            if let Some(content) = &file.content {
                match file.name.as_str() {
                    "Cargo.toml" => {
                        if content.contains("verify") || content.contains("checksum") {
                            verification.push("Cargo: verification config".to_string());
                        }
                    }
                    "go.mod" => {
                        if content.contains("checksum") || content.contains("verify") {
                            verification.push("Go: checksums in go.mod".to_string());
                        }
                    }
                    "Dockerfile" | "Containerfile" => {
                        if content.contains("--checksum") || content.contains("sha256:") {
                            verification.push("Docker: base image checksums".to_string());
                        }
                    }
                    _ => {}
                }
            }
        }
        
        // Check for SLSA verification
        let slsa_verifier = which::which("slsa-verifier").is_ok();
        
        let passed = !verification.is_empty() || slsa_verifier;
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Source Verification: configs={}, slsa_verifier={}", verification.len(), slsa_verifier),
            details: Some(serde_json::json!({
                "verification_configs": verification,
                "slsa_verifier": slsa_verifier,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct BuildEnvironmentCheck;
#[async_trait]
impl SupplyChainCheck for BuildEnvironmentCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "SUPPLY-CHAIN-BUILD-ENV".to_string(),
            name: "Build Environment Security".to_string(),
            description: "Checks build environment for security hardening".to_string(),
            category: AuditCategory::SupplyChain,
            severity: Severity::High,
            references: vec![],
            tags: vec!["build".to_string(), "environment".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        // Check for hermetic builds
        let bazel = which::which("bazel").is_ok();
        let nix = which::which("nix").is_ok() || which::which("nix-shell").is_ok();
        let docker = which::which("docker").is_ok();
        let buildkit = docker && std::process::Command::new("docker").args(["buildx", "version"]).output().map(|o| o.status.success()).unwrap_or(false);
        
        // Check CI/CD configs
        let github_actions = Path::new(".github/workflows").exists();
        let gitlab_ci = Path::new(".gitlab-ci.yml").exists();
        let jenkins = Path::new("Jenkinsfile").exists();
        
        let mut ci_security = Vec::new();
        
        if github_actions {
            for entry in walkdir::WalkDir::new(".github/workflows").into_iter().filter_map(|e| e.ok()) {
                let path = entry.path();
                if path.extension().map(|e| e == "yml" || e == "yaml").unwrap_or(false) {
                    if let Ok(content) = std::fs::read_to_string(path) {
                        if content.contains("permissions:") && content.contains("contents: read") {
                            ci_security.push("GitHub Actions: least privilege permissions".to_string());
                        }
                        if content.contains("actions/checkout") && content.contains("persist-credentials: false") {
                            ci_security.push("GitHub Actions: no credential persistence".to_string());
                        }
                        if content.contains("cosign") || content.contains("sigstore") {
                            ci_security.push("GitHub Actions: signing workflow".to_string());
                        }
                        if content.contains("slsa") || content.contains("provenance") {
                            ci_security.push("GitHub Actions: SLSA provenance".to_string());
                        }
                    }
                }
            }
        }
        
        let passed = (bazel || nix || buildkit) && !ci_security.is_empty();
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Build Env: hermetic(bazel={}, nix={}, buildkit={}), CI security={}",
                bazel, nix, buildkit, ci_security.len()),
            details: Some(serde_json::json!({
                "hermetic": { "bazel": bazel, "nix": nix, "buildkit": buildkit },
                "ci": { "github": github_actions, "gitlab": gitlab_ci, "jenkins": jenkins },
                "ci_security": ci_security,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct ArtifactIntegrityCheck;
#[async_trait]
impl SupplyChainCheck for ArtifactIntegrityCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "SUPPLY-CHAIN-ARTIFACT-INTEGRITY".to_string(),
            name: "Artifact Integrity".to_string(),
            description: "Checks for artifact integrity verification (checksums, signatures)".to_string(),
            category: AuditCategory::SupplyChain,
            severity: Severity::Critical,
            references: vec![],
            tags: vec!["integrity".to_string(), "artifacts".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let mut artifacts_with_checksum = 0;
        let mut total_artifacts = 0;
        
        for dir in &["target", "dist", "build", "out", "release", "artifacts"] {
            if let Ok(entries) = std::fs::read_dir(dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_file() {
                        total_artifacts += 1;
                        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
                        if matches!(ext, "tar" | "gz" | "zip" | "whl" | "jar" | "war" | "ear" | "apk" | "deb" | "rpm" | "exe" | "msi" | "dmg" | "pkg" | "AppImage" | "bin" | "so" | "dll" | "dylib") {
                            // Check for checksum file
                            let checksum_path = path.with_extension(format!("{}.sha256", ext));
                            let checksum_path2 = path.with_extension(format!("{}.sha512", ext));
                            let sig_path = path.with_extension(format!("{}.asc", ext));
                            let sig_path2 = path.with_extension(format!("{}.sig", ext));
                            
                            if checksum_path.exists() || checksum_path2.exists() || sig_path.exists() || sig_path2.exists() {
                                artifacts_with_checksum += 1;
                            }
                        }
                    }
                }
            }
        }
        
        let passed = total_artifacts == 0 || artifacts_with_checksum == total_artifacts;
        let severity = if total_artifacts == 0 { Severity::Info }
            else if artifacts_with_checksum == total_artifacts { Severity::Info }
            else if artifacts_with_checksum > 0 { Severity::Medium }
            else { Severity::Critical };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Artifact Integrity: {}/{} artifacts have checksums/signatures", artifacts_with_checksum, total_artifacts),
            details: Some(serde_json::json!({
                "total_artifacts": total_artifacts,
                "with_integrity": artifacts_with_checksum,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct ProvenanceCheck;
#[async_trait]
impl SupplyChainCheck for ProvenanceCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "SUPPLY-CHAIN-PROVENANCE".to_string(),
            name: "Build Provenance".to_string(),
            description: "Checks for build provenance generation (SLSA)".to_string(),
            category: AuditCategory::SupplyChain,
            severity: Severity::High,
            references: vec!["https://slsa.dev/".to_string()],
            tags: vec!["provenance".to_string(), "slsa".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        // Check for provenance files
        let mut provenance_files = Vec::new();
        for dir in &["target", "dist", "build", "out", "."] {
            if let Ok(entries) = std::fs::read_dir(dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                    if name.contains("provenance") || name.contains("attestation") || name.ends_with(".intoto.jsonl") {
                        provenance_files.push(path.display().to_string());
                    }
                }
            }
        }
        
        // Check for SLSA GitHub Actions
        let slsa_github = Path::new(".github/workflows").exists() && {
            let mut found = false;
            if let Ok(entries) = std::fs::read_dir(".github/workflows") {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if let Ok(content) = std::fs::read_to_string(path) {
                        if content.contains("slsa-framework/slsa-github-generator") || content.contains("provenance") {
                            found = true;
                            break;
                        }
                    }
                }
            }
            found
        };
        
        // Check for sigstore/cosign provenance
        let cosign = which::which("cosign").is_ok();
        
        let passed = !provenance_files.is_empty() || slsa_github || cosign;
        let severity = if !provenance_files.is_empty() { Severity::Info }
            else if slsa_github || cosign { Severity::Medium }
            else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Provenance: files={}, slsa_github={}, cosign={}", provenance_files.len(), slsa_github, cosign),
            details: Some(serde_json::json!({
                "provenance_files": provenance_files,
                "slsa_github_actions": slsa_github,
                "cosign": cosign,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct SlsaCheck;
#[async_trait]
impl SupplyChainCheck for SlsaCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "SUPPLY-CHAIN-SLSA".to_string(),
            name: "SLSA Compliance".to_string(),
            description: "Checks for Supply Chain Levels for Software Artifacts (SLSA) compliance".to_string(),
            category: AuditCategory::SupplyChain,
            severity: Severity::High,
            references: vec!["https://slsa.dev/".to_string()],
            tags: vec!["slsa".to_string(), "supply-chain".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let mut level = 0;
        let mut checks = Vec::new();
        
        // Level 1: Build process documented
        let has_build_script = Path::new("Makefile").exists() || Path::new("build.sh").exists() || 
            Path::new("build.ps1").exists() || Path::new("CMakeLists.txt").exists() ||
            Path::new("Cargo.toml").exists() || Path::new("package.json").exists() ||
            Path::new("pom.xml").exists() || Path::new("build.gradle").exists();
        if has_build_script {
            level = 1;
            checks.push("L1: Build process documented");
        }
        
        // Level 2: Tamper-resistant build
        let has_ci = Path::new(".github/workflows").exists() || Path::new(".gitlab-ci.yml").exists() || Path::new("Jenkinsfile").exists();
        let has_version_control = Path::new(".git").exists();
        if has_ci && has_version_control {
            level = 2;
            checks.push("L2: Version controlled + CI");
        }
        
        // Level 3: Hardened build
        let hermetic = which::which("bazel").is_ok() || which::which("nix").is_ok();
        let reproducible = which::which("reprotest").is_ok() || which::which("diffoscope").is_ok();
        let provenance = which::which("slsa-verifier").is_ok() || Path::new(".github/workflows").exists(); // Would check for SLSA action
        if hermetic && reproducible && provenance {
            level = 3;
            checks.push("L3: Hermetic + reproducible + provenance");
        }
        
        // Level 4: Two-person review + hermetic build
        // Would need more checks
        
        let passed = level >= 2;
        let severity = match level {
            0 => Severity::High,
            1 => Severity::Medium,
            2 => Severity::Low,
            3 => Severity::Info,
            _ => Severity::Info,
        };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("SLSA: Level {} - {}", level, checks.join(", ")),
            details: Some(serde_json::json!({
                "level": level,
                "checks": checks,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct SigstoreCheck;
#[async_trait]
impl SupplyChainCheck for SigstoreCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "SUPPLY-CHAIN-SIGSTORE".to_string(),
            name: "Sigstore/Cosign".to_string(),
            description: "Checks for Sigstore keyless signing and verification".to_string(),
            category: AuditCategory::SupplyChain,
            severity: Severity::High,
            references: vec!["https://sigstore.dev/".to_string()],
            tags: vec!["sigstore".to_string(), "cosign".to_string(), "keyless".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let cosign = which::which("cosign").is_ok();
        let rekor = which::which("rekor-cli").is_ok();
        let fulcio = which::which("fulcio").is_ok();
        
        let sigstore_dir = Path::new(".sigstore").exists();
        let cosign_pub = Path::new("cosign.pub").exists();
        let cosign_key = Path::new("cosign.key").exists();
        
        // Check CI for cosign
        let cosign_ci = false; // Would check workflow files
        
        let passed = cosign && (sigstore_dir || cosign_pub || cosign_ci);
        let severity = if cosign && sigstore_dir { Severity::Info }
            else if cosign { Severity::Medium }
            else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Sigstore: cosign={}, rekor={}, fulcio={}, .sigstore={}, cosign.pub={}",
                cosign, rekor, fulcio, sigstore_dir, cosign_pub),
            details: Some(serde_json::json!({
                "cosign": cosign,
                "rekor": rekor,
                "fulcio": fulcio,
                "sigstore_dir": sigstore_dir,
                "cosign_pub": cosign_pub,
                "cosign_key": cosign_key,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct UpdateVerificationCheck;
#[async_trait]
impl SupplyChainCheck for UpdateVerificationCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "SUPPLY-CHAIN-UPDATE-VERIFICATION".to_string(),
            name: "Update Verification".to_string(),
            description: "Checks for update verification mechanisms (auto-update signatures)".to_string(),
            category: AuditCategory::SupplyChain,
            severity: Severity::High,
            references: vec![],
            tags: vec!["update".to_string(), "verification".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        // Check for auto-update frameworks with verification
        let tauri = Path::new("tauri.conf.json").exists();
        let electron = Path::new("package.json").exists() && {
            std::fs::read_to_string("package.json")
                .map(|c| c.contains("electron") || c.contains("electron-builder"))
                .unwrap_or(false)
        };
        let flutter = Path::new("pubspec.yaml").exists();
        
        let mut update_verification = Vec::new();
        
        if tauri {
            update_verification.push("Tauri: built-in signature verification".to_string());
        }
        if electron {
            update_verification.push("Electron: check for electron-updater with signing".to_string());
        }
        
        // Check for custom update mechanisms
        let custom_update = false; // Would need code analysis
        
        let passed = !update_verification.is_empty();
        let severity = if passed { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Update Verification: mechanisms={}", update_verification.len()),
            details: Some(serde_json::json!({
                "mechanisms": update_verification,
                "tauri": tauri,
                "electron": electron,
                "flutter": flutter,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct PinningCheck;
#[async_trait]
impl SupplyChainCheck for PinningCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "SUPPLY-CHAIN-PINNING".to_string(),
            name: "Dependency Pinning".to_string(),
            description: "Checks if dependencies are pinned to specific versions/hashes".to_string(),
            category: AuditCategory::SupplyChain,
            severity: Severity::High,
            references: vec![],
            tags: vec!["pinning".to_string(), "versions".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let files = find_project_files();
        let mut pinned = 0;
        let mut unpinned = 0;
        
        for file in &files {
            if let Some(content) = &file.content {
                match file.name.as_str() {
                    "Cargo.toml" => {
                        // Check for version ranges vs exact versions
                        for line in content.lines() {
                            if line.contains('=') && !line.trim().starts_with('#') {
                                if line.contains("*") || line.contains("^") || line.contains("~") || line.contains(">") || line.contains("<") {
                                    unpinned += 1;
                                } else if line.contains("version") && !line.contains("path") && !line.contains("git") {
                                    pinned += 1;
                                }
                            }
                        }
                    }
                    "package.json" => {
                        if let Ok(json) = serde_json::from_str::<serde_json::Value>(content) {
                            for dep_type in &["dependencies", "devDependencies", "peerDependencies"] {
                                if let Some(deps) = json.get(*dep_type).and_then(|v| v.as_object()) {
                                    for (_, version) in deps {
                                        let ver = version.as_str().unwrap_or("");
                                        if ver.contains("*") || ver.contains("^") || ver.contains("~") || ver.starts_with(">") || ver.starts_with("<") {
                                            unpinned += 1;
                                        } else if ver.starts_with("file:") || ver.starts_with("git:") || ver.starts_with("https:") || ver.starts_with("ssh:") {
                                            // Pinned to specific source
                                            pinned += 1;
                                        } else if !ver.is_empty() {
                                            pinned += 1;
                                        }
                                    }
                                }
                            }
                        }
                    }
                    "requirements.txt" => {
                        for line in content.lines() {
                            let line = line.trim();
                            if line.is_empty() || line.starts_with('#') { continue; }
                            if line.contains("==") || line.contains("@") {
                                pinned += 1;
                            } else if line.contains(">=") || line.contains("<=") || line.contains(">") || line.contains("<") || line.contains("~=") {
                                unpinned += 1;
                            } else if !line.is_empty() {
                                unpinned += 1; // No version specified
                            }
                        }
                    }
                    "go.mod" => {
                        for line in content.lines() {
                            if line.contains("=>") || (line.trim().len() > 0 && !line.contains("v0.") && line.split_whitespace().count() >= 2) {
                                pinned += 1;
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        
        let total = pinned + unpinned;
        let passed = unpinned == 0 && total > 0;
        let severity = if passed { Severity::Info }
            else if unpinned == 0 { Severity::Low }
            else if unpinned < pinned { Severity::Medium }
            else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Pinning: pinned={}, unpinned={}", pinned, unpinned),
            details: Some(serde_json::json!({
                "pinned": pinned,
                "unpinned": unpinned,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}