use crate::common::types::*;
use crate::common::utils::*;
use crate::common::error::*;
use anyhow::Result;
use std::path::Path;
#[cfg(unix)]
use std::os::unix::fs::MetadataExt;

/// Register all container security checks
pub fn register_checks(checks: &mut Vec<Check>) {
    checks.extend(vec![
        Check {
            id: "CS-001".to_string(),
            name: "Rootless Container Runtime".to_string(),
            category: CheckCategory::ContainerSecurity,
            severity: Severity::High,
            description: "Verifies container runtime supports and is configured for rootless operation".to_string(),
            references: vec![
                Reference {
                    title: "Rootless Containers Documentation".to_string(),
                    url: "https://rootlesscontaine.rs/".to_string(),
                    source: ReferenceSource::Other,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.5.1".to_string(),
                    title: "Ensure rootless containers are used".to_string(),
                },
            ],
            run: check_rootless_containers,
        },
        Check {
            id: "CS-002".to_string(),
            name: "Container Seccomp Profiles".to_string(),
            category: CheckCategory::ContainerSecurity,
            severity: Severity::High,
            description: "Checks for seccomp profiles applied to containers".to_string(),
            references: vec![
                Reference {
                    title: "Docker Seccomp Documentation".to_string(),
                    url: "https://docs.docker.com/engine/security/seccomp/".to_string(),
                    source: ReferenceSource::Vendor,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.5.2".to_string(),
                    title: "Ensure seccomp profiles are used".to_string(),
                },
            ],
            run: check_container_seccomp,
        },
        Check {
            id: "CS-003".to_string(),
            name: "Container Landlock Support".to_string(),
            category: CheckCategory::ContainerSecurity,
            severity: Severity::Medium,
            description: "Verifies Landlock LSM is available for container sandboxing".to_string(),
            references: vec![
                Reference {
                    title: "Landlock Documentation".to_string(),
                    url: "https://www.kernel.org/doc/html/latest/security/landlock.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![],
            run: check_container_landlock,
        },
        Check {
            id: "CS-004".to_string(),
            name: "Cgroups v2 Unified Hierarchy".to_string(),
            category: CheckCategory::ContainerSecurity,
            severity: Severity::High,
            description: "Verifies cgroups v2 is enabled and used for resource control".to_string(),
            references: vec![
                Reference {
                    title: "Cgroups v2 Documentation".to_string(),
                    url: "https://www.kernel.org/doc/html/latest/admin-guide/cgroup-v2.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.5.3".to_string(),
                    title: "Ensure cgroups v2 is used".to_string(),
                },
            ],
            run: check_cgroups_v2,
        },
        Check {
            id: "CS-005".to_string(),
            name: "Container User Namespace Mapping".to_string(),
            category: CheckCategory::ContainerSecurity,
            severity: Severity::High,
            description: "Checks for proper user namespace mapping in containers".to_string(),
            references: vec![
                Reference {
                    title: "User Namespaces in Containers".to_string(),
                    url: "https://docs.docker.com/engine/security/userns-remap/".to_string(),
                    source: ReferenceSource::Vendor,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.5.4".to_string(),
                    title: "Ensure user namespace remapping is enabled".to_string(),
                },
            ],
            run: check_container_userns,
        },
        Check {
            id: "CS-006".to_string(),
            name: "Container Image Verification".to_string(),
            category: CheckCategory::ContainerSecurity,
            severity: Severity::High,
            description: "Verifies container image signature verification is enabled".to_string(),
            references: vec![
                Reference {
                    title: "Container Image Signing".to_string(),
                    url: "https://github.com/notaryproject/notaryproject".to_string(),
                    source: ReferenceSource::Other,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.5.5".to_string(),
                    title: "Ensure image verification is enabled".to_string(),
                },
            ],
            run: check_container_image_verification,
        },
        Check {
            id: "CS-007".to_string(),
            name: "Container Runtime Security".to_string(),
            category: CheckCategory::ContainerSecurity,
            severity: Severity::Critical,
            description: "Audits container runtime configuration (Docker, containerd, CRI-O, Podman)".to_string(),
            references: vec![
                Reference {
                    title: "CIS Docker Benchmark".to_string(),
                    url: "https://www.cisecurity.org/benchmark/docker".to_string(),
                    source: ReferenceSource::Cis,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.5.6".to_string(),
                    title: "Ensure container runtime is hardened".to_string(),
                },
            ],
            run: check_container_runtime,
        },
        Check {
            id: "CS-008".to_string(),
            name: "Container Capabilities".to_string(),
            category: CheckCategory::ContainerSecurity,
            severity: Severity::High,
            description: "Checks for dropped capabilities and minimal capability sets in containers".to_string(),
            references: vec![
                Reference {
                    title: "Linux Capabilities Documentation".to_string(),
                    url: "https://man7.org/linux/man-pages/man7/capabilities.7.html".to_string(),
                    source: ReferenceSource::ManPage,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.5.7".to_string(),
                    title: "Ensure minimal capabilities are used".to_string(),
                },
            ],
            run: check_container_capabilities,
        },
        Check {
            id: "CS-009".to_string(),
            name: "Container Network Policies".to_string(),
            category: CheckCategory::ContainerSecurity,
            severity: Severity::Medium,
            description: "Verifies network policies are applied to restrict container communication".to_string(),
            references: vec![
                Reference {
                    title: "Kubernetes Network Policies".to_string(),
                    url: "https://kubernetes.io/docs/concepts/services-networking/network-policies/".to_string(),
                    source: ReferenceSource::Other,
                },
            ],
            compliance_refs: vec![],
            run: check_container_network_policies,
        },
        Check {
            id: "CS-010".to_string(),
            name: "Container Read-Only Root Filesystem".to_string(),
            category: CheckCategory::ContainerSecurity,
            severity: Severity::High,
            description: "Checks if containers run with read-only root filesystem".to_string(),
            references: vec![
                Reference {
                    title: "Read-Only Root Filesystem".to_string(),
                    url: "https://docs.docker.com/engine/reference/run/#mount-tmpfs---read-only".to_string(),
                    source: ReferenceSource::Vendor,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.5.8".to_string(),
                    title: "Ensure read-only root filesystem".to_string(),
                },
            ],
            run: check_container_readonly_fs,
        },
        Check {
            id: "CS-011".to_string(),
            name: "Container Resource Limits".to_string(),
            category: CheckCategory::ContainerSecurity,
            severity: Severity::Medium,
            description: "Verifies CPU, memory, and I/O limits are set for containers".to_string(),
            references: vec![
                Reference {
                    title: "Container Resource Management".to_string(),
                    url: "https://docs.docker.com/config/containers/resource_constraints/".to_string(),
                    source: ReferenceSource::Vendor,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.5.9".to_string(),
                    title: "Ensure resource limits are set".to_string(),
                },
            ],
            run: check_container_resource_limits,
        },
        Check {
            id: "CS-012".to_string(),
            name: "Container Security Scanning".to_string(),
            category: CheckCategory::ContainerSecurity,
            severity: Severity::Medium,
            description: "Checks for vulnerability scanning integration in container pipeline".to_string(),
            references: vec![
                Reference {
                    title: "Container Security Scanning Tools".to_string(),
                    url: "https://github.com/aquasecurity/trivy".to_string(),
                    source: ReferenceSource::Other,
                },
            ],
            compliance_refs: vec![],
            run: check_container_scanning,
        },
    ]);

    // Register Unix-specific checks
    #[cfg(unix)]
    register_unix_checks(checks);
}

#[cfg(unix)]
fn register_unix_checks(checks: &mut Vec<Check>) {
    checks.extend(vec![
        Check {
            id: "CS-008".to_string(),
            name: "Container Runtime Configuration".to_string(),
            category: CheckCategory::ContainerSecurity,
            severity: Severity::High,
            description: "Checks Docker/Podman daemon configuration for security".to_string(),
            references: vec![
                Reference {
                    title: "Docker Daemon Configuration".to_string(),
                    url: "https://docs.docker.com/engine/reference/commandline/dockerd/".to_string(),
                    source: ReferenceSource::Vendor,
                },
            ],
            compliance_refs: vec![],
            run: check_container_runtime,
        },
    ]);
}

fn check_rootless_containers(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut rootless_supported = false;
    let mut rootless_configured = false;
    
    // Check kernel support for unprivileged user namespaces
    let userns_clone = read_file_safe(Path::new("/proc/sys/kernel/unprivileged_userns_clone"))
        .unwrap_or_else(|| "unknown".to_string())
        .trim()
        .to_string();
    evidence.push(format!("kernel.unprivileged_userns_clone: {}", userns_clone));
    if userns_clone == "1" {
        rootless_supported = true;
    }
    
    // Check for rootless container runtimes
    let runtimes = [
        ("podman", "Podman"),
        ("docker", "Docker (rootless mode)"),
        ("nerdctl", "nerdctl (rootless)"),
        ("containerd", "containerd (rootless)"),
    ];
    
    for (cmd, name) in &runtimes {
        if command_exists(cmd) {
            evidence.push(format!("{} found", name));
            
            // Check if running in rootless mode
            if *cmd == "podman" {
                if let Ok(output) = std::process::Command::new("podman")
                    .args(["info", "--format", "{{.Host.Security.Rootless}}"])
                    .output()
                {
                    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
                    if stdout == "true" {
                        evidence.push("Podman: Running in rootless mode".to_string());
                        rootless_configured = true;
                    }
                }
            } else if *cmd == "docker" {
                // Check for dockerd-rootless.sh
                if Path::new("/usr/bin/dockerd-rootless.sh").exists() || Path::new("/usr/local/bin/dockerd-rootless.sh").exists() {
                    evidence.push("Docker rootless binary available".to_string());
                    rootless_supported = true;
                }
                
                // Check if current docker is rootless
                if let Ok(output) = std::process::Command::new("docker")
                    .args(["info", "--format", "{{.SecurityOptions}}"])
                    .output()
                {
                    let stdout = String::from_utf8_lossy(&output.stdout);
                    if stdout.contains("rootless") || stdout.contains("userns") {
                        evidence.push("Docker: Running with user namespace/rootless".to_string());
                        rootless_configured = true;
                    }
                }
            }
        }
    }
    
    // Check for rootlesskit
    if command_exists("rootlesskit") {
        evidence.push("rootlesskit found".to_string());
        rootless_supported = true;
    }
    
    // Check slirp4netns for rootless networking
    if command_exists("slirp4netns") {
        evidence.push("slirp4netns found (rootless networking)".to_string());
    }
    
    // Check fuse-overlayfs
    if command_exists("fuse-overlayfs") {
        evidence.push("fuse-overlayfs found (rootless storage)".to_string());
    }
    
    // Check /etc/subuid and /etc/subgid
    for file in ["/etc/subuid", "/etc/subgid"] {
        if Path::new(file).exists() {
            if let Ok(content) = std::fs::read_to_string(file) {
                let lines: Vec<&str> = content.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()).collect();
                evidence.push(format!("{}: {} entries", file, lines.len()));
                if !lines.is_empty() {
                    rootless_configured = true;
                }
            }
        }
    }
    
    Ok(CheckResult {
        status: if rootless_supported && rootless_configured { CheckStatus::Pass } else if rootless_supported { CheckStatus::Warn } else { CheckStatus::Fail },
        evidence: Some(evidence.join("\n")),
        metadata: [
            ("supported".to_string(), serde_json::json!(rootless_supported)),
            ("configured".to_string(), serde_json::json!(rootless_configured)),
        ].into(),
    })
}

fn check_container_seccomp(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut seccomp_used = false;
    
    // Check Docker seccomp
    if command_exists("docker") {
        // Check default seccomp profile
        if Path::new("/etc/docker/seccomp.json").exists() {
            evidence.push("Docker custom seccomp profile found at /etc/docker/seccomp.json".to_string());
            seccomp_used = true;
        }
        
        // Check running containers
        if let Ok(output) = std::process::Command::new("docker")
            .args(["ps", "--format", "{{.ID}} {{.Names}}"])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            for line in stdout.lines() {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 2 {
                    let container_id = parts[0];
                    let name = parts[1];
                    
                    if let Ok(inspect) = std::process::Command::new("docker")
                        .args(["inspect", container_id, "--format", "{{.HostConfig.SecurityOpt}}"])
                        .output()
                    {
                        let secopt = String::from_utf8_lossy(&inspect.stdout);
                        if secopt.contains("seccomp") {
                            evidence.push(format!("Container {} ({}): Custom seccomp profile", name, container_id));
                            seccomp_used = true;
                        } else if secopt.contains("unconfined") {
                            evidence.push(format!("Container {} ({}): Seccomp UNCONFINED!", name, container_id));
                        } else {
                            evidence.push(format!("Container {} ({}): Default seccomp profile", name, container_id));
                            seccomp_used = true;
                        }
                    }
                }
            }
        }
    }
    
    // Check Podman seccomp
    if command_exists("podman") {
        if Path::new("/etc/containers/seccomp.json").exists() {
            evidence.push("Podman custom seccomp profile found".to_string());
            seccomp_used = true;
        }
    }
    
    // Check containerd/CRI-O seccomp
    if Path::new("/etc/containerd/config.toml").exists() {
        if let Ok(content) = std::fs::read_to_string("/etc/containerd/config.toml") {
            if content.contains("seccomp") {
                evidence.push("containerd: seccomp configuration found".to_string());
                seccomp_used = true;
            }
        }
    }
    
    if Path::new("/etc/crio/crio.conf").exists() {
        if let Ok(content) = std::fs::read_to_string("/etc/crio/crio.conf") {
            if content.contains("seccomp") {
                evidence.push("CRI-O: seccomp configuration found".to_string());
                seccomp_used = true;
            }
        }
    }
    
    // Check Kubernetes seccomp
    if command_exists("kubectl") {
        if let Ok(output) = std::process::Command::new("kubectl")
            .args(["get", "pods", "-A", "-o", "jsonpath={.items[*].spec.securityContext.seccompProfile}"])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            if !stdout.trim().is_empty() && stdout != "<no value>" {
                evidence.push("Kubernetes: Pod seccomp profiles configured".to_string());
                seccomp_used = true;
            }
        }
    }
    
    Ok(CheckResult {
        status: if seccomp_used { CheckStatus::Pass } else { CheckStatus::Warn },
        evidence: Some(evidence.join("\n")),
        metadata: [("seccomp_used".to_string(), serde_json::json!(seccomp_used))].into(),
    })
}

