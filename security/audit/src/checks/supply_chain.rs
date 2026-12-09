use crate::common::types::*;
use crate::common::utils::*;
use crate::common::error::*;
use anyhow::Result;
use std::path::Path;

/// Register all supply chain security checks
pub fn register_checks(checks: &mut Vec<Check>) {
    checks.extend(vec![
        Check {
            id: "SC-001".to_string(),
            name: "Reproducible Builds Verification".to_string(),
            category: CheckCategory::SupplyChain,
            severity: Severity::High,
            description: "Verifies that builds are reproducible and deterministic".to_string(),
            references: vec![
                Reference {
                    title: "Reproducible Builds Documentation".to_string(),
                    url: "https://reproducible-builds.org/docs/".to_string(),
                    source: ReferenceSource::Other,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.6.1".to_string(),
                    title: "Ensure reproducible builds".to_string(),
                },
            ],
            run: check_reproducible_builds,
        },
        Check {
            id: "SC-002".to_string(),
            name: "Software Bill of Materials (SBOM)".to_string(),
            category: CheckCategory::SupplyChain,
            severity: Severity::High,
            description: "Checks for SBOM generation and availability for artifacts".to_string(),
            references: vec![
                Reference {
                    title: "SBOM Specification".to_string(),
                    url: "https://spdx.github.io/spdx-spec/v2.3/".to_string(),
                    source: ReferenceSource::Other,
                },
                Reference {
                    title: "CycloneDX Specification".to_string(),
                    url: "https://cyclonedx.org/docs/1.4/json/".to_string(),
                    source: ReferenceSource::Other,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.6.2".to_string(),
                    title: "Ensure SBOM is generated".to_string(),
                },
            ],
            run: check_sbom,
        },
        Check {
            id: "SC-003".to_string(),
            name: "Package Signing and Verification".to_string(),
            category: CheckCategory::SupplyChain,
            severity: Severity::Critical,
            description: "Verifies package signatures are validated during installation".to_string(),
            references: vec![
                Reference {
                    title: "Package Signing Documentation".to_string(),
                    url: "https://docs.fedoraproject.org/en-US/package-maintainers/Package_Signing/".to_string(),
                    source: ReferenceSource::Vendor,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.6.3".to_string(),
                    title: "Ensure package verification is enabled".to_string(),
                },
            ],
            run: check_package_signing,
        },
        Check {
            id: "SC-004".to_string(),
            name: "Dependency Pinning and Integrity".to_string(),
            category: CheckCategory::SupplyChain,
            severity: Severity::High,
            description: "Checks for pinned dependencies and integrity verification (hashes, lockfiles)".to_string(),
            references: vec![
                Reference {
                    title: "Dependency Pinning Best Practices".to_string(),
                    url: "https://snyk.io/blog/10-best-practices-for-docker-container-security/".to_string(),
                    source: ReferenceSource::Other,
                },
            ],
            compliance_refs: vec![],
            run: check_dependency_pinning,
        },
        Check {
            id: "SC-005".to_string(),
            name: "Build Environment Isolation".to_string(),
            category: CheckCategory::SupplyChain,
            severity: Severity::Medium,
            description: "Verifies build environment isolation (hermetic builds, no network access)".to_string(),
            references: vec![
                Reference {
                    title: "Hermetic Builds Documentation".to_string(),
                    url: "https://bazel.build/remote/overview.html".to_string(),
                    source: ReferenceSource::Other,
                },
            ],
            compliance_refs: vec![],
            run: check_build_isolation,
        },
        Check {
            id: "SC-006".to_string(),
            name: "Provenance and Attestation".to_string(),
            category: CheckCategory::SupplyChain,
            severity: Severity::High,
            description: "Checks for build provenance generation (SLSA, in-toto, sigstore)".to_string(),
            references: vec![
                Reference {
                    title: "SLSA Framework".to_string(),
                    url: "https://slsa.dev/".to_string(),
                    source: ReferenceSource::Other,
                },
                Reference {
                    title: "in-toto Framework".to_string(),
                    url: "https://in-toto.io/".to_string(),
                    source: ReferenceSource::Other,
                },
                Reference {
                    title: "Sigstore Project".to_string(),
                    url: "https://www.sigstore.dev/".to_string(),
                    source: ReferenceSource::Other,
                },
            ],
            compliance_refs: vec![],
            run: check_provenance,
        },
        Check {
            id: "SC-007".to_string(),
            name: "Registry and Repository Security".to_string(),
            category: CheckCategory::SupplyChain,
            severity: Severity::High,
            description: "Verifies container/image registry security (auth, encryption, scanning)".to_string(),
            references: vec![
                Reference {
                    title: "Container Registry Security".to_string(),
                    url: "https://docs.docker.com/registry/deploying/".to_string(),
                    source: ReferenceSource::Vendor,
                },
            ],
            compliance_refs: vec![],
            run: check_registry_security,
        },
        Check {
            id: "SC-008".to_string(),
            name: "CI/CD Pipeline Security".to_string(),
            category: CheckCategory::SupplyChain,
            severity: Severity::Critical,
            description: "Audits CI/CD pipeline for security controls (secrets, approvals, isolation)".to_string(),
            references: vec![
                Reference {
                    title: "CI/CD Security Best Practices".to_string(),
                    url: "https://owasp.org/www-project-top-10-ci-cd-security-risks/".to_string(),
                    source: ReferenceSource::Other,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.6.4".to_string(),
                    title: "Ensure CI/CD pipeline is secured".to_string(),
                },
            ],
            run: check_cicd_security,
        },
        Check {
            id: "SC-009".to_string(),
            name: "Artifact Integrity Verification".to_string(),
            category: CheckCategory::SupplyChain,
            severity: Severity::High,
            description: "Checks for artifact checksums, signatures, and integrity verification".to_string(),
            references: vec![
                Reference {
                    title: "Artifact Verification".to_string(),
                    url: "https://slsa.dev/spec/v1.0/provenance".to_string(),
                    source: ReferenceSource::Other,
                },
            ],
            compliance_refs: vec![],
            run: check_artifact_integrity,
        },
        Check {
            id: "SC-010".to_string(),
            name: "Dependency Vulnerability Scanning".to_string(),
            category: CheckCategory::SupplyChain,
            severity: Severity::High,
            description: "Verifies automated vulnerability scanning of dependencies".to_string(),
            references: vec![
                Reference {
                    title: "Dependency Scanning Tools".to_string(),
                    url: "https://github.com/OWASP/Dependency-Check".to_string(),
                    source: ReferenceSource::Other,
                },
            ],
            compliance_refs: vec![],
            run: check_dependency_scanning,
        },
    ]);
}

