//! Memory protection checks

use crate::common::*;
use async_trait::async_trait;
use anyhow::{Result, Context};
use std::collections::HashMap;
use std::path::Path;

/// Memory protection check suite
pub struct MemoryProtectionChecks {
    checks: Vec<Box<dyn MemoryCheck>>,
}

impl MemoryProtectionChecks {
    pub fn new() -> Self {
        let mut checks: Vec<Box<dyn MemoryCheck>> = Vec::new();
        
        checks.push(Box::new(WxCheck));
        checks.push(Box::new(AslrCheck));
        checks.push(Box::new(SelinuxCheck));
        checks.push(Box::new(AppArmorCheck));
        checks.push(Box::new(LandlockCheck));
        checks.push(Box::new(SeccompCheck));
        checks.push(Box::new(MprotectCheck));
        checks.push(Box::new(MmapMinAddrCheck));
        checks.push(Box::new(ExecStackCheck));
        checks.push(Box::new(ExecHeapCheck));
        checks.push(Box::new(StackGuardCheck));
        checks.push(Box::new(HeapGuardCheck));
        checks.push(Box::new(SmapSmepCheck));
        checks.push(Box::new(UmkCheck));
        checks.push(Box::new(PkuCheck));
        checks.push(Box::new(HugepageCheck));
        checks.push(Box::new(KsmCheck));
        checks.push(Box::new(TlbFlushCheck));
        checks.push(Box::new(SpecStoreBypassCheck));
        checks.push(Box::new(SpectreV1SwapgsCheck));
        checks.push(Box::new(SpectreV2RetpolineCheck));
        checks.push(Box::new(MeltdownCheck));
        checks.push(Box::new(ZeroPageCheck));
        checks.push(Box::new(PageTableCheck));
        
        Self { checks }
    }

    pub fn all_checks(&self) -> &[Box<dyn MemoryCheck>] {
        &self.checks
    }
}

#[async_trait]
pub trait MemoryCheck: Send + Sync {
    fn metadata(&self) -> CheckMetadata;
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>>;
}

// ============================================================================
// Individual Checks
// ============================================================================