fn check_container_landlock(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut landlock_available = false;
    
    // Check kernel support
    if let Some(config) = &ctx.kernel_info.config {
        let landlock = is_kernel_config_enabled(config, "CONFIG_SECURITY_LANDLOCK");
        evidence.push(format!("CONFIG_SECURITY_LANDLOCK: {}", if landlock { "y" } else { "n" }));
        landlock_available = landlock;
    }
    
    // Check landlock ABI version
    if let Ok(version) = std::fs::read_to_string("/sys/kernel/security/landlock/version") {
        evidence.push(format!("Landlock ABI version: {}", version.trim()));
        landlock_available = true;
    }
    
    // Check for Landlock integration in container runtimes
    if command_exists("podman") {
        // Podman has experimental Landlock support
        evidence.push("Podman: Landlock support available (experimental)".to_string());
    }
    
    // Check for landlock-go or other libraries
    if command_exists("landlock") {
        evidence.push("landlock CLI tool found".to_string());
    }
    
    Ok(CheckResult {
        status: if landlock_available { CheckStatus::Pass } else { CheckStatus::Warn },
        evidence: Some(evidence.join("\n")),
        metadata: [("available".to_string(), serde_json::json!(landlock_available))].into(),
    })
}

fn check_cgroups_v2(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut cgroups_v2 = false;
    
    // Check if cgroups v2 is mounted
    if let Ok(mounts) = std::fs::read_to_string("/proc/mounts") {
        for line in mounts.lines() {
            if line.contains("cgroup2") || line.contains("cgroup v2") {
                evidence.push("cgroups v2 filesystem mounted".to_string());
                cgroups_v2 = true;
                break;
            }
        }
    }
    
    // Check /sys/fs/cgroup
    if Path::new("/sys/fs/cgroup/cgroup.controllers").exists() {
        evidence.push("cgroups v2 unified hierarchy detected (cgroup.controllers exists)".to_string());
        cgroups_v2 = true;
    }
    
    // Check kernel config
    if let Some(config) = &ctx.kernel_info.config {
        let cg_v2 = is_kernel_config_enabled(config, "CGROUP_V2");
        evidence.push(format!("CONFIG_CGROUP_V2: {}", if cg_v2 { "y" } else { "n" }));
    }
    
    // Check cgroup version
    if let Ok(output) = std::process::Command::new("stat")
        .args(["-f", "-c", "%T", "/sys/fs/cgroup"])
        .output()
    {
        let fs_type = String::from_utf8_lossy(&output.stdout).trim().to_string();
        evidence.push(format!("/sys/fs/cgroup filesystem type: {}", fs_type));
        if fs_type == "cgroup2fs" {
            cgroups_v2 = true;
        }
    }
    
    // Check for cgroups v1 controllers (should be empty in pure v2)
    let v1_controllers = Path::new("/sys/fs/cgroup");
    if v1_controllers.exists() {
        if let Ok(entries) = std::fs::read_dir(v1_controllers) {
            let v1_dirs: Vec<String> = entries
                .flatten()
                .filter(|e| e.file_type().map(|ft| ft.is_dir()).unwrap_or(false))
                .map(|e| e.file_name().to_string_lossy().to_string())
                .filter(|name| !["cgroup.controllers", "cgroup.subtree_control", "cgroup.max.depth", "cgroup.max.descendants", "cgroup.threads", "cgroup.procs", "cgroup.type", "cgroup.events", "cgroup.stat", "cgroup.freeze", "init.scope", "system.slice", "user.slice", "machine.slice"].contains(&name.as_str()))
                .collect();
            
            if !v1_dirs.is_empty() {
                evidence.push(format!("cgroups v1 controllers still present: {:?}", v1_dirs));
            }
        }
    }
    
    Ok(CheckResult {
        status: if cgroups_v2 { CheckStatus::Pass } else { CheckStatus::Fail },
        evidence: Some(evidence.join("\n")),
        metadata: [("cgroups_v2".to_string(), serde_json::json!(cgroups_v2))].into(),
    })
}