fn check_reproducible_builds(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut reproducible = false;
    
// Check for reproducible build tools
    let tools = ["diffoscope", "reprotest", "disorderfs", "strip-nondeterminism"];
    for tool in &tools {
        if command_exists(tool) {
            evidence.push(format!("Reproducible build tool found: {}", tool));
            reproducible = true;
        }
    }
    
// Check for build configuration indicating reproducibility
    let build_configs = [
        "Cargo.lock", "package-lock.json", "yarn.lock", "pnpm-lock.yaml",
        "go.sum", "composer.lock", "Pipfile.lock", "poetry.lock",
        "requirements.txt", "pom.xml", "build.gradle", "build.gradle.kts",
    ];
    
    for config in &build_configs {
        if Path::new(config).exists() {
            evidence.push(format!("Lockfile found: {}", config));
        }
    }
    
// Check for SOURCE_DATE_EPOCH usage
    if std::env::var("SOURCE_DATE_EPOCH").is_ok() {
        evidence.push("SOURCE_DATE_EPOCH environment variable set".to_string());
        reproducible = true;
    }
    
// Check for deterministic build flags in common build systems
    let makefiles = ["Makefile", "makefile", "GNUmakefile", "CMakeLists.txt", "meson.build"];
    for mf in &makefiles {
        if Path::new(mf).exists() {
            if let Ok(content) = std::fs::read_to_string(mf) {
                if content.contains("SOURCE_DATE_EPOCH") || content.contains("reproducible") || content.contains("deterministic") {
                    evidence.push(format!("Reproducible build hints in {}", mf));
                    reproducible = true;
                }
            }
        }
    }
    
// Check for .config/reproducible or similar
    if Path::new(".config/reproducible").exists() {
        evidence.push("Reproducible build config found".to_string());
        reproducible = true;
    }
    
    Ok(CheckResult {
        status: if reproducible { CheckStatus::Pass } else { CheckStatus::Warn },
        evidence: Some(evidence.join("\n")),
        metadata: [("reproducible_tools".to_string(), serde_json::json!(reproducible))].into(),
    })
}