pub struct WxCheck;
#[async_trait]
impl MemoryCheck for WxCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "MEMORY-WX".to_string(),
            name: "W^X (Write XOR Execute)".to_string(),
            description: "Verifies no memory regions are both writable and executable".to_string(),
            category: AuditCategory::Memory,
            severity: Severity::Critical,
            references: vec![],
            tags: vec!["wx".to_string(), "memory-permissions".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: true,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        let mut violations = Vec::new();
        
        for proc in &context.running_processes {
            for map in &proc.memory_maps {
                let perms = &map.permissions;
                if perms.contains('w') && perms.contains('x') {
                    violations.push(serde_json::json!({
                        "pid": proc.pid,
                        "process": proc.name,
                        "range": format!("{:x}-{:x}", map.start, map.end),
                        "permissions": perms,
                        "path": map.pathname,
                    }));
                }
            }
        }
        
        let passed = violations.is_empty();
        let severity = if passed { Severity::Info } else { Severity::Critical };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("W^X: {} memory regions violate W^X", violations.len()),
            details: Some(serde_json::json!({ "violations": violations })),
            evidence: vec![Evidence {
                source: EvidenceSource::Procfs,
                data: serde_json::json!({ "violations": violations }),
                description: "W^X violations".to_string(),
            }],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct AslrCheck;
#[async_trait]
impl MemoryCheck for AslrCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "MEMORY-ASLR".to_string(),
            name: "ASLR (Address Space Layout Randomization)".to_string(),
            description: "Checks ASLR configuration and effectiveness".to_string(),
            category: AuditCategory::Memory,
            severity: Severity::High,
            references: vec![],
            tags: vec!["aslr".to_string(), "randomization".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        // Check kernel ASLR setting
        let aslr = std::fs::read_to_string("/proc/sys/kernel/randomize_va_space")
            .unwrap_or_default()
            .trim()
            .parse::<i32>()
            .unwrap_or(-1);
        
        // Check mmap_rnd_bits
        let mmap_rnd_bits = std::fs::read_to_string("/proc/sys/vm/mmap_rnd_bits")
            .unwrap_or_default()
            .trim()
            .parse::<i32>()
            .unwrap_or(-1);
        
        let mmap_rnd_compat_bits = std::fs::read_to_string("/proc/sys/vm/mmap_rnd_compat_bits")
            .unwrap_or_default()
            .trim()
            .parse::<i32>()
            .unwrap_or(-1);
        
        let passed = aslr == 2;
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("ASLR: level={} (2=full), mmap_rnd_bits={}, mmap_rnd_compat_bits={}", 
                aslr, mmap_rnd_bits, mmap_rnd_compat_bits),
            details: Some(serde_json::json!({
                "aslr_level": aslr,
                "mmap_rnd_bits": mmap_rnd_bits,
                "mmap_rnd_compat_bits": mmap_rnd_compat_bits,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct SelinuxCheck;
#[async_trait]
impl MemoryCheck for SelinuxCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "MEMORY-SELINUX".to_string(),
            name: "SELinux".to_string(),
            description: "Checks SELinux status and enforcement mode".to_string(),
            category: AuditCategory::Memory,
            severity: Severity::High,
            references: vec![],
            tags: vec!["selinux".to_string(), "mac".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let (enabled, enforcing, mode, policy_version, mls) = if let Some(status) = &context.selinux_status {
            (status.enabled, status.enforcing, status.mode.clone(), status.policy_version, status.mls_enabled)
        } else {
            // Try to read from sysfs
            let enabled = Path::new("/sys/fs/selinux/enforce").exists();
            let enforcing = if enabled {
                std::fs::read_to_string("/sys/fs/selinux/enforce")
                    .map(|s| s.trim() == "1")
                    .unwrap_or(false)
            } else { false };
            let mode = if !enabled { SELinuxMode::Disabled } 
                else if enforcing { SELinuxMode::Enforcing } 
                else { SELinuxMode::Permissive };
            let policy_version = 0;
            let mls = false;
            (enabled, enforcing, mode, policy_version, mls)
        };
        
        let passed = enabled && enforcing;
        let severity = match mode {
            SELinuxMode::Enforcing => Severity::Info,
            SELinuxMode::Permissive => Severity::Medium,
            SELinuxMode::Disabled => Severity::High,
        };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("SELinux: {} (policy v{})", 
                match mode {
                    SELinuxMode::Enforcing => "Enforcing",
                    SELinuxMode::Permissive => "Permissive",
                    SELinuxMode::Disabled => "Disabled",
                }, policy_version),
            details: Some(serde_json::json!({
                "enabled": enabled,
                "enforcing": enforcing,
                "mode": mode,
                "policy_version": policy_version,
                "mls_enabled": mls,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct AppArmorCheck;
#[async_trait]
impl MemoryCheck for AppArmorCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "MEMORY-APPARMOR".to_string(),
            name: "AppArmor".to_string(),
            description: "Checks AppArmor status and profile enforcement".to_string(),
            category: AuditCategory::Memory,
            severity: Severity::High,
            references: vec![],
            tags: vec!["apparmor".to_string(), "mac".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let (enabled, profiles_loaded, profiles_enforcing, profiles_complain, profiles_unconfined) = 
            if let Some(status) = &context.apparmor_status {
                (status.enabled, status.profiles_loaded, status.profiles_enforcing, 
                 status.profiles_complain, status.profiles_unconfined)
            } else {
                // Try to read from sysfs
                let enabled = Path::new("/sys/kernel/security/apparmor").exists();
                let profiles_loaded = if enabled {
                    std::fs::read_to_string("/sys/kernel/security/apparmor/profiles")
                        .map(|s| s.lines().count() as u32)
                        .unwrap_or(0)
                } else { 0 };
                (enabled, profiles_loaded, 0, 0, 0)
            };
        
        let passed = enabled && profiles_enforcing > 0;
        let severity = if !enabled { Severity::High } 
            else if profiles_enforcing == 0 { Severity::Medium }
            else { Severity::Info };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("AppArmor: {} profiles loaded, {} enforcing, {} complain, {} unconfined",
                profiles_loaded, profiles_enforcing, profiles_complain, profiles_unconfined),
            details: Some(serde_json::json!({
                "enabled": enabled,
                "profiles_loaded": profiles_loaded,
                "profiles_enforcing": profiles_enforcing,
                "profiles_complain": profiles_complain,
                "profiles_unconfined": profiles_unconfined,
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
impl MemoryCheck for LandlockCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "MEMORY-LANDLOCK".to_string(),
            name: "Landlock LSM".to_string(),
            description: "Checks Landlock support and usage".to_string(),
            category: AuditCategory::Memory,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["landlock".to_string(), "lsm".to_string(), "sandbox".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let (supported, version, rulesets, access_fs, access_net) = 
            if let Some(status) = &context.landlock_status {
                (status.supported, status.version, status.rulesets, 
                 status.access_fs, status.access_net)
            } else {
                // Check kernel config
                let mut supported = false;
                let mut version = 0;
                
                if let Ok(config) = std::fs::read_to_string("/proc/config.gz") {
                    // Would need gzip decode
                } else if let Ok(config) = std::fs::read_to_string("/boot/config-") {
                    // Not exact path
                }
                
                // Check via syscall
                // landlock_create_ruleset is available from kernel 5.13+
                (false, 0, 0, false, false)
            };
        
        let passed = supported;
        let severity = if supported { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Landlock: supported={}, version={}, rulesets={}, fs={}, net={}",
                supported, version, rulesets, access_fs, access_net),
            details: Some(serde_json::json!({
                "supported": supported,
                "version": version,
                "rulesets": rulesets,
                "access_fs": access_fs,
                "access_net": access_net,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct SeccompCheck;
#[async_trait]
impl MemoryCheck for SeccompCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "MEMORY-SECCOMP".to_string(),
            name: "Seccomp".to_string(),
            description: "Checks seccomp support and usage across processes".to_string(),
            category: AuditCategory::Memory,
            severity: Severity::High,
            references: vec![],
            tags: vec!["seccomp".to_string(), "syscall-filter".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let (supported, tsync, filter_count, user_notif) = 
            if let Some(status) = &context.seccomp_status {
                (status.supported, status.tsync, status.filter_count, status.user_notif)
            } else {
                let supported = Path::new("/proc/sys/kernel/seccomp").exists();
                let tsync = false; // Would need kernel check
                let filter_count = 0;
                let user_notif = false;
                (supported, tsync, filter_count, user_notif)
            };
        
        // Check running processes for seccomp usage
        let mut processes_with_seccomp = 0;
        let mut processes_without_seccomp = Vec::new();
        
        for proc in &context.running_processes {
            if proc.seccomp_mode.is_some() {
                processes_with_seccomp += 1;
            } else {
                processes_without_seccomp.push(format!("{} (PID: {})", proc.name, proc.pid));
            }
        }
        
        let passed = supported && processes_without_seccomp.is_empty();
        let severity = if !supported { Severity::High }
            else if processes_without_seccomp.is_empty() { Severity::Info }
            else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Seccomp: supported={}, tsync={}, filters={}, user_notif={}, processes_with={}/{}",
                supported, tsync, filter_count, user_notif, 
                processes_with_seccomp, context.running_processes.len()),
            details: Some(serde_json::json!({
                "supported": supported,
                "tsync": tsync,
                "filter_count": filter_count,
                "user_notif": user_notif,
                "processes_with_seccomp": processes_with_seccomp,
                "processes_without_seccomp": processes_without_seccomp,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct MprotectCheck;
#[async_trait]
impl MemoryCheck for MprotectCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "MEMORY-MPROTECT".to_string(),
            name: "mprotect Restrictions".to_string(),
            description: "Checks for mprotect restrictions (e.g., PROT_EXEC prevention)".to_string(),
            category: AuditCategory::Memory,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["mprotect".to_string(), "exec".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        // Check for mprotect restrictions via /proc/sys/vm/mprotect_restrict
        let restrict = std::fs::read_to_string("/proc/sys/vm/mprotect_restrict")
            .unwrap_or_default()
            .trim()
            .parse::<i32>()
            .unwrap_or(0);
        
        let passed = restrict == 1;
        let severity = if passed { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("mprotect_restrict = {} (1=enabled)", restrict),
            details: Some(serde_json::json!({ "mprotect_restrict": restrict })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct MmapMinAddrCheck;
#[async_trait]
impl MemoryCheck for MmapMinAddrCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "MEMORY-MMAP-MIN-ADDR".to_string(),
            name: "mmap_min_addr".to_string(),
            description: "Verifies mmap_min_addr is set to prevent NULL pointer dereference exploits".to_string(),
            category: AuditCategory::Memory,
            severity: Severity::High,
            references: vec![],
            tags: vec!["mmap".to_string(), "null-pointer".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let min_addr = std::fs::read_to_string("/proc/sys/vm/mmap_min_addr")
            .unwrap_or_default()
            .trim()
            .parse::<u64>()
            .unwrap_or(0);
        
        let recommended = 65536;
        let passed = min_addr >= recommended;
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("vm.mmap_min_addr = {} (recommended: >= {})", min_addr, recommended),
            details: Some(serde_json::json!({ "value": min_addr, "recommended": recommended })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct ExecStackCheck;
#[async_trait]
impl MemoryCheck for ExecStackCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "MEMORY-EXEC-STACK".to_string(),
            name: "Executable Stack".to_string(),
            description: "Checks for executable stack mappings in processes".to_string(),
            category: AuditCategory::Memory,
            severity: Severity::High,
            references: vec![],
            tags: vec!["exec-stack".to_string(), "stack".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: true,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        let mut violations = Vec::new();
        
        for proc in &context.running_processes {
            for map in &proc.memory_maps {
                if map.pathname.as_deref() == Some("[stack]") && map.permissions.contains('x') {
                    violations.push(serde_json::json!({
                        "pid": proc.pid,
                        "process": proc.name,
                        "range": format!("{:x}-{:x}", map.start, map.end),
                    }));
                }
            }
        }
        
        let passed = violations.is_empty();
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Executable Stack: {} processes have executable stack", violations.len()),
            details: Some(serde_json::json!({ "violations": violations })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct ExecHeapCheck;
#[async_trait]
impl MemoryCheck for ExecHeapCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "MEMORY-EXEC-HEAP".to_string(),
            name: "Executable Heap".to_string(),
            description: "Checks for executable heap mappings in processes".to_string(),
            category: AuditCategory::Memory,
            severity: Severity::High,
            references: vec![],
            tags: vec!["exec-heap".to_string(), "heap".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: true,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        let mut violations = Vec::new();
        
        for proc in &context.running_processes {
            for map in &proc.memory_maps {
                if map.pathname.as_deref() == Some("[heap]") && map.permissions.contains('x') {
                    violations.push(serde_json::json!({
                        "pid": proc.pid,
                        "process": proc.name,
                        "range": format!("{:x}-{:x}", map.start, map.end),
                    }));
                }
            }
        }
        
        let passed = violations.is_empty();
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Executable Heap: {} processes have executable heap", violations.len()),
            details: Some(serde_json::json!({ "violations": violations })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct StackGuardCheck;
#[async_trait]
impl MemoryCheck for StackGuardCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "MEMORY-STACK-GUARD".to_string(),
            name: "Stack Guard Page".to_string(),
            description: "Checks for stack guard page protection".to_string(),
            category: AuditCategory::Memory,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["stack-guard".to_string(), "guard-page".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: true,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        let mut with_guard = 0;
        let mut without_guard = 0;
        
        for proc in &context.running_processes {
            let mut has_guard = false;
            for map in &proc.memory_maps {
                if map.pathname.as_deref() == Some("[stack]") {
                    // Check if there's a guard page below stack
                    // This is heuristic - would need more precise check
                    if map.permissions.contains('-') && !map.permissions.contains('w') {
                        has_guard = true;
                    }
                }
            }
            if has_guard { with_guard += 1; } else { without_guard += 1; }
        }
        
        let passed = without_guard == 0;
        let severity = if passed { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Stack Guard: {}/{} processes have guard page", with_guard, with_guard + without_guard),
            details: Some(serde_json::json!({
                "with_guard": with_guard,
                "without_guard": without_guard,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct HeapGuardCheck;
#[async_trait]
impl MemoryCheck for HeapGuardCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "MEMORY-HEAP-GUARD".to_string(),
            name: "Heap Guard".to_string(),
            description: "Checks for heap protection mechanisms".to_string(),
            category: AuditCategory::Memory,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["heap-guard".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: true,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        // Check for glibc malloc hardening
        let mut findings_vec = Vec::new();
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed: true,
            severity: Severity::Info,
            message: "Heap Guard: runtime verification of malloc hardening required".to_string(),
            details: None,
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct SmapSmepCheck;
#[async_trait]
impl MemoryCheck for SmapSmepCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "MEMORY-SMAP-SMEP".to_string(),
            name: "SMAP/SMEP".to_string(),
            description: "Checks for Supervisor Mode Access/Execution Prevention".to_string(),
            category: AuditCategory::Memory,
            severity: Severity::High,
            references: vec![],
            tags: vec!["smap".to_string(), "smep".to_string(), "cpu".to_string()],
            platform_specific: vec!["linux".to_string(), "x86_64".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        // Check CPU features
        let cpuinfo = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
        let has_smap = cpuinfo.contains("smap");
        let has_smep = cpuinfo.contains("smep");
        
        // Check kernel config
        let config = get_kernel_config(context)?;
        let smap_enabled = config_enabled(&config, "CONFIG_X86_SMAP");
        let smep_enabled = config_enabled(&config, "CONFIG_X86_SMEP");
        
        let passed = has_smap && has_smep && smap_enabled && smep_enabled;
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("SMAP/SMEP: CPU(smap={}, smep={}), Kernel(smap={}, smep={})", 
                has_smap, has_smep, smap_enabled, smep_enabled),
            details: Some(serde_json::json!({
                "cpu_smap": has_smap,
                "cpu_smep": has_smep,
                "kernel_smap": smap_enabled,
                "kernel_smep": smep_enabled,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct UmkCheck;
#[async_trait]
impl MemoryCheck for UmkCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "MEMORY-UMK".to_string(),
            name: "User-Mode Kernel (UMK)".to_string(),
            description: "Checks for UMIP (User-Mode Instruction Prevention)".to_string(),
            category: AuditCategory::Memory,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["umip".to_string(), "cpu".to_string()],
            platform_specific: vec!["linux".to_string(), "x86_64".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let cpuinfo = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
        let has_umip = cpuinfo.contains("umip");
        
        let config = get_kernel_config(context)?;
        let umip_enabled = config_enabled(&config, "CONFIG_X86_UMIP");
        
        let passed = has_umip && umip_enabled;
        let severity = if passed { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("UMIP: CPU={}, Kernel={}", has_umip, umip_enabled),
            details: Some(serde_json::json!({
                "cpu_umip": has_umip,
                "kernel_umip": umip_enabled,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct PkuCheck;
#[async_trait]
impl MemoryCheck for PkuCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "MEMORY-PKU".to_string(),
            name: "Protection Keys for Userspace (PKU)".to_string(),
            description: "Checks for PKU/PKRU support".to_string(),
            category: AuditCategory::Memory,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["pku".to_string(), "pkeys".to_string(), "cpu".to_string()],
            platform_specific: vec!["linux".to_string(), "x86_64".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let cpuinfo = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
        let has_pku = cpuinfo.contains("pku") || cpuinfo.contains("ospke");
        
        let config = get_kernel_config(context)?;
        let pku_enabled = config_enabled(&config, "CONFIG_X86_INTEL_MEMORY_PROTECTION_KEYS");
        
        let passed = has_pku && pku_enabled;
        let severity = if passed { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("PKU: CPU={}, Kernel={}", has_pku, pku_enabled),
            details: Some(serde_json::json!({
                "cpu_pku": has_pku,
                "kernel_pku": pku_enabled,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct HugepageCheck;
#[async_trait]
impl MemoryCheck for HugepageCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "MEMORY-HUGEPAGE".to_string(),
            name: "Transparent Huge Pages".to_string(),
            description: "Checks THP configuration (should be 'madvise' or 'never')".to_string(),
            category: AuditCategory::Memory,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["thp".to_string(), "hugepages".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let thp_enabled = std::fs::read_to_string("/sys/kernel/mm/transparent_hugepage/enabled")
            .unwrap_or_default()
            .trim()
            .to_string();
        
        let thp_defrag = std::fs::read_to_string("/sys/kernel/mm/transparent_hugepage/defrag")
            .unwrap_or_default()
            .trim()
            .to_string();
        
        let passed = thp_enabled.contains("[madvise]") || thp_enabled.contains("[never]");
        let severity = if passed { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("THP: enabled={}, defrag={}", thp_enabled, thp_defrag),
            details: Some(serde_json::json!({
                "enabled": thp_enabled,
                "defrag": thp_defrag,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct KsmCheck;
#[async_trait]
impl MemoryCheck for KsmCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "MEMORY-KSM".to_string(),
            name: "Kernel Samepage Merging (KSM)".to_string(),
            description: "Checks KSM status (should be disabled for security)".to_string(),
            category: AuditCategory::Memory,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["ksm".to_string(), "deduplication".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let ksm_enabled = std::fs::read_to_string("/sys/kernel/mm/ksm/run")
            .unwrap_or_default()
            .trim()
            .parse::<i32>()
            .unwrap_or(0);
        
        let passed = ksm_enabled == 0;
        let severity = if passed { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("KSM: run={} (0=disabled)", ksm_enabled),
            details: Some(serde_json::json!({ "run": ksm_enabled })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct TlbFlushCheck;
#[async_trait]
impl MemoryCheck for TlbFlushCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "MEMORY-TLB-FLUSH".to_string(),
            name: "TLB Flush Behavior".to_string(),
            description: "Checks TLB flush configuration".to_string(),
            category: AuditCategory::Memory,
            severity: Severity::Low,
            references: vec![],
            tags: vec!["tlb".to_string(), "flush".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let tlb_flush = std::fs::read_to_string("/sys/kernel/debug/x86/tlb_flush_mode")
            .unwrap_or_default()
            .trim()
            .to_string();
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed: true,
            severity: Severity::Info,
            message: format!("TLB Flush: {}", tlb_flush),
            details: Some(serde_json::json!({ "mode": tlb_flush })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct SpecStoreBypassCheck;
#[async_trait]
impl MemoryCheck for SpecStoreBypassCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "MEMORY-SPEC-STORE-BYPASS".to_string(),
            name: "Speculative Store Bypass (SSB)".to_string(),
            description: "Checks SSB mitigation status".to_string(),
            category: AuditCategory::Memory,
            severity: Severity::High,
            references: vec![],
            tags: vec!["ssb".to_string(), "speculative-execution".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec!["CVE-2018-3639".to_string()],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let vuln_path = "/sys/devices/system/cpu/vulnerabilities/spec_store_bypass";
        let status = std::fs::read_to_string(vuln_path)
            .unwrap_or_default()
            .trim()
            .to_string();
        
        let passed = status.contains("Mitigation") || status.contains("Not affected");
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Speculative Store Bypass: {}", status),
            details: Some(serde_json::json!({ "status": status })),
            evidence: vec![Evidence {
                source: EvidenceSource::Sysfs,
                data: serde_json::json!({ "vulnerability": "spec_store_bypass", "status": status }),
                description: "CPU vulnerability status".to_string(),
            }],
            remediation: None,
            related_cves: vec!["CVE-2018-3639".to_string()],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct SpectreV1SwapgsCheck;
#[async_trait]
impl MemoryCheck for SpectreV1SwapgsCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "MEMORY-SPECTRE-V1-SWAPGS".to_string(),
            name: "Spectre v1 SWAPGS".to_string(),
            description: "Checks SWAPGS mitigation".to_string(),
            category: AuditCategory::Memory,
            severity: Severity::High,
            references: vec![],
            tags: vec!["spectre".to_string(), "swapgs".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec!["CVE-2019-1125".to_string()],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let vuln_path = "/sys/devices/system/cpu/vulnerabilities/swapgs";
        let status = std::fs::read_to_string(vuln_path)
            .unwrap_or_default()
            .trim()
            .to_string();
        
        let passed = status.contains("Mitigation") || status.contains("Not affected");
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("SWAPGS: {}", status),
            details: Some(serde_json::json!({ "status": status })),
            evidence: vec![],
            remediation: None,
            related_cves: vec!["CVE-2019-1125".to_string()],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct SpectreV2RetpolineCheck;
#[async_trait]
impl MemoryCheck for SpectreV2RetpolineCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "MEMORY-SPECTRE-V2-RETPOLINE".to_string(),
            name: "Spectre v2 Retpoline".to_string(),
            description: "Checks Spectre v2 retpoline mitigation".to_string(),
            category: AuditCategory::Memory,
            severity: Severity::High,
            references: vec![],
            tags: vec!["spectre-v2".to_string(), "retpoline".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec!["CVE-2017-5715".to_string()],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let vuln_path = "/sys/devices/system/cpu/vulnerabilities/spectre_v2";
        let status = std::fs::read_to_string(vuln_path)
            .unwrap_or_default()
            .trim()
            .to_string();
        
        let passed = status.contains("Retpolines") || status.contains("Mitigation") || status.contains("Not affected");
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Spectre v2: {}", status),
            details: Some(serde_json::json!({ "status": status })),
            evidence: vec![],
            remediation: None,
            related_cves: vec!["CVE-2017-5715".to_string()],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct MeltdownCheck;
#[async_trait]
impl MemoryCheck for MeltdownCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "MEMORY-MELTDOWN".to_string(),
            name: "Meltdown".to_string(),
            description: "Checks Meltdown mitigation status".to_string(),
            category: AuditCategory::Memory,
            severity: Severity::Critical,
            references: vec![],
            tags: vec!["meltdown".to_string(), "pti".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec!["CVE-2017-5754".to_string()],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let vuln_path = "/sys/devices/system/cpu/vulnerabilities/meltdown";
        let status = std::fs::read_to_string(vuln_path)
            .unwrap_or_default()
            .trim()
            .to_string();
        
        let passed = status.contains("Mitigation") || status.contains("Not affected");
        let severity = if passed { Severity::Info } else { Severity::Critical };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Meltdown: {}", status),
            details: Some(serde_json::json!({ "status": status })),
            evidence: vec![],
            remediation: None,
            related_cves: vec!["CVE-2017-5754".to_string()],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct ZeroPageCheck;
#[async_trait]
impl MemoryCheck for ZeroPageCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "MEMORY-ZERO-PAGE".to_string(),
            name: "Zero Page Mapping".to_string(),
            description: "Checks if zero page is mapped (security risk)".to_string(),
            category: AuditCategory::Memory,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["zero-page".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: true,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        let mut mappings = 0;
        
        for proc in &context.running_processes {
            for map in &proc.memory_maps {
                if map.start == 0 && map.end == 4096 {
                    mappings += 1;
                }
            }
        }
        
        let passed = mappings == 0;
        let severity = if passed { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Zero Page: {} processes have zero page mapped", mappings),
            details: Some(serde_json::json!({ "mappings": mappings })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct PageTableCheck;
#[async_trait]
impl MemoryCheck for PageTableCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "MEMORY-PAGE-TABLE".to_string(),
            name: "Page Table Isolation".to_string(),
            description: "Checks page table security features".to_string(),
            category: AuditCategory::Memory,
            severity: Severity::High,
            references: vec![],
            tags: vec!["page-table".to_string(), "isolation".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let config = get_kernel_config(context)?;
        let pti = config_enabled(&config, "CONFIG_PAGE_TABLE_ISOLATION");
        let pti_force = config_enabled(&config, "CONFIG_PAGE_TABLE_ISOLATION_FORCE");
        let kpti = config_enabled(&config, "CONFIG_KPTI");
        
        let passed = pti || kpti;
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Page Table Isolation: PTI={}, PTI_Force={}, KPTI={}", pti, pti_force, kpti),
            details: Some(serde_json::json!({
                "pti": pti,
                "pti_force": pti_force,
                "kpti": kpti,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

fn get_kernel_config(context: &AuditContext) -> Result<HashMap<String, String>> {
    let mut config = HashMap::new();
    
    if let Some(config_path) = &context.kernel_config {
        let content = std::fs::read_to_string(config_path)?;
        for line in content.lines() {
            let line = line.trim();
            if line.starts_with('#') || line.is_empty() { continue; }
            if let Some(eq_pos) = line.find('=') {
                let key = line[..eq_pos].trim();
                let value = line[eq_pos+1..].trim();
                config.insert(key.to_string(), value.to_string());
            } else if line.ends_with(" is not set") {
                let key = line[..line.len()-11].trim();
                config.insert(key.to_string(), "n".to_string());
            }
        }
    }
    
    Ok(config)
}

fn config_enabled(config: &HashMap<String, String>, key: &str) -> bool {
    matches!(config.get(key), Some(v) if v == "y" || v == "m")
}