fn check_container_userns(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut userns_configured = false;
    
    // Check Docker userns-remap
    if Path::new("/etc/docker/daemon.json").exists() {
        if let Ok(content) = std::fs::read_to_string("/etc/docker/daemon.json") {
            if content.contains("userns-remap") {
                evidence.push("Docker: userns-remap configured in daemon.json".to_string());
                userns_configured = true;
            }
        }
    }
    
    // Check Podman userns
    if command_exists("podman") {
        // Podman uses user namespaces by default in rootless mode
        if let Ok(output) = std::process::Command::new("podman")
            .args(["info", "--format", "{{.Host.Security.UsernsMode}}"])
            .output()
        {
            let mode = String::from_utf8_lossy(&output.stdout).trim().to_string();
            evidence.push(format!("Podman userns mode: {}", mode));
            if mode != "host" && !mode.is_empty() {
                userns_configured = true;
            }
        }
    }
    
// Check containerd/CRI-O userns
    if Path::new("/etc/containerd/config.toml").exists() {
        if let Ok(content) = std::fs::read_to_string("/etc/containerd/config.toml") {
            if content.contains("user_namespace") || content.contains("userns") {
                evidence.push("containerd: user namespace configuration found".to_string());
                userns_configured = true;
            }
        }
    }
    
    // Check /etc/subuid and /etc/subgid for subordinate IDs
    for file in ["/etc/subuid", "/etc/subgid"] {
        if Path::new(file).exists() {
            if let Ok(content) = std::fs::read_to_string(file) {
                let entries: Vec<&str> = content.lines()
                    .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
                    .collect();
                evidence.push(format!("{}: {} subordinate ID ranges", file, entries.len()));
                if !entries.is_empty() {
                    userns_configured = true;
                }
            }
        }
    }
    
    // Check kernel support
    if let Some(config) = &ctx.kernel_info.config {
        let userns = is_kernel_config_enabled(config, "CONFIG_USER_NS");
        evidence.push(format!("CONFIG_USER_NS: {}", if userns { "y" } else { "n" }));
    }
    
    Ok(CheckResult {
        status: if userns_configured { CheckStatus::Pass } else { CheckStatus::Warn },
        evidence: Some(evidence.join("\n")),
        metadata: [("configured".to_string(), serde_json::json!(userns_configured))].into(),
    })
}