fn check_sbom(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut sbom_found = false;
    
// Check for SBOM files in common locations
    let sbom_patterns = [
        "*.spdx.json", "*.spdx.yaml", "*.spdx.yml",
        "*.cyclonedx.json", "*.cyclonedx.xml",
        "sbom.*", "SBOM.*",
        "bom.*", "BOM.*",
    ];
    
    for pattern in &sbom_patterns {
        if let Ok(entries) = glob::glob(pattern) {
            for entry in entries.flatten() {
                evidence.push(format!("SBOM file found: {}", entry.display()));
                sbom_found = true;
            }
        }
    }
    
// Check for SBOM generation tools
    let sbom_tools = ["syft", "cyclonedx-cli", "spdx-tools", "trivy", "grype", "anchore-syft"];
    for tool in &sbom_tools {
        if command_exists(tool) {
            evidence.push(format!("SBOM tool available: {}", tool));
            sbom_found = true;
        }
    }
    
// Check CI/CD for SBOM generation
    let ci_dirs = [".github/workflows", ".gitlab-ci.yml", "Jenkinsfile", ".circleci"];
    for ci in &ci_dirs {
        if Path::new(ci).exists() {
            if let Ok(content) = std::fs::read_to_string(ci) {
                if content.contains("sbom") || content.contains("SBOM") || content.contains("syft") || content.contains("cyclonedx") {
                    evidence.push(format!("SBOM generation in CI/CD: {}", ci));
                    sbom_found = true;
                }
            }
        }
    }
    
// Check for SPDX or CycloneDX in project root
    let sbom_files = ["SBOM.spdx.json", "SBOM.cyclonedx.json", "bom.json", "bom.xml"];
    for file in &sbom_files {
        if Path::new(file).exists() {
            evidence.push(format!("SBOM file in root: {}", file));
            sbom_found = true;
        }
    }
    
    Ok(CheckResult {
        status: if sbom_found { CheckStatus::Pass } else { CheckStatus::Warn },
        evidence: Some(evidence.join("\n")),
        metadata: [("sbom_found".to_string(), serde_json::json!(sbom_found))].into(),
    })
}

fn check_package_signing(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut signing_verified = false;
    let mut issues = Vec::new();
    
// Check RPM-based systems
    if command_exists("rpm") {
    // Check RPM signature verification
        if let Ok(output) = std::process::Command::new("rpm")
            .args(["--showrc"])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            if stdout.contains("vsig_required") || stdout.contains("check_sigs") {
                evidence.push("RPM: Signature verification enabled in rpmrc".to_string());
                signing_verified = true;
            }
        }
        
    // Check if RPM database has signed packages
        if let Ok(output) = std::process::Command::new("rpm")
            .args(["-qa", "--qf", "%{SIGPGP:pgpsig} %{NAME}\n"])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let signed = stdout.lines().filter(|l| !l.starts_with("(none)")).count();
            let total = stdout.lines().count();
            evidence.push(format!("RPM: {}/{} packages signed", signed, total));
            if signed < total {
                issues.push(format!("RPM: {} packages not signed", total - signed));
            } else {
                signing_verified = true;
            }
        }
        
    // Check dnf/yum config
        for config in ["/etc/dnf/dnf.conf", "/etc/yum.conf"] {
            if Path::new(config).exists() {
                if let Ok(content) = std::fs::read_to_string(config) {
                    if content.contains("gpgcheck=1") || content.contains("repo_gpgcheck=1") {
                        evidence.push(format!("{}: gpgcheck enabled", config));
                        signing_verified = true;
                    } else {
                        issues.push(format!("{}: gpgcheck not enabled", config));
                    }
                }
            }
        }
    }
    
// Check DEB-based systems
    if command_exists("apt") {
    // Check apt configuration
        let apt_configs = ["/etc/apt/apt.conf.d/01verify", "/etc/apt/apt.conf"];
        for config in &apt_configs {
            if Path::new(config).exists() {
                if let Ok(content) = std::fs::read_to_string(config) {
                    if content.contains("Acquire::gpgv::Verify") || content.contains("Acquire::AllowInsecureRepositories") == false {
                        evidence.push(format!("{}: GPG verification configured", config));
                        signing_verified = true;
                    }
                }
            }
        }
        
    // Check for unsigned repositories
        if let Ok(output) = std::process::Command::new("apt")
            .args(["policy"])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            if stdout.contains("Unauthenticated") || stdout.contains("not authenticated") {
                issues.push("APT: Unauthenticated packages detected".to_string());
            }
        }
    }
    
// Check Arch Linux pacman
    if command_exists("pacman") {
        if Path::new("/etc/pacman.conf").exists() {
            if let Ok(content) = std::fs::read_to_string("/etc/pacman.conf") {
                if content.contains("SigLevel") && !content.contains("Never") {
                    evidence.push("pacman: Signature verification configured".to_string());
                    signing_verified = true;
                } else {
                    issues.push("pacman: Signature verification not properly configured".to_string());
                }
            }
        }
    }
    
