//! Kernel hardening checks

use crate::common::*;
use async_trait::async_trait;
use anyhow::{Result, Context};
use std::collections::HashMap;
use std::path::Path;

/// Kernel hardening check suite
pub struct KernelHardeningChecks {
    checks: Vec<Box<dyn KernelCheck>>,
}

impl KernelHardeningChecks {
    pub fn new() -> Self {
        let mut checks: Vec<Box<dyn KernelCheck>> = Vec::new();
        
        // Configuration-based checks
        checks.push(Box::new(HardenedUsercopyCheck));
        checks.push(Box::new(KptiCheck));
        checks.push(Box::new(LockdownCheck));
        checks.push(Box::new(PageTableIsolationCheck));
        checks.push(Box::new(VsyscallCheck));
        checks.push(Box::new(ModuleSigningCheck));
        checks.push(Box::new(ModuleSigEnforceCheck));
        checks.push(Box::new(StrictDevmemCheck));
        checks.push(Box::new(DebugRoCheck));
        checks.push(Box::new(SetuidDumpableCheck));
        checks.push(Box::new(UnprivilegedBpfCheck));
        checks.push(Box::new(UnprivilegedUserNsCheck));
        checks.push(Box::new(PerfEventParanoidCheck));
        checks.push(Box::new(KptrRestrictCheck));
        checks.push(Box::new(DmesgRestrictCheck));
        checks.push(Box::new(SysctlChecks));
        checks.push(Box::new(SlabMergeCheck));
        checks.push(Box::new(PageAllocShuffleCheck));
        checks.push(Box::new(RandomizeKstackOffsetCheck));
        checks.push(Box::new(InitOnAllocCheck));
        checks.push(Box::new(InitOnFreeCheck));
        checks.push(Box::new(ZeroCallUsedRegsCheck));
        checks.push(Box::new(StructleakCheck));
        checks.push(Box::new(RefcountCheck));
        checks.push(Box::new(DebugListCheck));
        checks.push(Box::new(DebugSgCheck));
        checks.push(Box::new(DebugCredsCheck));
        checks.push(Box::new(DebugNotifiersCheck));
        checks.push(Box::new(HardenedUsercopyPgszCheck));
        checks.push(Box::new(FortifySourceCheck));
        checks.push(Box::new(StackProtectorCheck));
        checks.push(Box::new(StackProtectorStrongCheck));
        checks.push(Box::new(StackClashProtectionCheck));
        checks.push(Box::new(CfiCheck));
        checks.push(Box::new(ShadowCallStackCheck));
        checks.push(Box::new(KcfiCheck));
        checks.push(Box::new(RetpolineCheck));
        checks.push(Box::new(SpectreV1Check));
        checks.push(Box::new(SpectreV2Check));
        checks.push(Box::new(MeltdownCheck));
        checks.push(Box::new(L1tfCheck));
        checks.push(Box::new(MdsCheck));
        checks.push(Box::new(TaaCheck));
        checks.push(Box::new(ItlbMultihitCheck));
        checks.push(Box::new(SrbdsCheck));
        checks.push(Box::new(MmioStaleDataCheck));
        checks.push(Box::new(RegFileDataSamplingCheck));
        checks.push(Box::new(GdsCheck));
        
        Self { checks }
    }

    pub fn all_checks(&self) -> &[Box<dyn KernelCheck>] {
        &self.checks
    }
}

#[async_trait]
pub trait KernelCheck: Send + Sync {
    fn metadata(&self) -> CheckMetadata;
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>>;
}