fn check_container_image_verification(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut verification_enabled = false;
    
    // Check Docker content trust
    if let Ok(dct) = std::env::var("DOCKER_CONTENT_TRUST") {
        evidence.push(format!("DOCKER_CONTENT_TRUST: {}", dct));
        if dct == "1" {
            verification_enabled = true;
        }
    }
    
    // Check Docker daemon for content trust
    if Path::new("/etc/docker/daemon.json").exists() {
        if let Ok(content) = std::fs::read_to_string("/etc/docker/daemon.json") {
            if content.contains("content-trust") || content.contains("trust") {
                evidence.push("Docker daemon: Content trust configuration found".to_string());
                verification_enabled = true;
            }
        }
    }
    
// Check Notary
    if command_exists("notary") {
        evidence.push("Notary CLI found".to_string());
        verification_enabled = true;
    }
    
// Check cosign
    if command_exists("cosign") {
        evidence.push("cosign (sigstore) found".to_string());
        verification_enabled = true;
    }
    
// Check Podman signature verification
    if Path::new("/etc/containers/policy.json").exists() {
        if let Ok(content) = std::fs::read_to_string("/etc/containers/policy.json") {
            if content.contains("sigstore") || content.contains("verify") || content.contains("keyless") {
                evidence.push("Podman: Image signature verification policy found".to_string());
                verification_enabled = true;
            }
        }
    }
    
// Check Kubernetes admission controllers
    if command_exists("kubectl") {
        if let Ok(output) = std::process::Command::new("kubectl")
            .args(["get", "validatingwebhookconfigurations", "-o", "name"])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            if stdout.contains("sigstore") || stdout.contains("cosign") || stdout.contains("notary") || stdout.contains("image-policy") {
                evidence.push("Kubernetes: Image verification admission controller found".to_string());
                verification_enabled = true;
            }
        }
    }
    