// Check Flatpak
    if command_exists("flatpak") {
        if let Ok(output) = std::process::Command::new("flatpak")
            .args(["remote-ls", "--show-details"])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            if stdout.contains("gpg-verify") {
                evidence.push("Flatpak: GPG verification enabled for remotes".to_string());
                signing_verified = true;
            }
        }
    }
    
// Check Snap
    if command_exists("snap") {
        evidence.push("Snap: Packages are signed by Canonical store".to_string());
        signing_verified = true;
    }
    
// Check kernel module signing
    if let Some(config) = &ctx.kernel_info.config {
        if is_kernel_config_enabled(config, "CONFIG_MODULE_SIG") {
            evidence.push("Kernel: Module signature verification enabled".to_string());
        }
    }
    
    let status = if signing_verified && issues.is_empty() { CheckStatus::Pass } else if !issues.is_empty() { CheckStatus::Fail } else { CheckStatus::Warn };
    
    let issues_count = issues.len();
    if !issues.is_empty() {
        evidence.push("\nIssues:".to_string());
        evidence.extend(issues);
    }
    
    Ok(CheckResult {
        status,
        evidence: Some(evidence.join("\n")),
        metadata: [
            ("signing_verified".to_string(), serde_json::json!(signing_verified)),
            ("issues_count".to_string(), serde_json::json!(issues_count)),
        ].into(),
    })
}

fn check_dependency_pinning(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence: Vec<String> = Vec::new();
    let mut pinning_found = false;
    let mut issues: Vec<String> = Vec::new();
    
// Check Rust/Cargo
    if Path::new("Cargo.lock").exists() {
        evidence.push("Cargo.lock found (dependencies pinned)".to_string());
        pinning_found = true;
        
    // Check for version ranges in Cargo.toml
        if Path::new("Cargo.toml").exists() {
            if let Ok(content) = std::fs::read_to_string("Cargo.toml") {
                if content.contains("*") || content.contains("^") || content.contains("~") {
                    issues.push("Cargo.toml: Wildcard/caret/tilde version specifiers found".to_string());
                }
            }
        }
    }
    
// Check Node.js/npm
    if Path::new("package-lock.json").exists() || Path::new("yarn.lock").exists() || Path::new("pnpm-lock.yaml").exists() {
        evidence.push("Node.js lockfile found (dependencies pinned)".to_string());
        pinning_found = true;
        
    // Check package.json for loose versions
        if Path::new("package.json").exists() {
            if let Ok(content) = std::fs::read_to_string("package.json") {
                if content.contains("\"*\"") || content.contains("\"^") || content.contains("\"~") {
                    issues.push("package.json: Loose version specifiers found".to_string());
                }
            }
        }
    }
    
// Check Go
    if Path::new("go.sum").exists() {
        evidence.push("go.sum found (dependencies pinned)".to_string());
        pinning_found = true;
    }
    
// Check Python
    for lockfile in ["Pipfile.lock", "poetry.lock", "requirements.txt", "requirements.lock"] {
        if Path::new(lockfile).exists() {
            evidence.push(format!("Python lockfile found: {}", lockfile));
            pinning_found = true;
        }
    }
    
    if Path::new("pyproject.toml").exists() {
        if let Ok(content) = std::fs::read_to_string("pyproject.toml") {
            if content.contains("[tool.poetry.dependencies]") || content.contains("[tool.pdm.dependencies]") {
            // Check for unpinned
                if content.contains("*") || content.contains("^") || content.contains("~") {
                    issues.push("pyproject.toml: Unpinned dependencies found".to_string());
                }
            }
        }
    }
    
// Check Java/Maven/Gradle
    if Path::new("pom.xml").exists() {
        if let Ok(content) = std::fs::read_to_string("pom.xml") {
            if content.contains("<version>") && !content.contains("SNAPSHOT") && !content.contains("${") {
                evidence.push("Maven: Fixed versions in pom.xml".to_string());
                pinning_found = true;
            } else if content.contains("SNAPSHOT") || content.contains("${") {
                issues.push("Maven: SNAPSHOT or property versions found".to_string());
            }
        }
    }
    
    if Path::new("build.gradle").exists() || Path::new("build.gradle.kts").exists() {
        let gradle_files = ["build.gradle", "build.gradle.kts", "settings.gradle", "settings.gradle.kts"];
        for gf in &gradle_files {
            if Path::new(gf).exists() {
                if let Ok(content) = std::fs::read_to_string(gf) {
                    if content.contains("version") && (content.contains("'") || content.contains("\"")) {
                        if !content.contains("+") && !content.contains("latest") {
                            evidence.push(format!("Gradle: Pinned versions in {}", gf));
                            pinning_found = true;
                        }
                    }
                }
            }
        }
    }
    
// Check for dependabot/renovate configs
    if Path::new(".github/dependabot.yml").exists() || Path::new(".github/renovate.json").exists() {
        evidence.push("Dependabot/Renovate configuration found".to_string());
        pinning_found = true;
    }
    
    let status = if pinning_found && issues.is_empty() { CheckStatus::Pass } else if !issues.is_empty() { CheckStatus::Fail } else { CheckStatus::Warn };
    
    let issues_count = issues.len();
    if !issues.is_empty() {
        evidence.push("\nIssues:".to_string());
        evidence.extend(issues);
    }
    
    Ok(CheckResult {
        status,
        evidence: Some(evidence.join("\n")),
        metadata: [
            ("pinning_found".to_string(), serde_json::json!(pinning_found)),
            ("issues_count".to_string(), serde_json::json!(issues_count)),
        ].into(),
    })
}

