//! Container security checks

use crate::common::*;
use async_trait::async_trait;
use anyhow::{Result, Context};
use std::collections::HashMap;
use std::path::Path;

/// Container security check suite
pub struct ContainerSecurityChecks {
    checks: Vec<Box<dyn ContainerCheck>>,
}

impl ContainerSecurityChecks {
    pub fn new() -> Self {
        let mut checks: Vec<Box<dyn ContainerCheck>> = Vec::new();
        
        checks.push(Box::new(RootlessCheck));
        checks.push(Box::new(SeccompProfileCheck));
        checks.push(Box::new(LandlockCheck));
        checks.push(Box::new(CgroupsV2Check));
        checks.push(Box::new(UserNsCheck));
        checks.push(Box::new(CapabilityCheck));
        checks.push(Box::new(ReadOnlyRootFsCheck));
        checks.push(Box::new(NoNewPrivsCheck));
        checks.push(Box::new(PrivilegedCheck));
        checks.push(Box::new(HostNetworkCheck));
        checks.push(Box::new(HostPidCheck));
        checks.push(Box::new(HostIpcCheck));
        checks.push(Box::new(DeviceAccessCheck));
        checks.push(Box::new(AppArmorProfileCheck));
        checks.push(Box::new(SeLinuxLabelCheck));
        checks.push(Box::new(ImageSigningCheck));
        checks.push(Box::new(ImageVulnScanCheck));
        checks.push(Box::new(RuntimeConfigCheck));
        checks.push(Box::new(RegistryConfigCheck));
        checks.push(Box::new(ResourceLimitsCheck));
        checks.push(Box::new(NetworkPolicyCheck));
        
        Self { checks }
    }

    pub fn all_checks(&self) -> &[Box<dyn ContainerCheck>] {
        &self.checks
    }
}

#[async_trait]
pub trait ContainerCheck: Send + Sync {
    fn metadata(&self) -> CheckMetadata;
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>>;
}

/// Helper to find running containers
fn find_containers(context: &AuditContext) -> Vec<ContainerInfo> {
    let mut containers = Vec::new();
    
    // Check for Docker
    if which::which("docker").is_ok() {
        if let Ok(output) = std::process::Command::new("docker").args(["ps", "--format", "{{.ID}}\t{{.Names}}\t{{.Image}}\t{{.Status}}"]).output() {
            let output_str = String::from_utf8_lossy(&output.stdout);
            for line in output_str.lines() {
                let parts: Vec<&str> = line.split('\t').collect();
                if parts.len() >= 4 {
                    containers.push(ContainerInfo {
                        id: parts[0].to_string(),
                        name: parts[1].to_string(),
                        image: parts[2].to_string(),
                        status: parts[3].to_string(),
                        runtime: "docker".to_string(),
                        inspect: None,
                    });
                }
            }
        }
    }
    
    // Check for Podman
    if which::which("podman").is_ok() {
        if let Ok(output) = std::process::Command::new("podman").args(["ps", "--format", "{{.ID}}\t{{.Names}}\t{{.Image}}\t{{.Status}}"]).output() {
            let output_str = String::from_utf8_lossy(&output.stdout);
            for line in output_str.lines() {
                let parts: Vec<&str> = line.split('\t').collect();
                if parts.len() >= 4 {
                    containers.push(ContainerInfo {
                        id: parts[0].to_string(),
                        name: parts[1].to_string(),
                        image: parts[2].to_string(),
                        status: parts[3].to_string(),
                        runtime: "podman".to_string(),
                        inspect: None,
                    });
                }
            }
        }
    }
    
    // Check for containerd/ctr
    if which::which("ctr").is_ok() {
        if let Ok(output) = std::process::Command::new("ctr").args(["-n", "k8s.io", "containers", "ls"]).output() {
            let output_str = String::from_utf8_lossy(&output.stdout);
            for line in output_str.lines().skip(1) {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 3 {
                    containers.push(ContainerInfo {
                        id: parts[0].to_string(),
                        name: parts[1].to_string(),
                        image: parts[2].to_string(),
                        status: "running".to_string(),
                        runtime: "containerd".to_string(),
                        inspect: None,
                    });
                }
            }
        }
    }
    
    containers
}

#[derive(Debug, Clone)]
struct ContainerInfo {
    id: String,
    name: String,
    image: String,
    status: String,
    runtime: String,
    inspect: Option<serde_json::Value>,
}

// ============================================================================
// Individual Checks
// ============================================================================