// Check for SBOM tools
    if command_exists("syft") || command_exists("trivy") || command_exists("grype") {
        evidence.push("SBOM/vulnerability scanning tools available".to_string());
    }
    
    Ok(CheckResult {
        status: if verification_enabled { CheckStatus::Pass } else { CheckStatus::Warn },
        evidence: Some(evidence.join("\n")),
        metadata: [("verification_enabled".to_string(), serde_json::json!(verification_enabled))].into(),
    })
}

fn check_container_runtime(ctx: &mut AuditContext) -> Result<CheckResult> {
    #[cfg(not(unix))]
    {
        return Ok(CheckResult {
            status: CheckStatus::Skip,
            evidence: Some("Container runtime check skipped on non-Unix systems".to_string()),
            metadata: [].into(),
        });
    }
    let mut evidence = Vec::new();
    let mut issues = Vec::new();
    
    // Docker checks
    if command_exists("docker") {
        evidence.push("=== Docker ===".to_string());
        
        // Check daemon.json
        if Path::new("/etc/docker/daemon.json").exists() {
            if let Ok(content) = std::fs::read_to_string("/etc/docker/daemon.json") {
                evidence.push("daemon.json:".to_string());
                evidence.push(content.clone());
                
                // Check for security settings
                let security_checks = [
                    ("\"no-new-privileges\": true", "No new privileges"),
                    ("\"seccomp-profile\"", "Custom seccomp"),
                    ("\"apparmor-profile\"", "AppArmor profile"),
                    ("\"cap-drop\"", "Capability dropping"),
                    ("\"read-only\": true", "Read-only root fs"),
                    ("\"user\"", "Non-root user"),
                    ("\"pid\":\"host\"", "Host PID namespace (BAD)"),
                    ("\"network\":\"host\"", "Host network namespace (BAD)"),
                    ("\"ipc\":\"host\"", "Host IPC namespace (BAD)"),
                ];
                
                for (pattern, desc) in &security_checks {
                    if content.contains(pattern) {
                        if pattern.contains("BAD") {
                            issues.push(format!("Docker: {} enabled", desc));
                        } else {
                            evidence.push(format!("Docker: {} configured", desc));
                        }
                    }
                }
            }
        } else {
            issues.push("Docker: No daemon.json configuration file".to_string());
        }
        
    // Check docker socket permissions
        if Path::new("/var/run/docker.sock").exists() {
            if let Ok(meta) = std::fs::metadata("/var/run/docker.sock") {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::MetadataExt;
                    let mode = meta.permissions().mode() & 0o777;
                    evidence.push(format!("Docker socket permissions: {:o}", mode));
                    if mode & 0o077 != 0 {
                        issues.push("Docker socket: World readable/writable".to_string());
                    }
                }
                #[cfg(not(unix))]
                {
                    evidence.push("Docker socket permissions check skipped on non-Unix".to_string());
                }
            }
        }
        
    // Check Docker version
        if let Ok(output) = std::process::Command::new("docker")
            .args(["version", "--format", "{{.Server.Version}}"])
            .output()
        {
            let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
            evidence.push(format!("Docker version: {}", version));
        }
    }
    
    // Podman checks
    if command_exists("podman") {
        evidence.push("\n=== Podman ===".to_string());
        
        if let Ok(output) = std::process::Command::new("podman")
            .args(["info", "--format", "{{.Host.Security}}"])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            evidence.push(format!("Podman security info: {}", stdout));
        }
    }
    
    // containerd checks
    if Path::new("/etc/containerd/config.toml").exists() {
        evidence.push("\n=== containerd ===".to_string());
        if let Ok(content) = std::fs::read_to_string("/etc/containerd/config.toml") {
            if content.contains("privileged_without_host_devices") {
                issues.push("containerd: privileged_without_host_devices enabled".to_string());
            }
            if content.contains("no_new_privs = true") {
                evidence.push("containerd: no_new_privs enabled".to_string());
            }
        }
    }
    
    // CRI-O checks
    if Path::new("/etc/crio/crio.conf").exists() {
        evidence.push("\n=== CRI-O ===".to_string());
        if let Ok(content) = std::fs::read_to_string("/etc/crio/crio.conf") {
            if content.contains("drop_infra_ctr") {
                evidence.push("CRI-O: drop_infra_ctr configured".to_string());
            }
        }
    }
    
    let status = if issues.is_empty() { CheckStatus::Pass } else if issues.len() <= 2 { CheckStatus::Warn } else { CheckStatus::Fail };
    
    if !issues.is_empty() {
        evidence.push("\nIssues:".to_string());
        evidence.extend(issues);
    }
    
    Ok(CheckResult {
        status,
        evidence: Some(evidence.join("\n")),
        metadata: [("issues_count".to_string(), serde_json::json!(issues.len()))].into(),
    })
}