fn check_build_isolation(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut isolated = false;
    
// Check for hermetic build tools
    let hermetic_tools = ["bazel", "buck2", "pants", "nix", "guix", "earthly", "dagger"];
    for tool in &hermetic_tools {
        if command_exists(tool) {
            evidence.push(format!("Hermetic build tool found: {}", tool));
            isolated = true;
        }
    }
    
// Check for container-based builds
    if command_exists("docker") || command_exists("podman") {
    // Check CI configs for container builds
        let ci_files = [".github/workflows", ".gitlab-ci.yml", "Jenkinsfile", ".circleci/config.yml"];
        for ci in &ci_files {
            if Path::new(ci).exists() {
                if let Ok(content) = std::fs::read_to_string(ci) {
                    if content.contains("docker build") || content.contains("podman build") || content.contains("container") {
                        evidence.push(format!("Container-based build in {}", ci));
                        isolated = true;
                    }
                }
            }
        }
    }
    
// Check for network isolation in builds
    if Path::new(".bazelrc").exists() || Path::new("WORKSPACE").exists() || Path::new("WORKSPACE.bazel").exists() {
        evidence.push("Bazel workspace found (hermetic builds)".to_string());
        isolated = true;
    }
    
// Check for Nix flakes
    if Path::new("flake.nix").exists() || Path::new("shell.nix").exists() || Path::new("default.nix").exists() {
        evidence.push("Nix configuration found (reproducible/isolated builds)".to_string());
        isolated = true;
    }
    
// Check for build sandboxing
    if command_exists("bwrap") || command_exists("bubblewrap") {
        evidence.push("Bubblewrap sandbox available for build isolation".to_string());
    }
    
// Check for firejail
    if command_exists("firejail") {
        evidence.push("Firejail sandbox available".to_string());
    }
    
    Ok(CheckResult {
        status: if isolated { CheckStatus::Pass } else { CheckStatus::Warn },
        evidence: Some(evidence.join("\n")),
        metadata: [("isolated".to_string(), serde_json::json!(isolated))].into(),
    })
}

fn check_provenance(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut provenance_found = false;
    
// Check for SLSA provenance
    let provenance_files = [
        "*.provenance", "*.intoto.jsonl", "*.slsa.json",
        "provenance.json", "provenance.intoto.jsonl",
    ];
    
    for pattern in &provenance_files {
        if let Ok(entries) = glob::glob(pattern) {
            for entry in entries.flatten() {
                evidence.push(format!("Provenance file found: {}", entry.display()));
                provenance_found = true;
            }
        }
    }
    
// Check for sigstore/cosign
    if command_exists("cosign") {
        evidence.push("cosign (sigstore) found for signing/verification".to_string());
        provenance_found = true;
    }
    
    if command_exists("fulcio") || command_exists("rekor") {
        evidence.push("Sigstore components (fulcio/rekor) found".to_string());
    }
    
// Check for in-toto
    if command_exists("in-toto-run") || command_exists("in-toto-verify") {
        evidence.push("in-toto tools found".to_string());
        provenance_found = true;
    }
    
// Check for SLSA GitHub Actions
    let gh_workflows = Path::new(".github/workflows");
    if gh_workflows.exists() {
        if let Ok(entries) = std::fs::read_dir(gh_workflows) {
            for entry in entries.flatten() {
                if entry.path().extension().map_or(false, |e| e == "yml" || e == "yaml") {
                    if let Ok(content) = std::fs::read_to_string(entry.path()) {
                        if content.contains("slsa") || content.contains("provenance") || content.contains("attestation") {
                            evidence.push(format!("SLSA/provenance in workflow: {}", entry.path().display()));
                            provenance_found = true;
                        }
                    }
                }
            }
        }
    }
    
// Check for build attestations
    if command_exists("attest") {
        evidence.push("attest tool found".to_string());
    }
    
    Ok(CheckResult {
        status: if provenance_found { CheckStatus::Pass } else { CheckStatus::Warn },
        evidence: Some(evidence.join("\n")),
        metadata: [("provenance_found".to_string(), serde_json::json!(provenance_found))].into(),
    })
}