/// Helper to read kernel config
fn get_kernel_config(context: &AuditContext) -> Result<HashMap<String, String>> {
    let mut config = HashMap::new();
    
    if let Some(config_path) = &context.kernel_config {
        let content = std::fs::read_to_string(config_path)
            .context("Failed to read kernel config")?;
        
        for line in content.lines() {
            let line = line.trim();
            if line.starts_with('#') || line.is_empty() {
                continue;
            }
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
    
    // Also check /proc/config.gz if available
    if config.is_empty() && Path::new("/proc/config.gz").exists() {
        use flate2::read::GzDecoder;
        use std::io::Read;
        let file = std::fs::File::open("/proc/config.gz")?;
        let mut decoder = GzDecoder::new(file);
        let mut content = String::new();
        decoder.read_to_string(&mut content)?;
        
        for line in content.lines() {
            let line = line.trim();
            if line.starts_with('#') || line.is_empty() {
                continue;
            }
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

fn config_value(config: &HashMap<String, String>, key: &str) -> Option<String> {
    config.get(key).cloned()
}

// ============================================================================
// Individual Checks
// ============================================================================

pub struct HardenedUsercopyCheck;
#[async_trait]
impl KernelCheck for HardenedUsercopyCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-HARDENED-USERCOPY".to_string(),
            name: "CONFIG_HARDENED_USERCOPY".to_string(),
            description: "Validates that kernel hardened usercopy is enabled to prevent buffer overflows in copy_to/from_user".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::High,
            references: vec![
                "https://www.kernel.org/doc/html/latest/admin-guide/hardened-usercopy.html".to_string(),
                "https://lwn.net/Articles/693939/".to_string(),
            ],
            tags: vec!["hardening".to_string(), "memory-safety".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec!["CVE-2017-1000112".to_string()],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let config = get_kernel_config(context)?;
        let enabled = config_enabled(&config, "CONFIG_HARDENED_USERCOPY");
        let fallback = config_enabled(&config, "CONFIG_HARDENED_USERCOPY_FALLBACK");
        let pgtable = config_enabled(&config, "CONFIG_HARDENED_USERCOPY_PAGESPAN");
        
        let mut findings = Vec::new();
        
        if !enabled {
            findings.push(Finding {
                check_id: self.metadata().id.clone(),
                passed: false,
                severity: Severity::High,
                message: "CONFIG_HARDENED_USERCOPY is not enabled".to_string(),
                details: Some(serde_json::json!({
                    "config_value": config.get("CONFIG_HARDENED_USERCOPY"),
                    "fallback_enabled": fallback,
                    "pagespan_enabled": pgtable,
                })),
                evidence: vec![Evidence {
                    source: EvidenceSource::ConfigFile,
                    data: serde_json::json!({ "config": config }),
                    description: "Kernel configuration".to_string(),
                }],
                remediation: None,
                related_cves: vec!["CVE-2017-1000112".to_string()],
                compliance_refs: vec![],
            });
        } else {
            findings.push(Finding {
                check_id: self.metadata().id.clone(),
                passed: true,
                severity: Severity::Info,
                message: "CONFIG_HARDENED_USERCOPY is enabled".to_string(),
                details: Some(serde_json::json!({
                    "fallback_enabled": fallback,
                    "pagespan_enabled": pgtable,
                })),
                evidence: vec![],
                remediation: None,
                related_cves: vec![],
                compliance_refs: vec![],
            });
        }
        
        Ok(findings)
    }
}

pub struct KptiCheck;
#[async_trait]
impl KernelCheck for KptiCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-KPTI".to_string(),
            name: "Kernel Page Table Isolation (KPTI)".to_string(),
            description: "Verifies KPTI is enabled to mitigate Meltdown (CVE-2017-5754)".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::Critical,
            references: vec![
                "https://www.kernel.org/doc/html/latest/admin-guide/kpti.html".to_string(),
                "https://meltdownattack.com/".to_string(),
            ],
            tags: vec!["meltdown".to_string(), "side-channel".to_string()],
            platform_specific: vec!["linux".to_string(), "x86_64".to_string()],
            requires_root: false,
            cve_ids: vec!["CVE-2017-5754".to_string()],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let config = get_kernel_config(context)?;
        let enabled = config_enabled(&config, "CONFIG_PAGE_TABLE_ISOLATION");
        let force = config_enabled(&config, "CONFIG_PAGE_TABLE_ISOLATION_FORCE");
        
        // Also check runtime status
        let runtime_enabled = Path::new("/sys/kernel/debug/x86/pti_enabled").exists() &&
            std::fs::read_to_string("/sys/kernel/debug/x86/pti_enabled")
                .map(|s| s.trim() == "1")
                .unwrap_or(false);
        
        let mut findings = Vec::new();
        
        if !enabled {
            findings.push(Finding {
                check_id: self.metadata().id.clone(),
                passed: false,
                severity: Severity::Critical,
                message: "KPTI (CONFIG_PAGE_TABLE_ISOLATION) is not enabled".to_string(),
                details: Some(serde_json::json!({
                    "config_value": config.get("CONFIG_PAGE_TABLE_ISOLATION"),
                    "force_enabled": force,
                    "runtime_enabled": runtime_enabled,
                })),
                evidence: vec![Evidence {
                    source: EvidenceSource::ConfigFile,
                    data: serde_json::json!({ "config": config }),
                    description: "Kernel configuration".to_string(),
                }],
                remediation: None,
                related_cves: vec!["CVE-2017-5754".to_string()],
                compliance_refs: vec![],
            });
        } else {
            findings.push(Finding {
                check_id: self.metadata().id.clone(),
                passed: true,
                severity: Severity::Info,
                message: "KPTI is enabled".to_string(),
                details: Some(serde_json::json!({
                    "force_enabled": force,
                    "runtime_enabled": runtime_enabled,
                })),
                evidence: vec![],
                remediation: None,
                related_cves: vec![],
                compliance_refs: vec![],
            });
        }
        
        Ok(findings)
    }
}

pub struct LockdownCheck;
#[async_trait]
impl KernelCheck for LockdownCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-LOCKDOWN".to_string(),
            name: "Kernel Lockdown Mode".to_string(),
            description: "Checks if kernel lockdown mode is enabled to prevent root from modifying kernel code".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::High,
            references: vec![
                "https://www.kernel.org/doc/html/latest/admin-guide/LSM/lockdown.html".to_string(),
            ],
            tags: vec!["lockdown".to_string(), "integrity".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let config = get_kernel_config(context)?;
        let enabled = config_enabled(&config, "CONFIG_LOCK_DOWN_KERNEL");
        let default = config_value(&config, "CONFIG_DEFAULT_LOCKDOWN");
        
        // Check runtime status
        let (runtime_mode, runtime_enabled) = if Path::new("/sys/kernel/security/lockdown").exists() {
            let content = std::fs::read_to_string("/sys/kernel/security/lockdown")?;
            let mode = content.trim();
            (Some(mode.to_string()), mode != "none")
        } else {
            (None, false)
        };
        
        let mut findings = Vec::new();
        
        if !enabled {
            findings.push(Finding {
                check_id: self.metadata().id.clone(),
                passed: false,
                severity: Severity::High,
                message: "Kernel lockdown mode is not compiled in".to_string(),
                details: Some(serde_json::json!({
                    "config_value": config.get("CONFIG_LOCK_DOWN_KERNEL"),
                    "default_mode": default,
                    "runtime_mode": runtime_mode,
                    "runtime_enabled": runtime_enabled,
                })),
                evidence: vec![],
                remediation: None,
                related_cves: vec![],
                compliance_refs: vec![],
            });
        } else if !runtime_enabled {
            findings.push(Finding {
                check_id: self.metadata().id.clone(),
                passed: false,
                severity: Severity::Medium,
                message: "Kernel lockdown mode is compiled but not enabled at runtime".to_string(),
                details: Some(serde_json::json!({
                    "default_mode": default,
                    "runtime_mode": runtime_mode,
                })),
                evidence: vec![Evidence {
                    source: EvidenceSource::Sysfs,
                    data: serde_json::json!({ "lockdown": runtime_mode }),
                    description: "Runtime lockdown status".to_string(),
                }],
                remediation: None,
                related_cves: vec![],
                compliance_refs: vec![],
            });
        } else {
            findings.push(Finding {
                check_id: self.metadata().id.clone(),
                passed: true,
                severity: Severity::Info,
                message: format!("Kernel lockdown mode is enabled: {}", runtime_mode.unwrap_or_default()),
                details: Some(serde_json::json!({
                    "runtime_mode": runtime_mode,
                    "default_mode": default,
                })),
                evidence: vec![],
                remediation: None,
                related_cves: vec![],
                compliance_refs: vec![],
            });
        }
        
        Ok(findings)
    }
}

pub struct PageTableIsolationCheck;
#[async_trait]
impl KernelCheck for PageTableIsolationCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-PTI".to_string(),
            name: "Page Table Isolation (PTI)".to_string(),
            description: "Verifies PTI is active for kernel/user page table separation".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::Critical,
            references: vec![],
            tags: vec!["pti".to_string(), "meltdown".to_string()],
            platform_specific: vec!["linux".to_string(), "x86_64".to_string()],
            requires_root: false,
            cve_ids: vec!["CVE-2017-5754".to_string()],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        // Check CPU vulnerabilities
        let vuln_path = "/sys/devices/system/cpu/vulnerabilities";
        let mut findings = Vec::new();
        
        if Path::new(vuln_path).exists() {
            let meltdown = std::fs::read_to_string(format!("{}/meltdown", vuln_path))
                .unwrap_or_default()
                .trim()
                .to_string();
            
            let passed = meltdown.contains("Mitigation") || meltdown.contains("Not affected");
            
            findings.push(Finding {
                check_id: self.metadata().id.clone(),
                passed,
                severity: if passed { Severity::Info } else { Severity::Critical },
                message: format!("Meltdown mitigation status: {}", meltdown),
                details: Some(serde_json::json!({ "meltdown_status": meltdown })),
                evidence: vec![Evidence {
                    source: EvidenceSource::Sysfs,
                    data: serde_json::json!({ "meltdown": meltdown }),
                    description: "CPU vulnerability status".to_string(),
                }],
                remediation: None,
                related_cves: vec!["CVE-2017-5754".to_string()],
                compliance_refs: vec![],
            });
        }
        
        Ok(findings)
    }
}