fn check_container_capabilities(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut capabilities_dropped = false;
    let mut issues = Vec::new();
    
// Check Docker containers
    if command_exists("docker") {
        if let Ok(output) = std::process::Command::new("docker")
            .args(["ps", "--format", "{{.ID}} {{.Names}}"])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            for line in stdout.lines() {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 2 {
                    let container_id = parts[0];
                    let name = parts[1];
                    
                    if let Ok(inspect) = std::process::Command::new("docker")
                        .args(["inspect", container_id, "--format", "{{.HostConfig.CapDrop}} {{.HostConfig.CapAdd}}"])
                        .output()
                    {
                        let caps = String::from_utf8_lossy(&inspect.stdout).trim().to_string();
                        if !caps.is_empty() && caps != "[] []" && caps != "<no value> <no value>" {
                            evidence.push(format!("Container {} ({}): CapDrop/CapAdd: {}", name, container_id, caps));
                            capabilities_dropped = true;
                        }
                    }
                }
            }
        }
    }
    
// Check Podman containers
    if command_exists("podman") {
        if let Ok(output) = std::process::Command::new("podman")
            .args(["ps", "--format", "{{.ID}} {{.Names}}"])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            for line in stdout.lines() {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 2 {
                    let container_id = parts[0];
                    let name = parts[1];
                    
                    if let Ok(inspect) = std::process::Command::new("podman")
                        .args(["inspect", container_id, "--format", "{{.HostConfig.CapDrop}} {{.HostConfig.CapAdd}}"])
                        .output()
                    {
                        let caps = String::from_utf8_lossy(&inspect.stdout).trim().to_string();
                        if !caps.is_empty() && caps != "[] []" {
                            evidence.push(format!("Podman {} ({}): CapDrop/CapAdd: {}", name, container_id, caps));
                            capabilities_dropped = true;
                        }
                    }
                }
            }
        }
    }
    