fn check_registry_security(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence: Vec<String> = Vec::new();
    let mut secure = false;
    let mut issues: Vec<String> = Vec::new();
    
// Check Docker daemon registry config
    if Path::new("/etc/docker/daemon.json").exists() {
        if let Ok(content) = std::fs::read_to_string("/etc/docker/daemon.json") {
            if content.contains("insecure-registries") {
                if content.contains("insecure-registries\": []") || content.contains("insecure-registries\":{}") {
                    evidence.push("Docker: No insecure registries configured".to_string());
                    secure = true;
                } else {
                    issues.push("Docker: Insecure registries configured".to_string());
                }
            }
            
            if content.contains("registry-mirrors") {
                evidence.push("Docker: Registry mirrors configured".to_string());
            }
            
            if content.contains("disable-legacy-registry") || content.contains("disable-legacy-registry\": true") {
                evidence.push("Docker: Legacy registry disabled".to_string());
                secure = true;
            }
        }
    }
    
// Check containerd registry config
    if Path::new("/etc/containerd/config.toml").exists() {
        if let Ok(content) = std::fs::read_to_string("/etc/containerd/config.toml") {
            if content.contains("config_path") && content.contains("hosts.toml") {
                evidence.push("containerd: Host-based registry configuration".to_string());
            }
            
            if content.contains("insecure") && !content.contains("insecure = false") {
                issues.push("containerd: Insecure registry config detected".to_string());
            }
        }
    }
    
// Check for registry authentication
    if Path::new("~/.docker/config.json").exists() || Path::new("/root/.docker/config.json").exists() {
        let config_path = if Path::new("~/.docker/config.json").exists() {
            "~/.docker/config.json"
        } else {
            "/root/.docker/config.json"
        };
        
        if let Ok(content) = std::fs::read_to_string(config_path) {
            if content.contains("auths") && content.contains("auth") {
                evidence.push("Docker: Registry authentication configured".to_string());
                secure = true;
            }
            
            if content.contains("credsStore") || content.contains("credHelpers") {
                evidence.push("Docker: Credential helper configured".to_string());
                secure = true;
            }
        }
    }
    
// Check Podman registries.conf
    if Path::new("/etc/containers/registries.conf").exists() {
        if let Ok(content) = std::fs::read_to_string("/etc/containers/registries.conf") {
            if content.contains("insecure = true") {
                issues.push("Podman: Insecure registry enabled".to_string());
            }
            
            if content.contains("blocked = true") {
                evidence.push("Podman: Blocked registries configured".to_string());
                secure = true;
            }
        }
    }
    
// Check for image scanning in registry
    if command_exists("skopeo") {
        evidence.push("skopeo available for image inspection".to_string());
    }
    
    if command_exists("crane") {
        evidence.push("crane (go-containerregistry) available".to_string());
    }
    
    let status = if secure && issues.is_empty() { CheckStatus::Pass } else if !issues.is_empty() { CheckStatus::Fail } else { CheckStatus::Warn };
    
    let issues_count = issues.len();
    if !issues.is_empty() {
        evidence.push("\nIssues:".to_string());
        evidence.extend(issues);
    }
    
    Ok(CheckResult {
        status,
        evidence: Some(evidence.join("\n")),
        metadata: [
            ("secure".to_string(), serde_json::json!(secure)),
            ("issues_count".to_string(), serde_json::json!(issues_count)),
        ].into(),
    })
}