pub struct VsyscallCheck;
#[async_trait]
impl KernelCheck for VsyscallCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-VSYSCALL".to_string(),
            name: "Vsyscall Mapping".to_string(),
            description: "Checks vsyscall mapping configuration (should be 'none' or 'emulate')".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["vsyscall".to_string(), "asm".to_string()],
            platform_specific: vec!["linux".to_string(), "x86_64".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let config = get_kernel_config(context)?;
        let vsyscall = config_value(&config, "CONFIG_LEGACY_VSYSCALL_NONE")
            .or_else(|| config_value(&config, "CONFIG_LEGACY_VSYSCALL_EMULATE"))
            .or_else(|| config_value(&config, "CONFIG_LEGACY_VSYSCALL"));
        
        let mut findings = Vec::new();
        
        match vsyscall.as_deref() {
            Some("y") => {
                findings.push(Finding {
                    check_id: self.metadata().id.clone(),
                    passed: true,
                    severity: Severity::Info,
                    message: "Vsyscall is disabled (CONFIG_LEGACY_VSYSCALL_NONE=y)".to_string(),
                    details: None,
                    evidence: vec![],
                    remediation: None,
                    related_cves: vec![],
                    compliance_refs: vec![],
                });
            }
            Some("m") => {
                findings.push(Finding {
                    check_id: self.metadata().id.clone(),
                    passed: true,
                    severity: Severity::Low,
                    message: "Vsyscall emulation is enabled (CONFIG_LEGACY_VSYSCALL_EMULATE=y)".to_string(),
                    details: None,
                    evidence: vec![],
                    remediation: None,
                    related_cves: vec![],
                    compliance_refs: vec![],
                });
            }
            _ => {
                findings.push(Finding {
                    check_id: self.metadata().id.clone(),
                    passed: false,
                    severity: Severity::Medium,
                    message: "Vsyscall mapping is enabled (native) - potential ASLR bypass".to_string(),
                    details: Some(serde_json::json!({ "config_value": vsyscall })),
                    evidence: vec![],
                    remediation: None,
                    related_cves: vec![],
                    compliance_refs: vec![],
                });
            }
        }
        
        Ok(findings)
    }
}

pub struct ModuleSigningCheck;
#[async_trait]
impl KernelCheck for ModuleSigningCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-MODULE-SIGNING".to_string(),
            name: "Module Signing".to_string(),
            description: "Verifies kernel module signing is enabled".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::High,
            references: vec![],
            tags: vec!["modules".to_string(), "signing".to_string(), "integrity".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let config = get_kernel_config(context)?;
        let enabled = config_enabled(&config, "CONFIG_MODULE_SIG");
        let force = config_enabled(&config, "CONFIG_MODULE_SIG_FORCE");
        let sha512 = config_enabled(&config, "CONFIG_MODULE_SIG_SHA512");
        let all = config_enabled(&config, "CONFIG_MODULE_SIG_ALL");
        
        let mut findings = Vec::new();
        
        if !enabled {
            findings.push(Finding {
                check_id: self.metadata().id.clone(),
                passed: false,
                severity: Severity::High,
                message: "Module signing is not enabled".to_string(),
                details: Some(serde_json::json!({
                    "force": force,
                    "sha512": sha512,
                    "all": all,
                })),
                evidence: vec![],
                remediation: None,
                related_cves: vec![],
                compliance_refs: vec![],
            });
        } else if !force {
            findings.push(Finding {
                check_id: self.metadata().id.clone(),
                passed: false,
                severity: Severity::Medium,
                message: "Module signing enabled but not enforced (CONFIG_MODULE_SIG_FORCE=n)".to_string(),
                details: Some(serde_json::json!({
                    "sha512": sha512,
                    "all": all,
                })),
                evidence: vec![],
                remediation: None,
                related_cves: vec![],
                compliance_refs: vec![],
            });
        } else {
            findings.push(Finding {
                check_id: self.metadata().id.clone(),
                passed: true,
                severity: Severity::Info,
                message: "Module signing is enabled and enforced".to_string(),
                details: Some(serde_json::json!({
                    "sha512": sha512,
                    "all": all,
                })),
                evidence: vec![],
                remediation: None,
                related_cves: vec![],
                compliance_refs: vec![],
            });
        }
        
        Ok(findings)
    }
}

pub struct ModuleSigEnforceCheck;
#[async_trait]
impl KernelCheck for ModuleSigEnforceCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-MODULE-SIG-ENFORCE".to_string(),
            name: "Module Signature Enforcement".to_string(),
            description: "Checks runtime module signature enforcement status".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::High,
            references: vec![],
            tags: vec!["modules".to_string(), "enforcement".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        // Check /sys/module for signatures
        if Path::new("/sys/module").exists() {
            let modules: Vec<_> = std::fs::read_dir("/sys/module")?
                .filter_map(|e| e.ok())
                .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
                .collect();
            
            let mut unsigned = 0;
            let mut total = 0;
            
            for module in modules {
                total += 1;
                let sig_path = module.path().join("sig");
                if !sig_path.exists() {
                    unsigned += 1;
                }
            }
            
            if unsigned > 0 {
                findings.push(Finding {
                    check_id: self.metadata().id.clone(),
                    passed: false,
                    severity: Severity::Medium,
                    message: format!("{} of {} loaded modules lack signatures", unsigned, total),
                    details: Some(serde_json::json!({ "unsigned": unsigned, "total": total })),
                    evidence: vec![],
                    remediation: None,
                    related_cves: vec![],
                    compliance_refs: vec![],
                });
            } else if total > 0 {
                findings.push(Finding {
                    check_id: self.metadata().id.clone(),
                    passed: true,
                    severity: Severity::Info,
                    message: format!("All {} loaded modules are signed", total),
                    details: Some(serde_json::json!({ "total": total })),
                    evidence: vec![],
                    remediation: None,
                    related_cves: vec![],
                    compliance_refs: vec![],
                });
            }
        }
        
        Ok(findings)
    }
}