// Check for dangerous capabilities in use
    let dangerous_caps = [
        "CAP_SYS_ADMIN", "CAP_SYS_MODULE", "CAP_SYS_RAWIO", "CAP_SYS_PTRACE",
        "CAP_DAC_OVERRIDE", "CAP_DAC_READ_SEARCH", "CAP_ALL",
    ];
    
// Check Kubernetes
    if command_exists("kubectl") {
        if let Ok(output) = std::process::Command::new("kubectl")
            .args(["get", "pods", "-A", "-o", "jsonpath={.items[*].spec.containers[*].securityContext.capabilities}"])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            for cap in &dangerous_caps {
                if stdout.contains(cap) {
                    issues.push(format!("Kubernetes: Dangerous capability {} in use", cap));
                    evidence.push(format!("WARNING: {} found in pod capabilities", cap));
                }
            }
        }
    }
    
    Ok(CheckResult {
        status: if capabilities_dropped && issues.is_empty() { CheckStatus::Pass } else if !issues.is_empty() { CheckStatus::Fail } else { CheckStatus::Warn },
        evidence: Some(evidence.join("\n")),
        metadata: [
            ("capabilities_dropped".to_string(), serde_json::json!(capabilities_dropped)),
            ("dangerous_caps_found".to_string(), serde_json::json!(!issues.is_empty())),
        ].into(),
    })
}

fn check_container_network_policies(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut policies_found = false;
    
// Check Kubernetes NetworkPolicies
    if command_exists("kubectl") {
        if let Ok(output) = std::process::Command::new("kubectl")
            .args(["get", "networkpolicies", "-A", "--no-headers"])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !stdout.is_empty() {
                let count = stdout.lines().count();
                evidence.push(format!("Kubernetes NetworkPolicies: {}", count));
                policies_found = true;
                
                if let Ok(details) = std::process::Command::new("kubectl")
                    .args(["get", "networkpolicies", "-A", "-o", "wide"])
                    .output()
                {
                    evidence.push(String::from_utf8_lossy(&details.stdout).to_string());
                }
            } else {
                evidence.push("Kubernetes: No NetworkPolicies found".to_string());
            }
        }
        
    // Check for CNI plugins that support network policies
        if let Ok(output) = std::process::Command::new("kubectl")
            .args(["get", "pods", "-n", "kube-system", "-l", "k8s-app=calico-node", "--no-headers"])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            if !stdout.trim().is_empty() {
                evidence.push("CNI: Calico detected (supports NetworkPolicies)".to_string());
            }
        }
        
        if let Ok(output) = std::process::Command::new("kubectl")
            .args(["get", "pods", "-n", "kube-system", "-l", "k8s-app=cilium", "--no-headers"])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            if !stdout.trim().is_empty() {
                evidence.push("CNI: Cilium detected (supports NetworkPolicies)".to_string());
            }
        }
    }
    
// Check Docker networks
    if command_exists("docker") {
        if let Ok(output) = std::process::Command::new("docker")
            .args(["network", "ls", "--format", "{{.Name}} {{.Driver}}"])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            evidence.push("Docker networks:".to_string());
            evidence.push(stdout.to_string());
        }
    }
    
    Ok(CheckResult {
        status: if policies_found { CheckStatus::Pass } else { CheckStatus::Warn },
        evidence: Some(evidence.join("\n")),
        metadata: [("policies_found".to_string(), serde_json::json!(policies_found))].into(),
    })
}

fn check_container_readonly_fs(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut readonly_used = false;
    
// Check Docker containers
    if command_exists("docker") {
        if let Ok(output) = std::process::Command::new("docker")
            .args(["ps", "--format", "{{.ID}} {{.Names}}"])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            for line in stdout.lines() {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 2 {
                    let container_id = parts[0];
                    let name = parts[1];
                    
                    if let Ok(inspect) = std::process::Command::new("docker")
                        .args(["inspect", container_id, "--format", "{{.HostConfig.ReadonlyRootfs}}"])
                        .output()
                    {
                        let readonly = String::from_utf8_lossy(&inspect.stdout).trim().to_string();
                        if readonly == "true" {
                            evidence.push(format!("Container {} ({}): Read-only rootfs", name, container_id));
                            readonly_used = true;
                        } else {
                            evidence.push(format!("Container {} ({}): Writable rootfs", name, container_id));
                        }
                    }
                }
            }
        }
    }
    