fn check_cicd_security(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut issues = Vec::new();
    let mut secured = false;
    
// Check GitHub Actions
    let gh_workflows = Path::new(".github/workflows");
    if gh_workflows.exists() {
        evidence.push("GitHub Actions workflows found".to_string());
        
        if let Ok(entries) = std::fs::read_dir(gh_workflows) {
            for entry in entries.flatten() {
                if entry.path().extension().map_or(false, |e| e == "yml" || e == "yaml") {
                    if let Ok(content) = std::fs::read_to_string(entry.path()) {
                    // Check for security issues
                        if content.contains("actions/checkout@v1") || content.contains("actions/checkout@v2") {
                            issues.push(format!("{}: Uses outdated checkout action", entry.path().display()));
                        }
                        
                        if content.contains("pull_request_target") && !content.contains("permissions:") {
                            issues.push(format!("{}: pull_request_target without permissions", entry.path().display()));
                        }
                        
                        if content.contains("secrets.") && !content.contains("permissions:") {
                            issues.push(format!("{}: Uses secrets without explicit permissions", entry.path().display()));
                        }
                        
                    // Check for good practices
                        if content.contains("permissions:") {
                            evidence.push(format!("{}: Explicit permissions configured", entry.path().display()));
                            secured = true;
                        }
                        
                        if content.contains("actions/setup-node") || content.contains("actions/setup-python") || content.contains("actions/setup-go") {
                            evidence.push(format!("{}: Uses pinned setup actions", entry.path().display()));
                        }
                        
                        if content.contains("sha:") || content.contains("@") && content.split('@').nth(1).map_or(false, |v| v.len() == 40) {
                            evidence.push(format!("{}: Uses commit SHA pinning", entry.path().display()));
                            secured = true;
                        }
                        
                        if content.contains("timeout-minutes:") {
                            evidence.push(format!("{}: Job timeout configured", entry.path().display()));
                        }
                    }
                }
            }
        }
    }
    
// Check GitLab CI
    if Path::new(".gitlab-ci.yml").exists() {
        evidence.push("GitLab CI configuration found".to_string());
        
        if let Ok(content) = std::fs::read_to_string(".gitlab-ci.yml") {
            if content.contains("only:") || content.contains("except:") || content.contains("rules:") {
                evidence.push("GitLab CI: Branch/tag restrictions configured".to_string());
                secured = true;
            }
            
            if content.contains("protected:") {
                evidence.push("GitLab CI: Protected variables/environments used".to_string());
                secured = true;
            }
            
            if content.contains("trigger:") && !content.contains("strategy: depend") {
                issues.push("GitLab CI: Trigger without depend strategy".to_string());
            }
        }
    }
    
// Check Jenkins
    if Path::new("Jenkinsfile").exists() {
        evidence.push("Jenkinsfile found".to_string());
        
        if let Ok(content) = std::fs::read_to_string("Jenkinsfile") {
            if content.contains("credentials(") {
                evidence.push("Jenkins: Credentials binding used".to_string());
                secured = true;
            }
            
            if content.contains("agent ") && !content.contains("agent any") {
                evidence.push("Jenkins: Specific agent configured".to_string());
            }
        }
    }
    
// Check for secret scanning
    let secret_scanners = ["gitleaks", "trufflehog", "detect-secrets", "git-secrets"];
    for scanner in &secret_scanners {
        if command_exists(scanner) {
            evidence.push(format!("Secret scanner available: {}", scanner));
            secured = true;
        }
    }
    
// Check for SAST/DAST in CI
    let sast_tools = ["sonarqube", "codeql", "semgrep", "bandit", "eslint", "gosec"];
    for tool in &sast_tools {
        if command_exists(tool) {
            evidence.push(format!("SAST tool available: {}", tool));
        }
    }
    
    let status = if secured && issues.is_empty() { CheckStatus::Pass } else if !issues.is_empty() { CheckStatus::Fail } else { CheckStatus::Warn };
    
    let issues_count = issues.len();
    if !issues.is_empty() {
        evidence.push("\nIssues:".to_string());
        evidence.extend(issues);
    }
    
    Ok(CheckResult {
        status,
        evidence: Some(evidence.join("\n")),
        metadata: [
            ("secured".to_string(), serde_json::json!(secured)),
            ("issues_count".to_string(), serde_json::json!(issues_count)),
        ].into(),
    })
}