pub struct StrictDevmemCheck;
#[async_trait]
impl KernelCheck for StrictDevmemCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-STRICT-DEVMEM".to_string(),
            name: "Strict Devmem".to_string(),
            description: "Verifies CONFIG_STRICT_DEVMEM is enabled to prevent physical memory access".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::High,
            references: vec![],
            tags: vec!["devmem".to_string(), "memory-access".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let config = get_kernel_config(context)?;
        let enabled = config_enabled(&config, "CONFIG_STRICT_DEVMEM");
        
        let mut findings = Vec::new();
        
        if !enabled {
            findings.push(Finding {
                check_id: self.metadata().id.clone(),
                passed: false,
                severity: Severity::High,
                message: "CONFIG_STRICT_DEVMEM is not enabled - /dev/mem allows unrestricted physical memory access".to_string(),
                details: None,
                evidence: vec![],
                remediation: None,
                related_cves: vec![],
                compliance_refs: vec![],
            });
        } else {
            findings.push(Finding {
                check_id: self.metadata().id.clone(),
                passed: true,
                severity: Severity::Info,
                message: "CONFIG_STRICT_DEVMEM is enabled".to_string(),
                details: None,
                evidence: vec![],
                remediation: None,
                related_cves: vec![],
                compliance_refs: vec![],
            });
        }
        
        Ok(findings)
    }
}

pub struct DebugRoCheck;
#[async_ttrait]
impl KernelCheck for DebugRoCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-DEBUG-RO".to_string(),
            name: "Debug Read-Only".to_string(),
            description: "Checks if kernel debug data structures are read-only".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["debug".to_string(), "read-only".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let config = get_kernel_config(context)?;
        let enabled = config_enabled(&config, "CONFIG_DEBUG_RODATA");
        let rodata = config_enabled(&config, "CONFIG_DEBUG_RODATA_TEST");
        let set_modules = config_enabled(&config, "CONFIG_DEBUG_SET_MODULE_RONX");
        
        let mut findings = Vec::new();
        
        if !enabled {
            findings.push(Finding {
                check_id: self.metadata().id.clone(),
                passed: false,
                severity: Severity::Medium,
                message: "CONFIG_DEBUG_RODATA is not enabled".to_string(),
                details: Some(serde_json::json!({
                    "test_enabled": rodata,
                    "module_ronx": set_modules,
                })),
                evidence: vec![],
                remediation: None,
                related_cves: vec![],
                compliance_refs: vec![],
            });
        } else {
            findings.push(Finding {
                check_id: self.metadata().id.clone(),
                passed: true,
                severity: Severity::Info,
                message: "CONFIG_DEBUG_RODATA is enabled".to_string(),
                details: Some(serde_json::json!({
                    "test_enabled": rodata,
                    "module_ronx": set_modules,
                })),
                evidence: vec![],
                remediation: None,
                related_cves: vec![],
                compliance_refs: vec![],
            });
        }
        
        Ok(findings)
    }
}