// Check Podman containers
    if command_exists("podman") {
        if let Ok(output) = std::process::Command::new("podman")
            .args(["ps", "--format", "{{.ID}} {{.Names}}"])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            for line in stdout.lines() {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 2 {
                    let container_id = parts[0];
                    let name = parts[1];
                    
                    if let Ok(inspect) = std::process::Command::new("podman")
                        .args(["inspect", container_id, "--format", "{{.HostConfig.ReadonlyRootfs}}"])
                        .output()
                    {
                        let readonly = String::from_utf8_lossy(&inspect.stdout).trim().to_string();
                        if readonly == "true" {
                            evidence.push(format!("Podman {} ({}): Read-only rootfs", name, container_id));
                            readonly_used = true;
                        } else {
                            evidence.push(format!("Podman {} ({}): Writable rootfs", name, container_id));
                        }
                    }
                }
            }
        }
    }
    
// Check Kubernetes
    if command_exists("kubectl") {
        if let Ok(output) = std::process::Command::new("kubectl")
            .args(["get", "pods", "-A", "-o", "jsonpath={.items[*].spec.containers[*].securityContext.readOnlyRootFilesystem}"])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            for val in stdout.split_whitespace() {
                if val == "true" {
                    readonly_used = true;
                    evidence.push("Kubernetes: Pod with readOnlyRootFilesystem=true found".to_string());
                }
            }
        }
    }
    
    Ok(CheckResult {
        status: if readonly_used { CheckStatus::Pass } else { CheckStatus::Warn },
        evidence: Some(evidence.join("\n")),
        metadata: [("readonly_used".to_string(), serde_json::json!(readonly_used))].into(),
    })
}

fn check_container_resource_limits(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut limits_set = false;
    
// Check Docker containers
    if command_exists("docker") {
        if let Ok(output) = std::process::Command::new("docker")
            .args(["ps", "--format", "{{.ID}} {{.Names}}"])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            for line in stdout.lines() {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 2 {
                    let container_id = parts[0];
                    let name = parts[1];
                    
                    if let Ok(inspect) = std::process::Command::new("docker")
                        .args(["inspect", container_id, "--format", "{{.HostConfig.Memory}} {{.HostConfig.CpuQuota}} {{.HostConfig.CpuPeriod}} {{.HostConfig.PidsLimit}}"])
                        .output()
                    {
                        let limits = String::from_utf8_lossy(&inspect.stdout).trim().to_string();
                        if limits != "0 0 0 0" && limits != "<no value> <no value> <no value> <no value>" {
                            evidence.push(format!("Container {} ({}): Limits: {}", name, container_id, limits));
                            limits_set = true;
                        } else {
                            evidence.push(format!("Container {} ({}): No resource limits", name, container_id));
                        }
                    }
                }
            }
        }
    }
    
// Check Kubernetes
    if command_exists("kubectl") {
        if let Ok(output) = std::process::Command::new("kubectl")
            .args(["get", "pods", "-A", "-o", "jsonpath={.items[*].spec.containers[*].resources}"])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            if !stdout.trim().is_empty() && stdout != "<no value>" {
                evidence.push("Kubernetes: Resource limits/requests found".to_string());
                limits_set = true;
            }
        }
    }
    
    Ok(CheckResult {
        status: if limits_set { CheckStatus::Pass } else { CheckStatus::Warn },
        evidence: Some(evidence.join("\n")),
        metadata: [("limits_set".to_string(), serde_json::json!(limits_set))].into(),
    })
}

fn check_container_scanning(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut scanning_available = false;
    
    let scanners = [
        "trivy", "grype", "clair", "anchore", "syft", "docker-scan", "snyk",
    ];
    
    for scanner in &scanners {
        if command_exists(scanner) {
            evidence.push(format!("Scanner found: {}", scanner));
            scanning_available = true;
        }
    }
    
// Check for CI/CD integration
    let ci_configs = [
        ".github/workflows",
        ".gitlab-ci.yml",
        "Jenkinsfile",
        ".circleci/config.yml",
        "azure-pipelines.yml",
    ];
    
    for ci in &ci_configs {
        if Path::new(ci).exists() {
            if let Ok(content) = std::fs::read_to_string(ci) {
                if content.contains("trivy") || content.contains("grype") || content.contains("scan") || content.contains("vulnerab") {
                    evidence.push(format!("CI/CD: Vulnerability scanning in {}", ci));
                    scanning_available = true;
                }
            }
        }
    }
    
// Check for SBOM generation
    if command_exists("syft") {
        evidence.push("SBOM generation tool (syft) available".to_string());
    }
    
    Ok(CheckResult {
        status: if scanning_available { CheckStatus::Pass } else { CheckStatus::Warn },
        evidence: Some(evidence.join("\n")),
        metadata: [("scanning_available".to_string(), serde_json::json!(scanning_available))].into(),
    })
}