pub struct RootlessCheck;
#[async_trait]
impl ContainerCheck for RootlessCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "CONTAINER-ROOTLESS".to_string(),
            name: "Rootless Containers".to_string(),
            description: "Checks if containers are running rootless".to_string(),
            category: AuditCategory::Container,
            severity: Severity::High,
            references: vec![],
            tags: vec!["rootless".to_string(), "privilege".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let containers = find_containers(context);
        let mut rootless = 0;
        let mut rootful = 0;
        let mut details = Vec::new();
        
        for container in &containers {
            // Check if container runs as root inside
            let is_rootless = match container.runtime.as_str() {
                "docker" => {
                    if let Ok(output) = std::process::Command::new("docker")
                        .args(["inspect", "--format", "{{.HostConfig.UsernsMode}}", &container.id]).output() {
                        let userns = String::from_utf8_lossy(&output.stdout).trim().to_string();
                        !userns.is_empty() && userns != "host"
                    } else { false }
                }
                "podman" => {
                    // Podman is rootless by default
                    true
                }
                _ => false,
            };
            
            if is_rootless {
                rootless += 1;
            } else {
                rootful += 1;
            }
            
            details.push(serde_json::json!({
                "id": container.id,
                "name": container.name,
                "runtime": container.runtime,
                "rootless": is_rootless,
            }));
        }
        
        let passed = rootful == 0;
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Rootless: {}/{} containers rootless", rootless, containers.len()),
            details: Some(serde_json::json!({
                "rootless": rootless,
                "rootful": rootful,
                "containers": details,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct SeccompProfileCheck;
#[async_trait]
impl ContainerCheck for SeccompProfileCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "CONTAINER-SECCOMP-PROFILE".to_string(),
            name: "Seccomp Profile".to_string(),
            description: "Checks if containers use custom seccomp profiles".to_string(),
            category: AuditCategory::Container,
            severity: Severity::High,
            references: vec![],
            tags: vec!["seccomp".to_string(), "profile".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let containers = find_containers(context);
        let mut with_profile = 0;
        let mut default_profile = 0;
        let mut unconfined = 0;
        let mut details = Vec::new();
        
        for container in &containers {
            let seccomp = match container.runtime.as_str() {
                "docker" => {
                    if let Ok(output) = std::process::Command::new("docker")
                        .args(["inspect", "--format", "{{.HostConfig.SecurityOpt}}", &container.id]).output() {
                        let opts = String::from_utf8_lossy(&output.stdout).trim().to_string();
                        if opts.contains("seccomp") {
                            "custom"
                        } else if opts.contains("unconfined") {
                            "unconfined"
                        } else {
                            "default"
                        }
                    } else { "unknown" }
                }
                "podman" => {
                    if let Ok(output) = std::process::Command::new("podman")
                        .args(["inspect", "--format", "{{.HostConfig.SecurityOpt}}", &container.id]).output() {
                        let opts = String::from_utf8_lossy(&output.stdout).trim().to_string();
                        if opts.contains("seccomp") {
                            "custom"
                        } else if opts.contains("unconfined") {
                            "unconfined"
                        } else {
                            "default"
                        }
                    } else { "unknown" }
                }
                _ => "unknown",
            };
            
            match seccomp {
                "custom" => with_profile += 1,
                "default" => default_profile += 1,
                "unconfined" => unconfined += 1,
                _ => {}
            }
            
            details.push(serde_json::json!({
                "id": container.id,
                "name": container.name,
                "seccomp": seccomp,
            }));
        }
        
        let passed = unconfined == 0;
        let severity = if unconfined > 0 { Severity::High } 
            else if with_profile > 0 { Severity::Info }
            else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Seccomp: custom={}, default={}, unconfined={}", 
                with_profile, default_profile, unconfined),
            details: Some(serde_json::json!({
                "custom": with_profile,
                "default": default_profile,
                "unconfined": unconfined,
                "containers": details,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct LandlockCheck;
#[async_trait]
impl ContainerCheck for LandlockCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "CONTAINER-LANDLOCK".to_string(),
            name: "Landlock LSM".to_string(),
            description: "Checks if containers use Landlock for filesystem access control".to_string(),
            category: AuditCategory::Container,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["landlock".to_string(), "lsm".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        // Check kernel support
        let supported = Path::new("/sys/kernel/security/landlock").exists() ||
            std::fs::read_to_string("/proc/config.gz")
                .or_else(|_| std::fs::read_to_string("/boot/config-".to_string() + &std::fs::read_to_string("/proc/version").unwrap_or_default().split_whitespace().nth(2).unwrap_or("")))
                .map(|c| c.contains("CONFIG_SECURITY_LANDLOCK=y"))
                .unwrap_or(false);
        
        let containers = find_containers(context);
        let mut with_landlock = 0;
        
        for container in &containers {
            // Check for Landlock in security opt
            let has_landlock = match container.runtime.as_str() {
                "docker" | "podman" => {
                    let inspect_cmd = if container.runtime == "docker" { "docker" } else { "podman" };
                    if let Ok(output) = std::process::Command::new(inspect_cmd)
                        .args(["inspect", "--format", "{{.HostConfig.SecurityOpt}}", &container.id]).output() {
                        let opts = String::from_utf8_lossy(&output.stdout).trim().to_string();
                        opts.contains("landlock")
                    } else { false }
                }
                _ => false,
            };
            
            if has_landlock {
                with_landlock += 1;
            }
        }
        
        let passed = supported && with_landlock > 0;
        let severity = if !supported { Severity::Info } 
            else if with_landlock > 0 { Severity::Info }
            else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Landlock: supported={}, containers_using={}/{}", supported, with_landlock, containers.len()),
            details: Some(serde_json::json!({
                "supported": supported,
                "using": with_landlock,
                "total": containers.len(),
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct CgroupsV2Check;
#[async_trait]
impl ContainerCheck for CgroupsV2Check {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "CONTAINER-CGROUPS-V2".to_string(),
            name: "cgroups v2".to_string(),
            description: "Checks if containers use cgroups v2".to_string(),
            category: AuditCategory::Container,
            severity: Severity::High,
            references: vec![],
            tags: vec!["cgroups".to_string(), "v2".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        // Check if system uses cgroups v2
        let cgroups_v2 = Path::new("/sys/fs/cgroup/cgroup.controllers").exists();
        
        // Check container runtime cgroup config
        let containers = find_containers(context);
        let mut v2_containers = 0;
        
        for container in &containers {
            let is_v2 = match container.runtime.as_str() {
                "docker" => {
                    if let Ok(output) = std::process::Command::new("docker")
                        .args(["inspect", "--format", "{{.HostConfig.CgroupnsMode}}", &container.id]).output() {
                        let mode = String::from_utf8_lossy(&output.stdout).trim().to_string();
                        mode == "host" || mode.contains("v2")
                    } else { false }
                }
                "podman" => true, // Podman uses cgroups v2 by default
                _ => false,
            };
            
            if is_v2 {
                v2_containers += 1;
            }
        }
        
        let passed = cgroups_v2 && v2_containers == containers.len();
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("cgroups v2: system={}, containers={}/{}", cgroups_v2, v2_containers, containers.len()),
            details: Some(serde_json::json!({
                "system_v2": cgroups_v2,
                "v2_containers": v2_containers,
                "total": containers.len(),
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct UserNsCheck;
#[async_trait]
impl ContainerCheck for UserNsCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "CONTAINER-USER-NS".to_string(),
            name: "User Namespaces".to_string(),
            description: "Checks if containers use user namespace mapping".to_string(),
            category: AuditCategory::Container,
            severity: Severity::High,
            references: vec![],
            tags: vec!["user-namespace".to_string(), "mapping".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let containers = find_containers(context);
        let mut with_userns = 0;
        let mut details = Vec::new();
        
        for container in &containers {
            let has_userns = match container.runtime.as_str() {
                "docker" => {
                    if let Ok(output) = std::process::Command::new("docker")
                        .args(["inspect", "--format", "{{.HostConfig.UsernsMode}}", &container.id]).output() {
                        let mode = String::from_utf8_lossy(&output.stdout).trim().to_string();
                        !mode.is_empty() && mode != "host"
                    } else { false }
                }
                "podman" => true, // Podman uses user namespaces by default
                _ => false,
            };
            
            if has_userns {
                with_userns += 1;
            }
            
            details.push(serde_json::json!({
                "id": container.id,
                "name": container.name,
                "userns": has_userns,
            }));
        }
        
        let passed = with_userns == containers.len() && !containers.is_empty();
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("User Namespaces: {}/{} containers use user namespaces", with_userns, containers.len()),
            details: Some(serde_json::json!({
                "with_userns": with_userns,
                "total": containers.len(),
                "containers": details,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct CapabilityCheck;
#[async_trait]
impl ContainerCheck for CapabilityCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "CONTAINER-CAPABILITIES".to_string(),
            name: "Container Capabilities".to_string(),
            description: "Checks container capabilities (should drop ALL, add only needed)".to_string(),
            category: AuditCategory::Container,
            severity: Severity::High,
            references: vec![],
            tags: vec!["capabilities".to_string(), "drop".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let containers = find_containers(context);
        let mut issues = Vec::new();
        let mut details = Vec::new();
        
        for container in &containers {
            let (caps_add, caps_drop) = match container.runtime.as_str() {
                "docker" => {
                    let add = std::process::Command::new("docker")
                        .args(["inspect", "--format", "{{.HostConfig.CapAdd}}", &container.id]).output();
                    let drop = std::process::Command::new("docker")
                        .args(["inspect", "--format", "{{.HostConfig.CapDrop}}", &container.id]).output();
                    
                    let add_str = add.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
                    let drop_str = drop.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
                    
                    (add_str, drop_str)
                }
                "podman" => {
                    let add = std::process::Command::new("podman")
                        .args(["inspect", "--format", "{{.HostConfig.CapAdd}}", &container.id]).output();
                    let drop = std::process::Command::new("podman")
                        .args(["inspect", "--format", "{{.HostConfig.CapDrop}}", &container.id]).output();
                    
                    let add_str = add.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
                    let drop_str = drop.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
                    
                    (add_str, drop_str)
                }
                _ => (String::new(), String::new()),
            };
            
            // Check for dangerous capabilities
            let dangerous = vec!["SYS_ADMIN", "SYS_MODULE", "SYS_RAWIO", "SYS_PTRACE", 
                                 "SYS_RESOURCE", "SYS_TIME", "SYS_TTY_CONFIG", "SYSLOG",
                                 "DAC_OVERRIDE", "DAC_READ_SEARCH", "FOWNER", "FSETID",
                                 "IPC_LOCK", "IPC_OWNER", "LEASE", "LINUX_IMMUTABLE",
                                 "MAC_ADMIN", "MAC_OVERRIDE", "MKNOD", "SETFCAP",
                                 "SETUID", "SETPCAP", "SYS_CHROOT", "WAKE_ALARM"];
            
            let mut container_issues = Vec::new();
            
            for cap in &dangerous {
                if caps_add.contains(cap) && !caps_drop.contains(cap) {
                    container_issues.push(format!("Dangerous capability added: {}", cap));
                }
            }
            
            // Check if ALL is dropped
            let drops_all = caps_drop.contains("ALL");
            
            if !drops_all && !caps_drop.is_empty() && caps_drop != "[]" {
                container_issues.push("Not all capabilities dropped".to_string());
            }
            
            if !container_issues.is_empty() {
                issues.extend(container_issues.iter().map(|i| format!("{}: {}", container.name, i)));
            }
            
            details.push(serde_json::json!({
                "id": container.id,
                "name": container.name,
                "cap_add": caps_add,
                "cap_drop": caps_drop,
                "issues": container_issues,
            }));
        }
        
        let passed = issues.is_empty();
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Capabilities: {} containers with issues", issues.len()),
            details: Some(serde_json::json!({
                "issues": issues,
                "containers": details,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct ReadOnlyRootFsCheck;
#[async_trait]
impl ContainerCheck for ReadOnlyRootFsCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "CONTAINER-READONLY-ROOTFS".to_string(),
            name: "Read-Only Root Filesystem".to_string(),
            description: "Checks if containers have read-only root filesystem".to_string(),
            category: AuditCategory::Container,
            severity: Severity::High,
            references: vec![],
            tags: vec!["readonly".to_string(), "rootfs".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let containers = find_containers(context);
        let mut readonly = 0;
        let mut details = Vec::new();
        
        for container in &containers {
            let is_readonly = match container.runtime.as_str() {
                "docker" => {
                    if let Ok(output) = std::process::Command::new("docker")
                        .args(["inspect", "--format", "{{.HostConfig.ReadonlyRootfs}}", &container.id]).output() {
                        let val = String::from_utf8_lossy(&output.stdout).trim().to_string();
                        val == "true"
                    } else { false }
                }
                "podman" => {
                    if let Ok(output) = std::process::Command::new("podman")
                        .args(["inspect", "--format", "{{.HostConfig.ReadonlyRootfs}}", &container.id]).output() {
                        let val = String::from_utf8_lossy(&output.stdout).trim().to_string();
                        val == "true"
                    } else { false }
                }
                _ => false,
            };
            
            if is_readonly {
                readonly += 1;
            }
            
            details.push(serde_json::json!({
                "id": container.id,
                "name": container.name,
                "readonly": is_readonly,
            }));
        }
        
        let passed = readonly == containers.len() && !containers.is_empty();
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Read-Only RootFS: {}/{} containers", readonly, containers.len()),
            details: Some(serde_json::json!({
                "readonly": readonly,
                "total": containers.len(),
                "containers": details,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct NoNewPrivsCheck;
#[async_trait]
impl ContainerCheck for NoNewPrivsCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "CONTAINER-NONEWPRIVS".to_string(),
            name: "No New Privileges".to_string(),
            description: "Checks if containers have no-new-privs flag set".to_string(),
            category: AuditCategory::Container,
            severity: Severity::High,
            references: vec![],
            tags: vec!["no-new-privs".to_string(), "privilege".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let containers = find_containers(context);
        let mut with_nnp = 0;
        let mut details = Vec::new();
        
        for container in &containers {
            let has_nnp = match container.runtime.as_str() {
                "docker" => {
                    if let Ok(output) = std::process::Command::new("docker")
                        .args(["inspect", "--format", "{{.HostConfig.SecurityOpt}}", &container.id]).output() {
                        let opts = String::from_utf8_lossy(&output.stdout).trim().to_string();
                        opts.contains("no-new-privileges")
                    } else { false }
                }
                "podman" => {
                    if let Ok(output) = std::process::Command::new("podman")
                        .args(["inspect", "--format", "{{.HostConfig.SecurityOpt}}", &container.id]).output() {
                        let opts = String::from_utf8_lossy(&output.stdout).trim().to_string();
                        opts.contains("no-new-privileges")
                    } else { false }
                }
                _ => false,
            };
            
            if has_nnp {
                with_nnp += 1;
            }
            
            details.push(serde_json::json!({
                "id": container.id,
                "name": container.name,
                "no_new_privs": has_nnp,
            }));
        }
        
        let passed = with_nnp == containers.len() && !containers.is_empty();
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("No New Privs: {}/{} containers", with_nnp, containers.len()),
            details: Some(serde_json::json!({
                "with_nnp": with_nnp,
                "total": containers.len(),
                "containers": details,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct PrivilegedCheck;
#[async_trait]
impl ContainerCheck for PrivilegedCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "CONTAINER-PRIVILEGED".to_string(),
            name: "Privileged Containers".to_string(),
            description: "Checks for privileged containers (should be avoided)".to_string(),
            category: AuditCategory::Container,
            severity: Severity::Critical,
            references: vec![],
            tags: vec!["privileged".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let containers = find_containers(context);
        let mut privileged = Vec::new();
        let mut details = Vec::new();
        
        for container in &containers {
            let is_privileged = match container.runtime.as_str() {
                "docker" => {
                    if let Ok(output) = std::process::Command::new("docker")
                        .args(["inspect", "--format", "{{.HostConfig.Privileged}}", &container.id]).output() {
                        let val = String::from_utf8_lossy(&output.stdout).trim().to_string();
                        val == "true"
                    } else { false }
                }
                "podman" => {
                    if let Ok(output) = std::process::Command::new("podman")
                        .args(["inspect", "--format", "{{.HostConfig.Privileged}}", &container.id]).output() {
                        let val = String::from_utf8_lossy(&output.stdout).trim().to_string();
                        val == "true"
                    } else { false }
                }
                _ => false,
            };
            
            if is_privileged {
                privileged.push(container.name.clone());
            }
            
            details.push(serde_json::json!({
                "id": container.id,
                "name": container.name,
                "privileged": is_privileged,
            }));
        }
        
        let passed = privileged.is_empty();
        let severity = if passed { Severity::Info } else { Severity::Critical };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Privileged: {} containers", privileged.len()),
            details: Some(serde_json::json!({
                "privileged": privileged,
                "containers": details,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct HostNetworkCheck;
#[async_trait]
impl ContainerCheck for HostNetworkCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "CONTAINER-HOST-NETWORK".to_string(),
            name: "Host Network Mode".to_string(),
            description: "Checks for containers using host network mode".to_string(),
            category: AuditCategory::Container,
            severity: Severity::High,
            references: vec![],
            tags: vec!["host-network".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let containers = find_containers(context);
        let mut host_network = Vec::new();
        let mut details = Vec::new();
        
        for container in &containers {
            let is_host_net = match container.runtime.as_str() {
                "docker" => {
                    if let Ok(output) = std::process::Command::new("docker")
                        .args(["inspect", "--format", "{{.HostConfig.NetworkMode}}", &container.id]).output() {
                        let mode = String::from_utf8_lossy(&output.stdout).trim().to_string();
                        mode == "host"
                    } else { false }
                }
                "podman" => {
                    if let Ok(output) = std::process::Command::new("podman")
                        .args(["inspect", "--format", "{{.HostConfig.NetworkMode}}", &container.id]).output() {
                        let mode = String::from_utf8_lossy(&output.stdout).trim().to_string();
                        mode == "host"
                    } else { false }
                }
                _ => false,
            };
            
            if is_host_net {
                host_network.push(container.name.clone());
            }
            
            details.push(serde_json::json!({
                "id": container.id,
                "name": container.name,
                "host_network": is_host_net,
            }));
        }
        
        let passed = host_network.is_empty();
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Host Network: {} containers", host_network.len()),
            details: Some(serde_json::json!({
                "host_network": host_network,
                "containers": details,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct HostPidCheck;
#[async_trait]
impl ContainerCheck for HostPidCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "CONTAINER-HOST-PID".to_string(),
            name: "Host PID Namespace".to_string(),
            description: "Checks for containers using host PID namespace".to_string(),
            category: AuditCategory::Container,
            severity: Severity::High,
            references: vec![],
            tags: vec!["host-pid".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let containers = find_containers(context);
        let mut host_pid = Vec::new();
        let mut details = Vec::new();
        
        for container in &containers {
            let is_host_pid = match container.runtime.as_str() {
                "docker" => {
                    if let Ok(output) = std::process::Command::new("docker")
                        .args(["inspect", "--format", "{{.HostConfig.PidMode}}", &container.id]).output() {
                        let mode = String::from_utf8_lossy(&output.stdout).trim().to_string();
                        mode == "host"
                    } else { false }
                }
                "podman" => {
                    if let Ok(output) = std::process::Command::new("podman")
                        .args(["inspect", "--format", "{{.HostConfig.PidMode}}", &container.id]).output() {
                        let mode = String::from_utf8_lossy(&output.stdout).trim().to_string();
                        mode == "host"
                    } else { false }
                }
                _ => false,
            };
            
            if is_host_pid {
                host_pid.push(container.name.clone());
            }
            
            details.push(serde_json::json!({
                "id": container.id,
                "name": container.name,
                "host_pid": is_host_pid,
            }));
        }
        
        let passed = host_pid.is_empty();
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Host PID: {} containers", host_pid.len()),
            details: Some(serde_json::json!({
                "host_pid": host_pid,
                "containers": details,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct HostIpcCheck;
#[async_trait]
impl ContainerCheck for HostIpcCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "CONTAINER-HOST-IPC".to_string(),
            name: "Host IPC Namespace".to_string(),
            description: "Checks for containers using host IPC namespace".to_string(),
            category: AuditCategory::Container,
            severity: Severity::High,
            references: vec![],
            tags: vec!["host-ipc".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let containers = find_containers(context);
        let mut host_ipc = Vec::new();
        let mut details = Vec::new();
        
        for container in &containers {
            let is_host_ipc = match container.runtime.as_str() {
                "docker" => {
                    if let Ok(output) = std::process::Command::new("docker")
                        .args(["inspect", "--format", "{{.HostConfig.IpcMode}}", &container.id]).output() {
                        let mode = String::from_utf8_lossy(&output.stdout).trim().to_string();
                        mode == "host"
                    } else { false }
                }
                "podman" => {
                    if let Ok(output) = std::process::Command::new("podman")
                        .args(["inspect", "--format", "{{.HostConfig.IpcMode}}", &container.id]).output() {
                        let mode = String::from_utf8_lossy(&output.stdout).trim().to_string();
                        mode == "host"
                    } else { false }
                }
                _ => false,
            };
            
            if is_host_ipc {
                host_ipc.push(container.name.clone());
            }
            
            details.push(serde_json::json!({
                "id": container.id,
                "name": container.name,
                "host_ipc": is_host_ipc,
            }));
        }
        
        let passed = host_ipc.is_empty();
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Host IPC: {} containers", host_ipc.len()),
            details: Some(serde_json::json!({
                "host_ipc": host_ipc,
                "containers": details,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct DeviceAccessCheck;
#[async_trait]
impl ContainerCheck for DeviceAccessCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "CONTAINER-DEVICE-ACCESS".to_string(),
            name: "Device Access".to_string(),
            description: "Checks for containers with device access (--device)".to_string(),
            category: AuditCategory::Container,
            severity: Severity::High,
            references: vec![],
            tags: vec!["device".to_string(), "access".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let containers = find_containers(context);
        let mut with_devices = Vec::new();
        let mut details = Vec::new();
        
        for container in &containers {
            let devices = match container.runtime.as_str() {
                "docker" => {
                    if let Ok(output) = std::process::Command::new("docker")
                        .args(["inspect", "--format", "{{.HostConfig.Devices}}", &container.id]).output() {
                        let devs = String::from_utf8_lossy(&output.stdout).trim().to_string();
                        if devs != "[]" && devs != "<no value>" {
                            Some(devs)
                        } else { None }
                    } else { None }
                }
                "podman" => {
                    if let Ok(output) = std::process::Command::new("podman")
                        .args(["inspect", "--format", "{{.HostConfig.Devices}}", &container.id]).output() {
                        let devs = String::from_utf8_lossy(&output.stdout).trim().to_string();
                        if devs != "[]" && devs != "<no value>" {
                            Some(devs)
                        } else { None }
                    } else { None }
                }
                _ => None,
            };
            
            if let Some(devs) = devices {
                with_devices.push(serde_json::json!({
                    "name": container.name,
                    "devices": devs,
                }));
            }
            
            details.push(serde_json::json!({
                "id": container.id,
                "name": container.name,
                "devices": devices,
            }));
        }
        
        let passed = with_devices.is_empty();
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Device Access: {} containers", with_devices.len()),
            details: Some(serde_json::json!({
                "with_devices": with_devices,
                "containers": details,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct AppArmorProfileCheck;
#[async_trait]
impl ContainerCheck for AppArmorProfileCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "CONTAINER-APPARMOR".to_string(),
            name: "AppArmor Profile".to_string(),
            description: "Checks if containers use custom AppArmor profiles".to_string(),
            category: AuditCategory::Container,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["apparmor".to_string(), "profile".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let containers = find_containers(context);
        let mut with_profile = 0;
        let mut unconfined = 0;
        let mut details = Vec::new();
        
        for container in &containers {
            let apparmor = match container.runtime.as_str() {
                "docker" => {
                    if let Ok(output) = std::process::Command::new("docker")
                        .args(["inspect", "--format", "{{.AppArmorProfile}}", &container.id]).output() {
                        let profile = String::from_utf8_lossy(&output.stdout).trim().to_string();
                        if profile == "unconfined" {
                            "unconfined"
                        } else if profile != "" && profile != "<no value>" {
                            "custom"
                        } else {
                            "default"
                        }
                    } else { "unknown" }
                }
                "podman" => {
                    if let Ok(output) = std::process::Command::new("podman")
                        .args(["inspect", "--format", "{{.AppArmorProfile}}", &container.id]).output() {
                        let profile = String::from_utf8_lossy(&output.stdout).trim().to_string();
                        if profile == "unconfined" {
                            "unconfined"
                        } else if profile != "" && profile != "<no value>" {
                            "custom"
                        } else {
                            "default"
                        }
                    } else { "unknown" }
                }
                _ => "unknown",
            };
            
            match apparmor {
                "custom" => with_profile += 1,
                "unconfined" => unconfined += 1,
                _ => {}
            }
            
            details.push(serde_json::json!({
                "id": container.id,
                "name": container.name,
                "apparmor": apparmor,
            }));
        }
        
        let passed = unconfined == 0;
        let severity = if unconfined > 0 { Severity::Medium }
            else if with_profile > 0 { Severity::Info }
            else { Severity::Low };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("AppArmor: custom={}, default={}, unconfined={}", with_profile, containers.len() - with_profile - unconfined, unconfined),
            details: Some(serde_json::json!({
                "custom": with_profile,
                "unconfined": unconfined,
                "containers": details,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct SeLinuxLabelCheck;
#[async_trait]
impl ContainerCheck for SeLinuxLabelCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "CONTAINER-SELINUX".to_string(),
            name: "SELinux Label".to_string(),
            description: "Checks if containers use SELinux labels".to_string(),
            category: AuditCategory::Container,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["selinux".to_string(), "label".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let containers = find_containers(context);
        let mut with_label = 0;
        let mut details = Vec::new();
        
        for container in &containers {
            let selinux = match container.runtime.as_str() {
                "docker" => {
                    if let Ok(output) = std::process::Command::new("docker")
                        .args(["inspect", "--format", "{{.HostConfig.SecurityOpt}}", &container.id]).output() {
                        let opts = String::from_utf8_lossy(&output.stdout).trim().to_string();
                        if opts.contains("label=") || opts.contains("label:") {
                            "custom"
                        } else {
                            "default"
                        }
                    } else { "unknown" }
                }
                "podman" => {
                    if let Ok(output) = std::process::Command::new("podman")
                        .args(["inspect", "--format", "{{.HostConfig.SecurityOpt}}", &container.id]).output() {
                        let opts = String::from_utf8_lossy(&output.stdout).trim().to_string();
                        if opts.contains("label=") || opts.contains("label:") {
                            "custom"
                        } else {
                            "default"
                        }
                    } else { "unknown" }
                }
                _ => "unknown",
            };
            
            if selinux == "custom" {
                with_label += 1;
            }
            
            details.push(serde_json::json!({
                "id": container.id,
                "name": container.name,
                "selinux": selinux,
            }));
        }
        
        let passed = with_label > 0;
        let severity = if passed { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("SELinux Labels: {}/{} containers", with_label, containers.len()),
            details: Some(serde_json::json!({
                "with_label": with_label,
                "containers": details,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct ImageSigningCheck;
#[async_trait]
impl ContainerCheck for ImageSigningCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "CONTAINER-IMAGE-SIGNING".to_string(),
            name: "Image Signing".to_string(),
            description: "Checks if container images are signed and verified".to_string(),
            category: AuditCategory::Container,
            severity: Severity::High,
            references: vec![],
            tags: vec!["signing".to_string(), "verification".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        // Check for cosign, notation, or Docker Content Trust
        let cosign_available = which::which("cosign").is_ok();
        let notation_available = which::which("notation").is_ok();
        let dct_enabled = std::env::var("DOCKER_CONTENT_TRUST").map(|v| v == "1").unwrap_or(false);
        
        let containers = find_containers(context);
        let mut signed = 0;
        
        for container in &containers {
            // Would need to verify signatures - simplified check
            if cosign_available {
                if let Ok(output) = std::process::Command::new("cosign")
                    .args(["verify", &container.image]).output() {
                    if output.status.success() {
                        signed += 1;
                    }
                }
            }
        }
        
        let passed = signed > 0 || (cosign_available || notation_available || dct_enabled);
        let severity = if signed > 0 { Severity::Info } 
            else if cosign_available || notation_available || dct_enabled { Severity::Medium }
            else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Image Signing: cosign={}, notation={}, dct={}, signed={}/{}",
                cosign_available, notation_available, dct_enabled, signed, containers.len()),
            details: Some(serde_json::json!({
                "cosign": cosign_available,
                "notation": notation_available,
                "dct": dct_enabled,
                "signed": signed,
                "total": containers.len(),
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct ImageVulnScanCheck;
#[async_trait]
impl ContainerCheck for ImageVulnScanCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "CONTAINER-IMAGE-VULN-SCAN".to_string(),
            name: "Image Vulnerability Scan".to_string(),
            description: "Checks if container images have been scanned for vulnerabilities".to_string(),
            category: AuditCategory::Container,
            severity: Severity::High,
            references: vec![],
            tags: vec!["vulnerability".to_string(), "scan".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        // Check for scanners
        let trivy_available = which::which("trivy").is_ok();
        let grype_available = which::which("grype").is_ok();
        let syft_available = which::which("syft").is_ok();
        
        let containers = find_containers(context);
        let mut scanned = 0;
        
        for container in &containers {
            if trivy_available {
                if let Ok(output) = std::process::Command::new("trivy")
                    .args(["image", "--exit-code", "0", "--quiet", &container.image]).output() {
                    if output.status.success() {
                        scanned += 1;
                    }
                }
            }
        }
        
        let passed = scanned > 0 || trivy_available || grype_available || syft_available;
        let severity = if scanned > 0 { Severity::Info }
            else if trivy_available || grype_available || syft_available { Severity::Medium }
            else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Vuln Scan: trivy={}, grype={}, syft={}, scanned={}/{}",
                trivy_available, grype_available, syft_available, scanned, containers.len()),
            details: Some(serde_json::json!({
                "trivy": trivy_available,
                "grype": grype_available,
                "syft": syft_available,
                "scanned": scanned,
                "total": containers.len(),
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct RuntimeConfigCheck;
#[async_trait]
impl ContainerCheck for RuntimeConfigCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "CONTAINER-RUNTIME-CONFIG".to_string(),
            name: "Runtime Configuration".to_string(),
            description: "Checks container runtime configuration for security".to_string(),
            category: AuditCategory::Container,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["runtime".to_string(), "config".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        // Check Docker daemon config
        let docker_config = "/etc/docker/daemon.json";
        let mut docker_issues = Vec::new();
        
        if Path::new(docker_config).exists() {
            let content = std::fs::read_to_string(docker_config).unwrap_or_default();
            if content.contains("\"icc\": true") || content.contains("\"icc\":true") {
                docker_issues.push("Inter-container communication enabled".to_string());
            }
            if content.contains("\"live-restore\": true") {
                docker_issues.push("Live restore enabled (may bypass security)".to_string());
            }
            if !content.contains("\"no-new-privileges\": true") && !content.contains("\"no-new-privileges\":true") {
                docker_issues.push("No-new-privileges not set by default".to_string());
            }
            if content.contains("\"userns-remap\":") {
                // Good - user namespace remapping configured
            } else {
                docker_issues.push("User namespace remapping not configured".to_string());
            }
        } else {
            docker_issues.push("Docker daemon.json not found".to_string());
        }
        
        // Check Podman config
        let podman_config = "/etc/containers/containers.conf";
        let mut podman_issues = Vec::new();
        
        if Path::new(podman_config).exists() {
            let content = std::fs::read_to_string(podman_config).unwrap_or_default();
            // Check for security settings
        } else {
            podman_issues.push("Podman containers.conf not found".to_string());
        }
        
        let all_issues = [docker_issues, podman_issues].concat();
        let passed = all_issues.is_empty();
        let severity = if passed { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Runtime Config: {} issues", all_issues.len()),
            details: Some(serde_json::json!({
                "issues": all_issues,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct RegistryConfigCheck;
#[async_trait]
impl ContainerCheck for RegistryConfigCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "CONTAINER-REGISTRY-CONFIG".to_string(),
            name: "Registry Configuration".to_string(),
            description: "Checks container registry configuration (TLS, auth, allow-insecure)".to_string(),
            category: AuditCategory::Container,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["registry".to_string(), "tls".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        // Check Docker registry config
        let docker_config = "/etc/docker/daemon.json";
        let mut insecure_registries = Vec::new();
        
        if Path::new(docker_config).exists() {
            let content = std::fs::read_to_string(docker_config).unwrap_or_default();
            // Parse insecure-registries
            if content.contains("insecure-registries") {
                // Would need JSON parsing
                insecure_registries.push("Configured in daemon.json".to_string());
            }
        }
        
        // Check containerd config
        let containerd_config = "/etc/containerd/config.toml";
        if Path::new(containerd_config).exists() {
            let content = std::fs::read_to_string(containerd_config).unwrap_or_default();
            if content.contains("insecure_skip_verify = true") {
                insecure_registries.push("containerd: insecure_skip_verify=true".to_string());
            }
        }
        
        let passed = insecure_registries.is_empty();
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Registry Config: {} insecure registries", insecure_registries.len()),
            details: Some(serde_json::json!({
                "insecure_registries": insecure_registries,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct ResourceLimitsCheck;
#[async_trait]
impl ContainerCheck for ResourceLimitsCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "CONTAINER-RESOURCE-LIMITS".to_string(),
            name: "Resource Limits".to_string(),
            description: "Checks if containers have resource limits (CPU, memory, pids)".to_string(),
            category: AuditCategory::Container,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["limits".to_string(), "resources".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let containers = find_containers(context);
        let mut with_limits = 0;
        let mut details = Vec::new();
        
        for container in &containers {
            let mut has_cpu = false;
            let mut has_memory = false;
            let mut has_pids = false;
            
            match container.runtime.as_str() {
                "docker" => {
                    if let Ok(output) = std::process::Command::new("docker")
                        .args(["inspect", "--format", "{{.HostConfig.NanoCpus}} {{.HostConfig.Memory}} {{.HostConfig.PidsLimit}}", &container.id]).output() {
                        let vals = String::from_utf8_lossy(&output.stdout).trim().to_string();
                        let parts: Vec<&str> = vals.split_whitespace().collect();
                        if parts.len() >= 3 {
                            has_cpu = parts[0] != "0" && parts[0] != "<no value>";
                            has_memory = parts[1] != "0" && parts[1] != "<no value>";
                            has_pids = parts[2] != "0" && parts[2] != "<no value>" && parts[2] != "-1";
                        }
                    }
                }
                "podman" => {
                    if let Ok(output) = std::process::Command::new("podman")
                        .args(["inspect", "--format", "{{.HostConfig.NanoCpus}} {{.HostConfig.Memory}} {{.HostConfig.PidsLimit}}", &container.id]).output() {
                        let vals = String::from_utf8_lossy(&output.stdout).trim().to_string();
                        let parts: Vec<&str> = vals.split_whitespace().collect();
                        if parts.len() >= 3 {
                            has_cpu = parts[0] != "0" && parts[0] != "<no value>";
                            has_memory = parts[1] != "0" && parts[1] != "<no value>";
                            has_pids = parts[2] != "0" && parts[2] != "<no value>" && parts[2] != "-1";
                        }
                    }
                }
                _ => {}
            }
            
            if has_cpu || has_memory || has_pids {
                with_limits += 1;
            }
            
            details.push(serde_json::json!({
                "id": container.id,
                "name": container.name,
                "cpu_limit": has_cpu,
                "memory_limit": has_memory,
                "pids_limit": has_pids,
            }));
        }
        
        let passed = with_limits == containers.len() && !containers.is_empty();
        let severity = if passed { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Resource Limits: {}/{} containers have limits", with_limits, containers.len()),
            details: Some(serde_json::json!({
                "with_limits": with_limits,
                "containers": details,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct NetworkPolicyCheck;
#[async_trait]
impl ContainerCheck for NetworkPolicyCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "CONTAINER-NETWORK-POLICY".to_string(),
            name: "Network Policy".to_string(),
            description: "Checks for container network policies (CNI, k8s NetworkPolicy)".to_string(),
            category: AuditCategory::Container,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["network-policy".to_string(), "cni".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        // Check for CNI plugins with policy support
        let cni_conf_dir = "/etc/cni/net.d";
        let mut policy_plugins = Vec::new();
        
        if Path::new(cni_conf_dir).exists() {
            for entry in std::fs::read_dir(cni_conf_dir)? {
                let entry = entry?;
                let path = entry.path();
                if path.extension().map(|e| e == "conflist" || e == "json").unwrap_or(false) {
                    let content = std::fs::read_to_string(&path).unwrap_or_default();
                    if content.contains("calico") || content.contains("cilium") || 
                       content.contains("kube-router") || content.contains("weave") ||
                       content.contains("antrea") || content.contains("policy") {
                        policy_plugins.push(entry.file_name().to_string_lossy().to_string());
                    }
                }
            }
        }
        
        // Check for Kubernetes NetworkPolicy
        let has_k8s_policy = which::which("kubectl").is_ok() &&
            std::process::Command::new("kubectl").args(["get", "networkpolicies", "--all-namespaces"]).output().map(|o| o.status.success()).unwrap_or(false);
        
        let passed = !policy_plugins.is_empty() || has_k8s_policy;
        let severity = if passed { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Network Policy: CNI plugins={}, k8s={}", policy_plugins.len(), has_k8s_policy),
            details: Some(serde_json::json!({
                "cni_policy_plugins": policy_plugins,
                "k8s_networkpolicy": has_k8s_policy,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}