pub struct SetuidDumpableCheck;
#[async_trait]
impl KernelCheck for SetuidDumpableCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-SETUID-DUMPABLE".to_string(),
            name: "Setuid Dumpable".to_string(),
            description: "Verifies suid_dumpable is restricted (0 or 2)".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::High,
            references: vec![],
            tags: vec!["coredump".to_string(), "setuid".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let dumpable = std::fs::read_to_string("/proc/sys/fs/suid_dumpable")
            .unwrap_or_default()
            .trim()
            .to_string();
        
        let value = dumpable.parse::<i32>().unwrap_or(-1);
        
        let passed = matches!(value, 0 | 2);
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("fs.suid_dumpable = {} ({})", value, 
                match value {
                    0 => "disabled",
                    1 => "enabled (all)",
                    2 => "enabled (safe)",
                    _ => "unknown",
                }),
            details: Some(serde_json::json!({ "value": value })),
            evidence: vec![Evidence {
                source: EvidenceSource::Procfs,
                data: serde_json::json!({ "suid_dumpable": value }),
                description: "Core dump settings".to_string(),
            }],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct UnprivilegedBpfCheck;
#[async_trait]
impl KernelCheck for UnprivilegedBpfCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-UNPRIV-BPF".to_string(),
            name: "Unprivileged BPF".to_string(),
            description: "Checks if unprivileged BPF is disabled (should be 0)".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::High,
            references: vec![],
            tags: vec!["bpf".to_string(), "unprivileged".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let config = get_kernel_config(context)?;
        let enabled = config_enabled(&config, "CONFIG_BPF_UNPRIV_DEFAULT_OFF");
        
        let runtime = std::fs::read_to_string("/proc/sys/kernel/unprivileged_bpf_disabled")
            .unwrap_or_default()
            .trim()
            .parse::<i32>()
            .unwrap_or(0);
        
        let passed = runtime == 1 || enabled;
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Unprivileged BPF disabled: {} (config: {})", 
                runtime == 1, enabled),
            details: Some(serde_json::json!({
                "runtime_disabled": runtime == 1,
                "config_default_off": enabled,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct UnprivilegedUserNsCheck;
#[async_trait]
impl KernelCheck for UnprivilegedUserNsCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-UNPRIV-USERNS".to_string(),
            name: "Unprivileged User Namespaces".to_string(),
            description: "Checks if unprivileged user namespaces are restricted".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["userns".to_string(), "namespaces".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let max_user_ns = std::fs::read_to_string("/proc/sys/user/max_user_namespaces")
            .unwrap_or_default()
            .trim()
            .parse::<i64>()
            .unwrap_or(-1);
        
        let unpriv_userns = std::fs::read_to_string("/proc/sys/kernel/unprivileged_userns_clone")
            .unwrap_or_default()
            .trim()
            .parse::<i32>()
            .unwrap_or(-1);
        
        let passed = max_user_ns == 0 || unpriv_userns == 0;
        let severity = if passed { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("User namespaces: max={}, unpriv_clone={}", max_user_ns, unpriv_userns),
            details: Some(serde_json::json!({
                "max_user_namespaces": max_user_ns,
                "unprivileged_userns_clone": unpriv_userns,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct PerfEventParanoidCheck;
#[async_trait]
impl KernelCheck for PerfEventParanoidCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-PERF-PARANOID".to_string(),
            name: "Perf Event Paranoid".to_string(),
            description: "Verifies perf_event_paranoid is set to 2 or higher".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["perf".to_string(), "profiling".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let paranoid = std::fs::read_to_string("/proc/sys/kernel/perf_event_paranoid")
            .unwrap_or_default()
            .trim()
            .parse::<i32>()
            .unwrap_or(-1);
        
        let passed = paranoid >= 2;
        let severity = if passed { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("kernel.perf_event_paranoid = {} (recommended: >=2)", paranoid),
            details: Some(serde_json::json!({ "value": paranoid })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct KptrRestrictCheck;
#[async_trait]
impl KernelCheck for KptrRestrictCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-KPTR-RESTRICT".to_string(),
            name: "Kptr Restrict".to_string(),
            description: "Verifies kptr_restrict is set to 2 (hide kernel pointers from all users)".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["kptr".to_string(), "information-leak".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let restrict = std::fs::read_to_string("/proc/sys/kernel/kptr_restrict")
            .unwrap_or_default()
            .trim()
            .parse::<i32>()
            .unwrap_or(-1);
        
        let passed = restrict == 2;
        let severity = if passed { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("kernel.kptr_restrict = {} (recommended: 2)", restrict),
            details: Some(serde_json::json!({ "value": restrict })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct DmesgRestrictCheck;
#[async_trait]
impl KernelCheck for DmesgRestrictCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-DMESG-RESTRICT".to_string(),
            name: "Dmesg Restrict".to_string(),
            description: "Verifies dmesg_restrict is enabled to prevent kernel log leaks".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::Low,
            references: vec![],
            tags: vec!["dmesg".to_string(), "logs".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let restrict = std::fs::read_to_string("/proc/sys/kernel/dmesg_restrict")
            .unwrap_or_default()
            .trim()
            .parse::<i32>()
            .unwrap_or(-1);
        
        let passed = restrict == 1;
        let severity = if passed { Severity::Info } else { Severity::Low };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("kernel.dmesg_restrict = {} (recommended: 1)", restrict),
            details: Some(serde_json::json!({ "value": restrict })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct SysctlChecks;
#[async_trait]
impl KernelCheck for SysctlChecks {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-SYSCTL-HARDENING".to_string(),
            name: "Sysctl Hardening Parameters".to_string(),
            description: "Checks various kernel sysctl hardening parameters".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["sysctl".to_string(), "hardening".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        
        let checks = vec![
            ("kernel.yama.ptrace_scope", 1, "Yama ptrace scope"),
            ("kernel.kexec_load_disabled", 1, "Kexec load disabled"),
            ("kernel.sysrq", 0, "SysRq disabled"),
            ("kernel.unprivileged_bpf_disabled", 1, "Unprivileged BPF disabled"),
            ("vm.mmap_min_addr", 65536, "Mmap min addr"),
            ("fs.protected_hardlinks", 1, "Protected hardlinks"),
            ("fs.protected_symlinks", 1, "Protected symlinks"),
            ("fs.protected_fifos", 2, "Protected FIFOs"),
            ("fs.protected_regular", 2, "Protected regular files"),
            ("net.core.bpf_jit_harden", 1, "BPF JIT hardening"),
            ("net.ipv4.tcp_syncookies", 1, "TCP SYN cookies"),
            ("net.ipv4.conf.all.rp_filter", 1, "Reverse path filtering"),
            ("net.ipv4.conf.all.accept_redirects", 0, "Accept redirects"),
            ("net.ipv4.conf.all.send_redirects", 0, "Send redirects"),
            ("net.ipv4.icmp_echo_ignore_broadcasts", 1, "Ignore broadcast ICMP"),
            ("net.ipv4.icmp_ignore_bogus_error_responses", 1, "Ignore bogus ICMP"),
            ("net.ipv4.conf.all.log_martians", 1, "Log martians"),
        ];
        
        for (path, expected, desc) in checks {
            let value = std::fs::read_to_string(format!("/proc/sys/{}", path.replace('.', "/")))
                .unwrap_or_default()
                .trim()
                .to_string();
            
            let passed = value == expected.to_string();
            let severity = if passed { Severity::Info } else { Severity::Medium };
            
            findings.push(Finding {
                check_id: format!("{}-{}", self.metadata().id, path.replace('.', "-")),
                passed,
                severity,
                message: format!("{} = {} (expected: {})", desc, value, expected),
                details: Some(serde_json::json!({ "path": path, "value": value, "expected": expected })),
                evidence: vec![],
                remediation: None,
                related_cves: vec![],
                compliance_refs: vec![],
            });
        }
        
        Ok(findings)
    }
}

pub struct SlabMergeCheck;
#[async_trait]
impl KernelCheck for SlabMergeCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-SLAB-MERGE".to_string(),
            name: "SLAB Merge".to_string(),
            description: "Verifies SLAB merging is disabled (slab_nomerge)".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["slab".to_string(), "heap".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let config = get_kernel_config(context)?;
        let enabled = config_enabled(&config, "CONFIG_SLAB_MERGE_DEFAULT");
        
        let mut findings = Vec::new();
        
        // Check boot parameter
        let cmdline = std::fs::read_to_string("/proc/cmdline").unwrap_or_default();
        let nomerge = cmdline.contains("slab_nomerge");
        
        let passed = !enabled || nomerge;
        let severity = if passed { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("SLAB merge default: {} (boot param slab_nomerge: {})", enabled, nomerge),
            details: Some(serde_json::json!({
                "config_merge_default": enabled,
                "boot_nomerge": nomerge,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct PageAllocShuffleCheck;
#[async_trait]
impl KernelCheck for PageAllocShuffleCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-PAGEALLOC-SHUFFLE".to_string(),
            name: "Page Alloc Shuffle".to_string(),
            description: "Verifies page allocator randomization is enabled".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["pagealloc".to_string(), "randomization".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let config = get_kernel_config(context)?;
        let enabled = config_enabled(&config, "CONFIG_PAGE_ALLOC_SHUFFLE");
        
        let mut findings = Vec::new();
        
        let passed = enabled;
        let severity = if passed { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("CONFIG_PAGE_ALLOC_SHUFFLE = {}", if enabled { "y" } else { "n" }),
            details: None,
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct RandomizeKstackOffsetCheck;
#[async_trait]
impl KernelCheck for RandomizeKstackOffsetCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-RANDOMIZE-KSTACK".to_string(),
            name: "Randomize Kernel Stack Offset".to_string(),
            description: "Verifies kernel stack offset randomization is enabled".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["kstack".to_string(), "randomization".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let config = get_kernel_config(context)?;
        let enabled = config_enabled(&config, "CONFIG_RANDOMIZE_KSTACK_OFFSET");
        
        let mut findings = Vec::new();
        
        let passed = enabled;
        let severity = if passed { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("CONFIG_RANDOMIZE_KSTACK_OFFSET = {}", if enabled { "y" } else { "n" }),
            details: None,
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct InitOnAllocCheck;
#[async_trait]
impl KernelCheck for InitOnAllocCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-INIT-ON-ALLOC".to_string(),
            name: "Init On Alloc".to_string(),
            description: "Verifies memory initialization on allocation is enabled".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["init-on-alloc".to_string(), "memory-init".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let config = get_kernel_config(context)?;
        let enabled = config_enabled(&config, "CONFIG_INIT_ON_ALLOC_DEFAULT_ON");
        
        let mut findings = Vec::new();
        
        let cmdline = std::fs::read_to_string("/proc/cmdline").unwrap_or_default();
        let boot_on = cmdline.contains("init_on_alloc=1");
        let boot_off = cmdline.contains("init_on_alloc=0");
        
        let passed = enabled || boot_on;
        let severity = if passed { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Init on alloc: config={}, boot_on={}, boot_off={}", enabled, boot_on, boot_off),
            details: Some(serde_json::json!({
                "config_default_on": enabled,
                "boot_on": boot_on,
                "boot_off": boot_off,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct InitOnFreeCheck;
#[async_trait]
impl KernelCheck for InitOnFreeCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-INIT-ON-FREE".to_string(),
            name: "Init On Free".to_string(),
            description: "Verifies memory initialization on free is enabled".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["init-on-free".to_string(), "memory-init".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let config = get_kernel_config(context)?;
        let enabled = config_enabled(&config, "CONFIG_INIT_ON_FREE_DEFAULT_ON");
        
        let mut findings = Vec::new();
        
        let cmdline = std::fs::read_to_string("/proc/cmdline").unwrap_or_default();
        let boot_on = cmdline.contains("init_on_free=1");
        let boot_off = cmdline.contains("init_on_free=0");
        
        let passed = enabled || boot_on;
        let severity = if passed { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Init on free: config={}, boot_on={}, boot_off={}", enabled, boot_on, boot_off),
            details: Some(serde_json::json!({
                "config_default_on": enabled,
                "boot_on": boot_on,
                "boot_off": boot_off,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct ZeroCallUsedRegsCheck;
#[async_trait]
impl KernelCheck for ZeroCallUsedRegsCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-ZERO-CALL-USED-REGS".to_string(),
            name: "Zero Call Used Registers".to_string(),
            description: "Verifies register zeroing on function return is enabled".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["registers".to_string(), "zeroing".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let config = get_kernel_config(context)?;
        let enabled = config_enabled(&config, "CONFIG_ZERO_CALL_USED_REGS");
        
        let mut findings = Vec::new();
        
        let passed = enabled;
        let severity = if passed { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("CONFIG_ZERO_CALL_USED_REGS = {}", if enabled { "y" } else { "n" }),
            details: None,
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct StructleakCheck;
#[async_trait]
impl KernelCheck for StructleakCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-STRUCTLEAK".to_string(),
            name: "Structleak Protection".to_string(),
            description: "Verifies structleak protection is enabled".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["structleak".to_string(), "information-leak".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let config = get_kernel_config(context)?;
        let enabled = config_enabled(&config, "CONFIG_STRUCTLEAK");
        let byref = config_enabled(&config, "CONFIG_STRUCTLEAK_BYREF");
        let user = config_enabled(&config, "CONFIG_STRUCTLEAK_USER");
        
        let mut findings = Vec::new();
        
        let passed = enabled;
        let severity = if passed { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Structleak: enabled={}, byref={}, user={}", enabled, byref, user),
            details: Some(serde_json::json!({
                "enabled": enabled,
                "byref": byref,
                "user": user,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct RefcountCheck;
#[async_trait]
impl KernelCheck for RefcountCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-REFCOUNT".to_string(),
            name: "Refcount Hardening".to_string(),
            description: "Verifies refcount overflow protection is enabled".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::High,
            references: vec![],
            tags: vec!["refcount".to_string(), "overflow".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let config = get_kernel_config(context)?;
        let enabled = config_enabled(&config, "CONFIG_REFCOUNT_FULL");
        
        let mut findings = Vec::new();
        
        let passed = enabled;
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("CONFIG_REFCOUNT_FULL = {}", if enabled { "y" } else { "n" }),
            details: None,
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct DebugListCheck;
#[async_trait]
impl KernelCheck for DebugListCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-DEBUG-LIST".to_string(),
            name: "Debug List".to_string(),
            description: "Verifies linked list debugging is enabled".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::Low,
            references: vec![],
            tags: vec!["debug".to_string(), "list".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let config = get_kernel_config(context)?;
        let enabled = config_enabled(&config, "CONFIG_DEBUG_LIST");
        
        let mut findings = Vec::new();
        
        let passed = enabled;
        let severity = if passed { Severity::Info } else { Severity::Low };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("CONFIG_DEBUG_LIST = {}", if enabled { "y" } else { "n" }),
            details: None,
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct DebugSgCheck;
#[async_trait]
impl KernelCheck for DebugSgCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-DEBUG-SG".to_string(),
            name: "Debug Scatter-Gather".to_string(),
            description: "Verifies scatter-gather table debugging is enabled".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::Low,
            references: vec![],
            tags: vec!["debug".to_string(), "sg".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let config = get_kernel_config(context)?;
        let enabled = config_enabled(&config, "CONFIG_DEBUG_SG");
        
        let mut findings = Vec::new();
        
        let passed = enabled;
        let severity = if passed { Severity::Info } else { Severity::Low };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("CONFIG_DEBUG_SG = {}", if enabled { "y" } else { "n" }),
            details: None,
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct DebugCredsCheck;
#[async_trait]
impl KernelCheck for DebugCredsCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-DEBUG-CREDS".to_string(),
            name: "Debug Credentials".to_string(),
            description: "Verifies credential debugging is enabled".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::Low,
            references: vec![],
            tags: vec!["debug".to_string(), "credentials".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let config = get_kernel_config(context)?;
        let enabled = config_enabled(&config, "CONFIG_DEBUG_CREDENTIALS");
        
        let mut findings = Vec::new();
        
        let passed = enabled;
        let severity = if passed { Severity::Info } else { Severity::Low };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("CONFIG_DEBUG_CREDENTIALS = {}", if enabled { "y" } else { "n" }),
            details: None,
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct DebugNotifiersCheck;
#[async_trait]
impl KernelCheck for DebugNotifiersCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-DEBUG-NOTIFIERS".to_string(),
            name: "Debug Notifiers".to_string(),
            description: "Verifies notifier call chain debugging is enabled".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::Low,
            references: vec![],
            tags: vec!["debug".to_string(), "notifiers".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let config = get_kernel_config(context)?;
        let enabled = config_enabled(&config, "CONFIG_DEBUG_NOTIFIERS");
        
        let mut findings = Vec::new();
        
        let passed = enabled;
        let severity = if passed { Severity::Info } else { Severity::Low };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("CONFIG_DEBUG_NOTIFIERS = {}", if enabled { "y" } else { "n" }),
            details: None,
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct HardenedUsercopyPgszCheck;
#[async_trait]
impl KernelCheck for HardenedUsercopyPgszCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-HARDENED-USERCOPY-PGSZ".to_string(),
            name: "Hardened Usercopy Page Size".to_string(),
            description: "Verifies hardened usercopy page span checking is enabled".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["usercopy".to_string(), "pagespan".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let config = get_kernel_config(context)?;
        let enabled = config_enabled(&config, "CONFIG_HARDENED_USERCOPY_PAGESPAN");
        
        let mut findings = Vec::new();
        
        let passed = enabled;
        let severity = if passed { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("CONFIG_HARDENED_USERCOPY_PAGESPAN = {}", if enabled { "y" } else { "n" }),
            details: None,
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct FortifySourceCheck;
#[async_trait]
impl KernelCheck for FortifySourceCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-FORTIFY-SOURCE".to_string(),
            name: "Fortify Source".to_string(),
            description: "Verifies FORTIFY_SOURCE is enabled for kernel".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["fortify".to_string(), "buffer-overflow".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let config = get_kernel_config(context)?;
        let enabled = config_enabled(&config, "CONFIG_FORTIFY_SOURCE");
        
        let mut findings = Vec::new();
        
        let passed = enabled;
        let severity = if passed { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("CONFIG_FORTIFY_SOURCE = {}", if enabled { "y" } else { "n" }),
            details: None,
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct StackProtectorCheck;
#[async_trait]
impl KernelCheck for StackProtectorCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-STACK-PROTECTOR".to_string(),
            name: "Stack Protector".to_string(),
            description: "Verifies stack protector is enabled".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::High,
            references: vec![],
            tags: vec!["stack-protector".to_string(), "canary".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let config = get_kernel_config(context)?;
        let enabled = config_enabled(&config, "CONFIG_STACKPROTECTOR");
        let strong = config_enabled(&config, "CONFIG_STACKPROTECTOR_STRONG");
        let auto = config_enabled(&config, "CONFIG_STACKPROTECTOR_AUTO");
        
        let mut findings = Vec::new();
        
        let passed = enabled;
        let severity = if passed { 
            if strong { Severity::Info } else { Severity::Medium }
        } else { 
            Severity::High 
        };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Stack protector: enabled={}, strong={}, auto={}", enabled, strong, auto),
            details: Some(serde_json::json!({
                "enabled": enabled,
                "strong": strong,
                "auto": auto,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct StackProtectorStrongCheck;
#[async_trait]
impl KernelCheck for StackProtectorStrongCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-STACK-PROTECTOR-STRONG".to_string(),
            name: "Stack Protector Strong".to_string(),
            description: "Verifies strong stack protector is enabled".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::High,
            references: vec![],
            tags: vec!["stack-protector".to_string(), "strong".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let config = get_kernel_config(context)?;
        let strong = config_enabled(&config, "CONFIG_STACKPROTECTOR_STRONG");
        
        let mut findings = Vec::new();
        
        let passed = strong;
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("CONFIG_STACKPROTECTOR_STRONG = {}", if strong { "y" } else { "n" }),
            details: None,
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct StackClashProtectionCheck;
#[async_trait]
impl KernelCheck for StackClashProtectionCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-STACK-CLASH".to_string(),
            name: "Stack Clash Protection".to_string(),
            description: "Verifies stack clash protection is enabled".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["stack-clash".to_string(), "guard-page".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let config = get_kernel_config(context)?;
        let enabled = config_enabled(&config, "CONFIG_STACK_CLASH_PROTECTION");
        
        let mut findings = Vec::new();
        
        let passed = enabled;
        let severity = if passed { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("CONFIG_STACK_CLASH_PROTECTION = {}", if enabled { "y" } else { "n" }),
            details: None,
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct CfiCheck;
#[async_trait]
impl KernelCheck for CfiCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-CFI".to_string(),
            name: "Control Flow Integrity".to_string(),
            description: "Verifies CFI (Control Flow Integrity) is enabled".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::High,
            references: vec![],
            tags: vec!["cfi".to_string(), "control-flow".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let config = get_kernel_config(context)?;
        let enabled = config_enabled(&config, "CONFIG_CFI_CLANG");
        let perf = config_enabled(&config, "CONFIG_CFI_PERMISSIVE");
        
        let mut findings = Vec::new();
        
        let passed = enabled;
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("CFI: enabled={}, permissive={}", enabled, perf),
            details: Some(serde_json::json!({
                "enabled": enabled,
                "permissive": perf,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct ShadowCallStackCheck;
#[async_trait]
impl KernelCheck for ShadowCallStackCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-SHADOW-CALL-STACK".to_string(),
            name: "Shadow Call Stack".to_string(),
            description: "Verifies Shadow Call Stack is enabled".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::High,
            references: vec![],
            tags: vec!["shadow-call-stack".to_string(), "return-address".to_string()],
            platform_specific: vec!["linux".to_string(), "aarch64".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let config = get_kernel_config(context)?;
        let enabled = config_enabled(&config, "CONFIG_SHADOW_CALL_STACK");
        
        let mut findings = Vec::new();
        
        let passed = enabled;
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("CONFIG_SHADOW_CALL_STACK = {}", if enabled { "y" } else { "n" }),
            details: None,
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct KcfiCheck;
#[async_trait]
impl KernelCheck for KcfiCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-KCFI".to_string(),
            name: "Kernel Control Flow Integrity (kCFI)".to_string(),
            description: "Verifies kCFI is enabled for indirect call validation".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::High,
            references: vec![],
            tags: vec!["kcfi".to_string(), "indirect-call".to_string()],
            platform_specific: vec!["linux".to_string(), "x86_64".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let config = get_kernel_config(context)?;
        let enabled = config_enabled(&config, "CONFIG_KCFI");
        
        let mut findings = Vec::new();
        
        let passed = enabled;
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("CONFIG_KCFI = {}", if enabled { "y" } else { "n" }),
            details: None,
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct RetpolineCheck;
#[async_trait]
impl KernelCheck for RetpolineCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "KERNEL-RETPOLINE".to_string(),
            name: "Retpoline".to_string(),
            description: "Verifies retpoline is enabled for Spectre v2 mitigation".to_string(),
            category: AuditCategory::Kernel,
            severity: Severity::High,
            references: vec![],
            tags: vec!["retpoline".to_string(), "spectre-v2".to_string()],
            platform_specific: vec!["linux".to_string(), "x86_64".to_string()],
            requires_root: false,
            cve_ids: vec!["CVE-2017-5715".to_string()],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let config = get_kernel_config(context)?;
        let enabled = config_enabled(&config, "CONFIG_RETPOLINE");
        
        // Check runtime
        let vuln_path = "/sys/devices/system/cpu/vulnerabilities/spectre_v2";
        let runtime = std::fs::read_to_string(vuln_path)
            .unwrap_or_default()
            .trim()
            .to_string();
        
        let mut findings = Vec::new();
        
        let passed = enabled && (runtime.contains("Retpolines") || runtime.contains("Mitigation"));
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Retpoline: config={}, runtime={}", enabled, runtime),
            details: Some(serde_json::json!({
                "config_enabled": enabled,
                "runtime_status": runtime,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec!["CVE-2017-5715".to_string()],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

// Spectre/Meltdown checks
macro_rules! cpu_vuln_check {
    ($name:ident, $id:expr, $vuln_file:expr, $cve:expr, $desc:expr) => {
        pub struct $name;
        #[async_trait]
        impl KernelCheck for $name {
            fn metadata(&self) -> CheckMetadata {
                CheckMetadata {
                    id: $id.to_string(),
                    name: $name.to_string(),
                    description: $desc.to_string(),
                    category: AuditCategory::Kernel,
                    severity: Severity::High,
                    references: vec![],
                    tags: vec!["cpu".to_string(), "vulnerability".to_string()],
                    platform_specific: vec!["linux".to_string()],
                    requires_root: false,
                    cve_ids: vec![$cve.to_string()],
                }
            }
            async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
                let mut findings = Vec::new();
                let vuln_path = format!("/sys/devices/system/cpu/vulnerabilities/{}", $vuln_file);
                if Path::new(&vuln_path).exists() {
                    let status = std::fs::read_to_string(&vuln_path)
                        .unwrap_or_default()
                        .trim()
                        .to_string();
                    let passed = status.contains("Mitigation") || status.contains("Not affected");
                    let severity = if passed { Severity::Info } else { Severity::High };
                    findings.push(Finding {
                        check_id: self.metadata().id.clone(),
                        passed,
                        severity,
                        message: format!("{}: {}", $vuln_file, status),
                        details: Some(serde_json::json!({ "status": status })),
                        evidence: vec![Evidence {
                            source: EvidenceSource::Sysfs,
                            data: serde_json::json!({ "vulnerability": $vuln_file, "status": status }),
                            description: "CPU vulnerability status".to_string(),
                        }],
                        remediation: None,
                        related_cves: vec![$cve.to_string()],
                        compliance_refs: vec![],
                    });
                }
                Ok(findings)
            }
        }
    };
}

cpu_vuln_check!(SpectreV1Check, "KERNEL-SPECTRE-V1", "spectre_v1", "CVE-2017-5753", "Spectre v1 (Bounds Check Bypass)");
cpu_vuln_check!(SpectreV2Check, "KERNEL-SPECTRE-V2", "spectre_v2", "CVE-2017-5715", "Spectre v2 (Branch Target Injection)");
cpu_vuln_check!(MeltdownCheck, "KERNEL-MELTDOWN", "meltdown", "CVE-2017-5754", "Meltdown (Rogue Data Cache Load)");
cpu_vuln_check!(L1tfCheck, "KERNEL-L1TF", "l1tf", "CVE-2018-3646", "L1 Terminal Fault (Foreshadow)");
cpu_vuln_check!(MdsCheck, "KERNEL-MDS", "mds", "CVE-2018-12130", "Microarchitectural Data Sampling");
cpu_vuln_check!(TaaCheck, "KERNEL-TAA", "taa", "CVE-2019-11135", "TSX Asynchronous Abort");
cpu_vuln_check!(ItlbMultihitCheck, "KERNEL-ITLB-MULTIHIT", "itlb_multihit", "CVE-2018-12207", "ITLB Multihit");
cpu_vuln_check!(SrbdsCheck, "KERNEL-SRBDS", "srbds", "CVE-2020-0543", "Special Register Buffer Data Sampling");
cpu_vuln_check!(MmioStaleDataCheck, "KERNEL-MMIO-STALE-DATA", "mmio_stale_data", "CVE-2022-21123", "MMIO Stale Data");
cpu_vuln_check!(RegFileDataSamplingCheck, "KERNEL-REG-FILE-DATA-SAMPLING", "reg_file_data_sampling", "CVE-2023-20593", "Register File Data Sampling");
cpu_vuln_check!(GdsCheck, "KERNEL-GDS", "gds", "CVE-2023-28746", "Gather Data Sampling");