fn check_artifact_integrity(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut integrity_verified = false;
    
// Check for checksum files
    let checksum_patterns = [
        "*.sha256", "*.sha512", "*.md5", "*.sha1",
        "SHA256SUMS", "SHA512SUMS", "MD5SUMS",
        "checksums.txt", "checksums.sha256",
    ];
    
    for pattern in &checksum_patterns {
        if let Ok(entries) = glob::glob(pattern) {
            for entry in entries.flatten() {
                evidence.push(format!("Checksum file found: {}", entry.display()));
                integrity_verified = true;
            }
        }
    }
    
// Check for signature files
    let sig_patterns = [
        "*.asc", "*.sig", "*.sign",
        "*.gpg", "*.pgp",
    ];
    
    for pattern in &sig_patterns {
        if let Ok(entries) = glob::glob(pattern) {
            for entry in entries.flatten() {
                evidence.push(format!("Signature file found: {}", entry.display()));
                integrity_verified = true;
            }
        }
    }
    
// Check for cosign signatures
    if let Ok(entries) = glob::glob("*.sig") {
        for entry in entries.flatten() {
            if entry.to_string_lossy().contains(".sig") {
                // Could be cosign signature
                evidence.push(format!("Possible cosign signature: {}", entry.display()));
            }
        }
    }
    
// Check for SBOM with integrity
    let sbom_files = ["sbom.spdx.json", "sbom.cyclonedx.json", "bom.json"];
    for file in &sbom_files {
        if Path::new(file).exists() {
            if let Ok(content) = std::fs::read_to_string(file) {
                if content.contains("hash") || content.contains("checksum") || content.contains("integrity") {
                    evidence.push(format!("{} contains integrity information", file));
                    integrity_verified = true;
                }
            }
        }
    }
    
// Check for SLSA provenance with integrity
    if let Ok(entries) = glob::glob("*.provenance") {
        for entry in entries.flatten() {
            evidence.push(format!("SLSA provenance found: {}", entry.display()));
            integrity_verified = true;
        }
    }
    
    Ok(CheckResult {
        status: if integrity_verified { CheckStatus::Pass } else { CheckStatus::Warn },
        evidence: Some(evidence.join("\n")),
        metadata: [("integrity_verified".to_string(), serde_json::json!(integrity_verified))].into(),
    })
}

fn check_dependency_scanning(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut scanning_configured = false;
    
// Check for vulnerability scanners
    let scanners = [
        ("trivy", "Trivy"),
        ("grype", "Grype"),
        ("clair", "Clair"),
        ("anchore", "Anchore"),
        ("snyk", "Snyk"),
        ("dependency-check", "OWASP Dependency Check"),
        ("cargo-audit", "cargo-audit (Rust)"),
        ("npm-audit", "npm audit"),
        ("yarn-audit", "yarn audit"),
        ("pip-audit", "pip-audit"),
        ("safety", "Safety (Python)"),
        ("gosec", "Gosec (Go)"),
        ("bandit", "Bandit (Python)"),
        ("semgrep", "Semgrep"),
        ("codeql", "CodeQL"),
    ];
    
    for (cmd, name) in &scanners {
        if command_exists(cmd) {
            evidence.push(format!("Scanner available: {}", name));
            scanning_configured = true;
        }
    }
    
// Check CI/CD for scanning
    let ci_dirs = [".github/workflows", ".gitlab-ci.yml", "Jenkinsfile", ".circleci/config.yml"];
    for ci in &ci_dirs {
        if Path::new(ci).exists() {
            if let Ok(content) = std::fs::read_to_string(ci) {
                let scan_keywords = ["trivy", "grype", "scan", "vulnerab", "audit", "snyk", "clair", "anchore"];
                for keyword in &scan_keywords {
                    if content.to_lowercase().contains(keyword) {
                        evidence.push(format!("Vulnerability scanning in CI/CD: {}", ci));
                        scanning_configured = true;
                        break;
                    }
                }
            }
        }
    }
    
// Check for scheduled scanning
    if Path::new(".github/workflows").exists() {
        if let Ok(entries) = std::fs::read_dir(".github/workflows") {
            for entry in entries.flatten() {
                if entry.path().extension().map_or(false, |e| e == "yml" || e == "yaml") {
                    if let Ok(content) = std::fs::read_to_string(entry.path()) {
                        if content.contains("schedule:") || content.contains("cron:") {
                            evidence.push(format!("Scheduled workflow found: {}", entry.path().display()));
                        }
                    }
                }
            }
        }
    }
    
// Check for dependabot alerts
    if Path::new(".github/dependabot.yml").exists() {
        evidence.push("Dependabot configuration found".to_string());
        scanning_configured = true;
    }
    
    Ok(CheckResult {
        status: if scanning_configured { CheckStatus::Pass } else { CheckStatus::Warn },
        evidence: Some(evidence.join("\n")),
        metadata: [("scanning_configured".to_string(), serde_json::json!(scanning_configured))].into(),
    })
}