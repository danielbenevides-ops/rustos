use crate::common::types::*;
use crate::common::utils::*;
use crate::common::error::*;
use anyhow::Result;
use std::path::Path;

/// Register all kernel hardening checks
pub fn register_checks(checks: &mut Vec<Check>) {
    checks.extend(vec![
        Check {
            id: "KH-001".to_string(),
            name: "CONFIG_HARDENED_USERCOPY".to_string(),
            category: CheckCategory::KernelHardening,
            severity: Severity::High,
            description: "Validates that CONFIG_HARDENED_USERCOPY is enabled to prevent kernel memory exposure via usercopy operations".to_string(),
            references: vec![
                Reference {
                    title: "Kernel Hardened Usercopy Documentation".to_string(),
                    url: "https://www.kernel.org/doc/html/latest/admin-guide/hardened-usercopy.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.1.1".to_string(),
                    title: "Ensure hardened usercopy is enabled".to_string(),
                },
            ],
            run: check_hardened_usercopy,
        },
        Check {
            id: "KH-002".to_string(),
            name: "KPTI (Kernel Page Table Isolation)".to_string(),
            category: CheckCategory::KernelHardening,
            severity: Severity::Critical,
            description: "Verifies Kernel Page Table Isolation is enabled to mitigate Meltdown/Spectre vulnerabilities".to_string(),
            references: vec![
                Reference {
                    title: "KPTI Documentation".to_string(),
                    url: "https://www.kernel.org/doc/html/latest/admin-guide/kpti.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.1.2".to_string(),
                    title: "Ensure KPTI is enabled".to_string(),
                },
            ],
            run: check_kpti,
        },
        Check {
            id: "KH-003".to_string(),
            name: "Kernel Lockdown Mode".to_string(),
            category: CheckCategory::KernelHardening,
            severity: Severity::High,
            description: "Checks if kernel lockdown mode is enabled to prevent root from modifying kernel code".to_string(),
            references: vec![
                Reference {
                    title: "Kernel Lockdown Documentation".to_string(),
                    url: "https://www.kernel.org/doc/html/latest/admin-guide/Lockdown.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.1.3".to_string(),
                    title: "Ensure kernel lockdown is enabled".to_string(),
                },
            ],
            run: check_kernel_lockdown,
        },
        Check {
            id: "KH-004".to_string(),
            name: "CONFIG_DEBUG_RODATA".to_string(),
            category: CheckCategory::KernelHardening,
            severity: Severity::Medium,
            description: "Verifies read-only data sections are marked read-only in kernel memory".to_string(),
            references: vec![
                Reference {
                    title: "CONFIG_DEBUG_RODATA Documentation".to_string(),
                    url: "https://cateee.net/lkddb/web-lkddb/DEBUG_RODATA.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![],
            run: check_debug_rodata,
        },
        Check {
            id: "KH-005".to_string(),
            name: "CONFIG_DEBUG_SET_MODULE_RONX".to_string(),
            category: CheckCategory::KernelHardening,
            severity: Severity::Medium,
            description: "Ensures module text and read-only data are read-only, and module data is non-executable".to_string(),
            references: vec![
                Reference {
                    title: "CONFIG_DEBUG_SET_MODULE_RONX Documentation".to_string(),
                    url: "https://cateee.net/lkddb/web-lkddb/DEBUG_SET_MODULE_RONX.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![],
            run: check_debug_set_module_ronx,
        },
        Check {
            id: "KH-006".to_string(),
            name: "CONFIG_STRICT_DEVMEM".to_string(),
            category: CheckCategory::KernelHardening,
            severity: Severity::High,
            description: "Prevents userspace programs from accessing physical memory via /dev/mem".to_string(),
            references: vec![
                Reference {
                    title: "CONFIG_STRICT_DEVMEM Documentation".to_string(),
                    url: "https://cateee.net/lkddb/web-lkddb/STRICT_DEVMEM.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.1.4".to_string(),
                    title: "Ensure strict devmem is enabled".to_string(),
                },
            ],
            run: check_strict_devmem,
        },
        Check {
            id: "KH-007".to_string(),
            name: "CONFIG_SECURITY_DMESG_RESTRICT".to_string(),
            category: CheckCategory::KernelHardening,
            severity: Severity::Medium,
            description: "Restricts dmesg access to prevent kernel address leaks".to_string(),
            references: vec![
                Reference {
                    title: "CONFIG_SECURITY_DMESG_RESTRICT Documentation".to_string(),
                    url: "https://cateee.net/lkddb/web-lkddb/SECURITY_DMESG_RESTRICT.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.1.5".to_string(),
                    title: "Ensure dmesg restrict is enabled".to_string(),
                },
            ],
            run: check_dmesg_restrict,
        },
        Check {
            id: "KH-008".to_string(),
            name: "CONFIG_HARDENED_USERCOPY_FALLBACK".to_string(),
            category: CheckCategory::KernelHardening,
            severity: Severity::Medium,
            description: "Enables fallback for hardened usercopy when CONFIG_HARDENED_USERCOPY is not available".to_string(),
            references: vec![],
            compliance_refs: vec![],
            run: check_hardened_usercopy_fallback,
        },
        Check {
            id: "KH-009".to_string(),
            name: "CONFIG_FORTIFY_SOURCE".to_string(),
            category: CheckCategory::KernelHardening,
            severity: Severity::High,
            description: "Enables compile-time and runtime buffer overflow checks in kernel".to_string(),
            references: vec![
                Reference {
                    title: "FORTIFY_SOURCE Documentation".to_string(),
                    url: "https://gcc.gnu.org/onlinedocs/gcc/Instrumentation-Options.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![],
            run: check_fortify_source,
        },
        Check {
            id: "KH-010".to_string(),
            name: "CONFIG_STACKPROTECTOR_STRONG".to_string(),
            category: CheckCategory::KernelHardening,
            severity: Severity::High,
            description: "Enables strong stack protector for kernel to prevent stack smashing".to_string(),
            references: vec![
                Reference {
                    title: "CONFIG_STACKPROTECTOR_STRONG Documentation".to_string(),
                    url: "https://cateee.net/lkddb/web-lkddb/STACKPROTECTOR_STRONG.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.1.6".to_string(),
                    title: "Ensure stack protector strong is enabled".to_string(),
                },
            ],
            run: check_stackprotector_strong,
        },
        Check {
            id: "KH-011".to_string(),
            name: "CONFIG_REFCOUNT_FULL".to_string(),
            category: CheckCategory::KernelHardening,
            severity: Severity::High,
            description: "Enables full refcount saturation protection to prevent use-after-free".to_string(),
            references: vec![
                Reference {
                    title: "CONFIG_REFCOUNT_FULL Documentation".to_string(),
                    url: "https://cateee.net/lkddb/web-lkddb/REFCOUNT_FULL.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![],
            run: check_refcount_full,
        },
        Check {
            id: "KH-012".to_string(),
            name: "CONFIG_DEBUG_CREDENTIALS".to_string(),
            category: CheckCategory::KernelHardening,
            severity: Severity::Medium,
            description: "Enables credential debugging to detect credential misuse".to_string(),
            references: vec![
                Reference {
                    title: "CONFIG_DEBUG_CREDENTIALS Documentation".to_string(),
                    url: "https://cateee.net/lkddb/web-lkddb/DEBUG_CREDENTIALS.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![],
            run: check_debug_credentials,
        },
        Check {
            id: "KH-013".to_string(),
            name: "CONFIG_SECURITY_SELINUX".to_string(),
            category: CheckCategory::KernelHardening,
            severity: Severity::High,
            description: "Verifies SELinux is enabled in kernel configuration".to_string(),
            references: vec![
                Reference {
                    title: "SELinux Documentation".to_string(),
                    url: "https://www.kernel.org/doc/html/latest/admin-guide/LSM/SELinux.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.1.7".to_string(),
                    title: "Ensure SELinux is enabled".to_string(),
                },
            ],
            run: check_selinux_enabled,
        },
        Check {
            id: "KH-014".to_string(),
            name: "CONFIG_SECURITY_APPARMOR".to_string(),
            category: CheckCategory::KernelHardening,
            severity: Severity::High,
            description: "Verifies AppArmor is enabled in kernel configuration".to_string(),
            references: vec![
                Reference {
                    title: "AppArmor Documentation".to_string(),
                    url: "https://www.kernel.org/doc/html/latest/admin-guide/LSM/AppArmor.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.1.8".to_string(),
                    title: "Ensure AppArmor is enabled".to_string(),
                },
            ],
            run: check_apparmor_enabled,
        },
        Check {
            id: "KH-015".to_string(),
            name: "CONFIG_SECURITY_LANDLOCK".to_string(),
            category: CheckCategory::KernelHardening,
            severity: Severity::Medium,
            description: "Verifies Landlock LSM is enabled for unprivileged sandboxing".to_string(),
            references: vec![
                Reference {
                    title: "Landlock Documentation".to_string(),
                    url: "https://www.kernel.org/doc/html/latest/security/landlock.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![],
            run: check_landlock_enabled,
        },
        Check {
            id: "KH-016".to_string(),
            name: "CONFIG_SECCOMP".to_string(),
            category: CheckCategory::KernelHardening,
            severity: Severity::High,
            description: "Verifies seccomp syscall filtering is enabled".to_string(),
            references: vec![
                Reference {
                    title: "Seccomp Documentation".to_string(),
                    url: "https://www.kernel.org/doc/html/latest/userspace-api/seccomp_filter.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.1.9".to_string(),
                    title: "Ensure seccomp is enabled".to_string(),
                },
            ],
            run: check_seccomp_enabled,
        },
        Check {
            id: "KH-017".to_string(),
            name: "CONFIG_STATIC_USERMODEHELPER".to_string(),
            category: CheckCategory::KernelHardening,
            severity: Severity::Medium,
            description: "Enforces static usermode helper to prevent arbitrary binary execution".to_string(),
            references: vec![
                Reference {
                    title: "CONFIG_STATIC_USERMODEHELPER Documentation".to_string(),
                    url: "https://cateee.net/lkddb/web-lkddb/STATIC_USERMODEHELPER.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![],
            run: check_static_usermodehelper,
        },
        Check {
            id: "KH-018".to_string(),
            name: "CONFIG_MODULE_SIG".to_string(),
            category: CheckCategory::KernelHardening,
            severity: Severity::High,
            description: "Enables module signature verification to prevent unsigned module loading".to_string(),
            references: vec![
                Reference {
                    title: "Module Signing Documentation".to_string(),
                    url: "https://www.kernel.org/doc/html/latest/admin-guide/module-signing.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.1.10".to_string(),
                    title: "Ensure module signature verification is enabled".to_string(),
                },
            ],
            run: check_module_sig,
        },
        Check {
            id: "KH-019".to_string(),
            name: "CONFIG_LOCK_DOWN_KERNEL_FORCE_CONFIDENTIALITY".to_string(),
            category: CheckCategory::KernelHardening,
            severity: Severity::High,
            description: "Forces kernel lockdown in confidentiality mode".to_string(),
            references: vec![],
            compliance_refs: vec![],
            run: check_lockdown_confidentiality,
        },
        Check {
            id: "KH-020".to_string(),
            name: "Kernel ASLR (CONFIG_RANDOMIZE_BASE)".to_string(),
            category: CheckCategory::KernelHardening,
            severity: Severity::Critical,
            description: "Verifies kernel ASLR is enabled for kernel base randomization".to_string(),
            references: vec![
                Reference {
                    title: "KASLR Documentation".to_string(),
                    url: "https://www.kernel.org/doc/html/latest/admin-guide/kernel-parameters.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.1.11".to_string(),
                    title: "Ensure KASLR is enabled".to_string(),
                },
            ],
            run: check_kaslr,
        },
    ]);
}

fn check_hardened_usercopy(ctx: &mut AuditContext) -> Result<CheckResult> {
    let config = ctx.kernel_info.config.as_ref()
        .ok_or_else(|| anyhow::anyhow!("Kernel config not available"))?;
    
    let enabled = is_kernel_config_enabled(config, "CONFIG_HARDENED_USERCOPY");
    let evidence = format!("CONFIG_HARDENED_USERCOPY={}", config.get("CONFIG_HARDENED_USERCOPY").unwrap_or(&"not set".to_string()));
    
    Ok(CheckResult {
        status: if enabled { CheckStatus::Pass } else { CheckStatus::Fail },
        evidence: Some(evidence),
        metadata: [("config_value".to_string(), serde_json::json!(config.get("CONFIG_HARDENED_USERCOPY").unwrap_or(&"not set".to_string())))].into(),
    })
}

fn check_kpti(ctx: &mut AuditContext) -> Result<CheckResult> {
    let config = ctx.kernel_info.config.as_ref()
        .ok_or_else(|| anyhow::anyhow!("Kernel config not available"))?;
    
    // Check for KPTI config options
    let pti_enabled = is_kernel_config_enabled(config, "CONFIG_PAGE_TABLE_ISOLATION")
        || is_kernel_config_enabled(config, "CONFIG_KPTI")
        || is_kernel_config_enabled(config, "CONFIG_X86_PTI");
    
    // Also check runtime via CPU vulnerabilities
    let runtime_pti = check_kpti_runtime(ctx);
    
    let evidence = format!(
        "CONFIG_PAGE_TABLE_ISOLATION={}, Runtime KPTI: {}",
        config.get("CONFIG_PAGE_TABLE_ISOLATION").unwrap_or(&"not set".to_string()),
        runtime_pti
    );
    
    Ok(CheckResult {
        status: if pti_enabled || runtime_pti { CheckStatus::Pass } else { CheckStatus::Fail },
        evidence: Some(evidence),
        metadata: [
            ("config_value".to_string(), serde_json::json!(config.get("CONFIG_PAGE_TABLE_ISOLATION").unwrap_or(&"not set".to_string()))),
            ("runtime_enabled".to_string(), serde_json::json!(runtime_pti)),
        ].into(),
    })
}

fn check_kpti_runtime(ctx: &AuditContext) -> bool {
    // Check /sys/devices/system/cpu/vulnerabilities/meltdown
    if let Ok(content) = std::fs::read_to_string("/sys/devices/system/cpu/vulnerabilities/meltdown") {
        return content.trim() != "Vulnerable";
    }
    // Check kernel command line for pti=on
    if let Some(cmdline) = &ctx.kernel_info.cmdline {
        if cmdline.contains("pti=on") || cmdline.contains("nopti") == false {
            return true;
        }
    }
    false
}

fn check_kernel_lockdown(ctx: &mut AuditContext) -> Result<CheckResult> {
    let lockdown_path = Path::new("/sys/kernel/security/lockdown");
    let evidence = if lockdown_path.exists() {
        read_file_safe(lockdown_path).unwrap_or_else(|| "unknown".to_string())
    } else {
        "lockdown interface not available".to_string()
    };
    
    let enabled = evidence.contains("confidentiality") || evidence.contains("integrity");
    let lockdown_state = evidence.trim().to_string();
    
    Ok(CheckResult {
        status: if enabled { CheckStatus::Pass } else { CheckStatus::Fail },
        evidence: Some(evidence),
        metadata: [("lockdown_state".to_string(), serde_json::json!(lockdown_state))].into(),
    })
}

fn check_debug_rodata(ctx: &mut AuditContext) -> Result<CheckResult> {
    let config = ctx.kernel_info.config.as_ref()
        .ok_or_else(|| anyhow::anyhow!("Kernel config not available"))?;
    
    let enabled = is_kernel_config_enabled(config, "CONFIG_DEBUG_RODATA");
    let evidence = format!("CONFIG_DEBUG_RODATA={}", config.get("CONFIG_DEBUG_RODATA").unwrap_or(&"not set".to_string()));
    
    Ok(CheckResult {
        status: if enabled { CheckStatus::Pass } else { CheckStatus::Warn },
        evidence: Some(evidence),
        metadata: [("config_value".to_string(), serde_json::json!(config.get("CONFIG_DEBUG_RODATA").unwrap_or(&"not set".to_string())))].into(),
    })
}

fn check_debug_set_module_ronx(ctx: &mut AuditContext) -> Result<CheckResult> {
    let config = ctx.kernel_info.config.as_ref()
        .ok_or_else(|| anyhow::anyhow!("Kernel config not available"))?;
    
    let enabled = is_kernel_config_enabled(config, "CONFIG_DEBUG_SET_MODULE_RONX");
    let evidence = format!("CONFIG_DEBUG_SET_MODULE_RONX={}", config.get("CONFIG_DEBUG_SET_MODULE_RONX").unwrap_or(&"not set".to_string()));
    
    Ok(CheckResult {
        status: if enabled { CheckStatus::Pass } else { CheckStatus::Warn },
        evidence: Some(evidence),
        metadata: [("config_value".to_string(), serde_json::json!(config.get("CONFIG_DEBUG_SET_MODULE_RONX").unwrap_or(&"not set".to_string())))].into(),
    })
}

fn check_strict_devmem(ctx: &mut AuditContext) -> Result<CheckResult> {
    let config = ctx.kernel_info.config.as_ref()
        .ok_or_else(|| anyhow::anyhow!("Kernel config not available"))?;
    
    let enabled = is_kernel_config_enabled(config, "CONFIG_STRICT_DEVMEM");
    let evidence = format!("CONFIG_STRICT_DEVMEM={}", config.get("CONFIG_STRICT_DEVMEM").unwrap_or(&"not set".to_string()));
    
    Ok(CheckResult {
        status: if enabled { CheckStatus::Pass } else { CheckStatus::Fail },
        evidence: Some(evidence),
        metadata: [("config_value".to_string(), serde_json::json!(config.get("CONFIG_STRICT_DEVMEM").unwrap_or(&"not set".to_string())))].into(),
    })
}

fn check_dmesg_restrict(ctx: &mut AuditContext) -> Result<CheckResult> {
    let config = ctx.kernel_info.config.as_ref()
        .ok_or_else(|| anyhow::anyhow!("Kernel config not available"))?;
    
    let enabled = is_kernel_config_enabled(config, "CONFIG_SECURITY_DMESG_RESTRICT");
    let evidence = format!("CONFIG_SECURITY_DMESG_RESTRICT={}", config.get("CONFIG_SECURITY_DMESG_RESTRICT").unwrap_or(&"not set".to_string()));
    
    // Also check runtime value
    let runtime_value = read_file_safe(Path::new("/proc/sys/kernel/dmesg_restrict"))
        .unwrap_or_else(|| "unknown".to_string())
        .trim()
        .to_string();
    
    Ok(CheckResult {
        status: if enabled && runtime_value == "1" { CheckStatus::Pass } else { CheckStatus::Fail },
        evidence: Some(format!("{} (runtime: {})", evidence, runtime_value)),
        metadata: [
            ("config_value".to_string(), serde_json::json!(config.get("CONFIG_SECURITY_DMESG_RESTRICT").unwrap_or(&"not set".to_string()))),
            ("runtime_value".to_string(), serde_json::json!(runtime_value)),
        ].into(),
    })
}

fn check_hardened_usercopy_fallback(ctx: &mut AuditContext) -> Result<CheckResult> {
    let config = ctx.kernel_info.config.as_ref()
        .ok_or_else(|| anyhow::anyhow!("Kernel config not available"))?;
    
    let enabled = is_kernel_config_enabled(config, "CONFIG_HARDENED_USERCOPY_FALLBACK");
    let evidence = format!("CONFIG_HARDENED_USERCOPY_FALLBACK={}", config.get("CONFIG_HARDENED_USERCOPY_FALLBACK").unwrap_or(&"not set".to_string()));
    
    Ok(CheckResult {
        status: if enabled { CheckStatus::Pass } else { CheckStatus::Warn },
        evidence: Some(evidence),
        metadata: [("config_value".to_string(), serde_json::json!(config.get("CONFIG_HARDENED_USERCOPY_FALLBACK").unwrap_or(&"not set".to_string())))].into(),
    })
}

fn check_fortify_source(ctx: &mut AuditContext) -> Result<CheckResult> {
    let config = ctx.kernel_info.config.as_ref()
        .ok_or_else(|| anyhow::anyhow!("Kernel config not available"))?;
    
    let enabled = is_kernel_config_enabled(config, "CONFIG_FORTIFY_SOURCE");
    let evidence = format!("CONFIG_FORTIFY_SOURCE={}", config.get("CONFIG_FORTIFY_SOURCE").unwrap_or(&"not set".to_string()));
    
    Ok(CheckResult {
        status: if enabled { CheckStatus::Pass } else { CheckStatus::Fail },
        evidence: Some(evidence),
        metadata: [("config_value".to_string(), serde_json::json!(config.get("CONFIG_FORTIFY_SOURCE").unwrap_or(&"not set".to_string())))].into(),
    })
}

fn check_stackprotector_strong(ctx: &mut AuditContext) -> Result<CheckResult> {
    let config = ctx.kernel_info.config.as_ref()
        .ok_or_else(|| anyhow::anyhow!("Kernel config not available"))?;
    
    let strong = is_kernel_config_enabled(config, "CONFIG_STACKPROTECTOR_STRONG");
    let regular = is_kernel_config_enabled(config, "CONFIG_STACKPROTECTOR");
    
    let evidence = format!(
        "CONFIG_STACKPROTECTOR_STRONG={}, CONFIG_STACKPROTECTOR={}",
        config.get("CONFIG_STACKPROTECTOR_STRONG").unwrap_or(&"not set".to_string()),
        config.get("CONFIG_STACKPROTECTOR").unwrap_or(&"not set".to_string())
    );
    
    Ok(CheckResult {
        status: if strong { CheckStatus::Pass } else if regular { CheckStatus::Warn } else { CheckStatus::Fail },
        evidence: Some(evidence),
        metadata: [
            ("strong".to_string(), serde_json::json!(strong)),
            ("regular".to_string(), serde_json::json!(regular)),
        ].into(),
    })
}

fn check_refcount_full(ctx: &mut AuditContext) -> Result<CheckResult> {
    let config = ctx.kernel_info.config.as_ref()
        .ok_or_else(|| anyhow::anyhow!("Kernel config not available"))?;
    
    let enabled = is_kernel_config_enabled(config, "CONFIG_REFCOUNT_FULL");
    let evidence = format!("CONFIG_REFCOUNT_FULL={}", config.get("CONFIG_REFCOUNT_FULL").unwrap_or(&"not set".to_string()));
    
    Ok(CheckResult {
        status: if enabled { CheckStatus::Pass } else { CheckStatus::Fail },
        evidence: Some(evidence),
        metadata: [("config_value".to_string(), serde_json::json!(config.get("CONFIG_REFCOUNT_FULL").unwrap_or(&"not set".to_string())))].into(),
    })
}

fn check_debug_credentials(ctx: &mut AuditContext) -> Result<CheckResult> {
    let config = ctx.kernel_info.config.as_ref()
        .ok_or_else(|| anyhow::anyhow!("Kernel config not available"))?;
    
    let enabled = is_kernel_config_enabled(config, "CONFIG_DEBUG_CREDENTIALS");
    let evidence = format!("CONFIG_DEBUG_CREDENTIALS={}", config.get("CONFIG_DEBUG_CREDENTIALS").unwrap_or(&"not set".to_string()));
    
    Ok(CheckResult {
        status: if enabled { CheckStatus::Pass } else { CheckStatus::Warn },
        evidence: Some(evidence),
        metadata: [("config_value".to_string(), serde_json::json!(config.get("CONFIG_DEBUG_CREDENTIALS").unwrap_or(&"not set".to_string())))].into(),
    })
}

fn check_selinux_enabled(ctx: &mut AuditContext) -> Result<CheckResult> {
    let config = ctx.kernel_info.config.as_ref()
        .ok_or_else(|| anyhow::anyhow!("Kernel config not available"))?;
    
    let enabled = is_kernel_config_enabled(config, "CONFIG_SECURITY_SELINUX");
    let evidence = format!("CONFIG_SECURITY_SELINUX={}", config.get("CONFIG_SECURITY_SELINUX").unwrap_or(&"not set".to_string()));
    
    // Check runtime status
    let runtime_status = read_file_safe(Path::new("/sys/fs/selinux/enforce"))
        .unwrap_or_else(|| "unknown".to_string())
        .trim()
        .to_string();
    
    Ok(CheckResult {
        status: if enabled && runtime_status == "1" { CheckStatus::Pass } else if enabled { CheckStatus::Warn } else { CheckStatus::Fail },
        evidence: Some(format!("{} (runtime enforce: {})", evidence, runtime_status)),
        metadata: [
            ("config_value".to_string(), serde_json::json!(config.get("CONFIG_SECURITY_SELINUX").unwrap_or(&"not set".to_string()))),
            ("runtime_enforce".to_string(), serde_json::json!(runtime_status)),
        ].into(),
    })
}

fn check_apparmor_enabled(ctx: &mut AuditContext) -> Result<CheckResult> {
    let config = ctx.kernel_info.config.as_ref()
        .ok_or_else(|| anyhow::anyhow!("Kernel config not available"))?;
    
    let enabled = is_kernel_config_enabled(config, "CONFIG_SECURITY_APPARMOR");
    let evidence = format!("CONFIG_SECURITY_APPARMOR={}", config.get("CONFIG_SECURITY_APPARMOR").unwrap_or(&"not set".to_string()));
    
    // Check runtime status
    let runtime_status = if Path::new("/sys/module/apparmor").exists() {
        "enabled".to_string()
    } else {
        "disabled".to_string()
    };
    
    Ok(CheckResult {
        status: if enabled && runtime_status == "enabled" { CheckStatus::Pass } else if enabled { CheckStatus::Warn } else { CheckStatus::Fail },
        evidence: Some(format!("{} (runtime: {})", evidence, runtime_status)),
        metadata: [
            ("config_value".to_string(), serde_json::json!(config.get("CONFIG_SECURITY_APPARMOR").unwrap_or(&"not set".to_string()))),
            ("runtime_status".to_string(), serde_json::json!(runtime_status)),
        ].into(),
    })
}

fn check_landlock_enabled(ctx: &mut AuditContext) -> Result<CheckResult> {
    let config = ctx.kernel_info.config.as_ref()
        .ok_or_else(|| anyhow::anyhow!("Kernel config not available"))?;
    
    let enabled = is_kernel_config_enabled(config, "CONFIG_SECURITY_LANDLOCK");
    let evidence = format!("CONFIG_SECURITY_LANDLOCK={}", config.get("CONFIG_SECURITY_LANDLOCK").unwrap_or(&"not set".to_string()));
    
    Ok(CheckResult {
        status: if enabled { CheckStatus::Pass } else { CheckStatus::Warn },
        evidence: Some(evidence),
        metadata: [("config_value".to_string(), serde_json::json!(config.get("CONFIG_SECURITY_LANDLOCK").unwrap_or(&"not set".to_string())))].into(),
    })
}

fn check_seccomp_enabled(ctx: &mut AuditContext) -> Result<CheckResult> {
    let config = ctx.kernel_info.config.as_ref()
        .ok_or_else(|| anyhow::anyhow!("Kernel config not available"))?;
    
    let enabled = is_kernel_config_enabled(config, "CONFIG_SECCOMP");
    let evidence = format!("CONFIG_SECCOMP={}", config.get("CONFIG_SECCOMP").unwrap_or(&"not set".to_string()));
    
    // Check if seccomp is available at runtime
    let runtime_available = Path::new("/proc/self/status").exists() && {
        std::fs::read_to_string("/proc/self/status")
            .map(|s| s.contains("Seccomp:"))
            .unwrap_or(false)
    };
    
    Ok(CheckResult {
        status: if enabled && runtime_available { CheckStatus::Pass } else if enabled { CheckStatus::Warn } else { CheckStatus::Fail },
        evidence: Some(format!("{} (runtime: {})", evidence, runtime_available)),
        metadata: [
            ("config_value".to_string(), serde_json::json!(config.get("CONFIG_SECCOMP").unwrap_or(&"not set".to_string()))),
            ("runtime_available".to_string(), serde_json::json!(runtime_available)),
        ].into(),
    })
}

fn check_static_usermodehelper(ctx: &mut AuditContext) -> Result<CheckResult> {
    let config = ctx.kernel_info.config.as_ref()
        .ok_or_else(|| anyhow::anyhow!("Kernel config not available"))?;
    
    let enabled = is_kernel_config_enabled(config, "CONFIG_STATIC_USERMODEHELPER");
    let evidence = format!("CONFIG_STATIC_USERMODEHELPER={}", config.get("CONFIG_STATIC_USERMODEHELPER").unwrap_or(&"not set".to_string()));
    
    Ok(CheckResult {
        status: if enabled { CheckStatus::Pass } else { CheckStatus::Warn },
        evidence: Some(evidence),
        metadata: [("config_value".to_string(), serde_json::json!(config.get("CONFIG_STATIC_USERMODEHELPER").unwrap_or(&"not set".to_string())))].into(),
    })
}

fn check_module_sig(ctx: &mut AuditContext) -> Result<CheckResult> {
    let config = ctx.kernel_info.config.as_ref()
        .ok_or_else(|| anyhow::anyhow!("Kernel config not available"))?;
    
    let enabled = is_kernel_config_enabled(config, "CONFIG_MODULE_SIG");
    let force = is_kernel_config_enabled(config, "CONFIG_MODULE_SIG_FORCE");
    let sha256 = is_kernel_config_enabled(config, "CONFIG_MODULE_SIG_SHA256");
    
    let evidence = format!(
        "CONFIG_MODULE_SIG={}, CONFIG_MODULE_SIG_FORCE={}, CONFIG_MODULE_SIG_SHA256={}",
        config.get("CONFIG_MODULE_SIG").unwrap_or(&"not set".to_string()),
        config.get("CONFIG_MODULE_SIG_FORCE").unwrap_or(&"not set".to_string()),
        config.get("CONFIG_MODULE_SIG_SHA256").unwrap_or(&"not set".to_string())
    );
    
    Ok(CheckResult {
        status: if enabled && force && sha256 { CheckStatus::Pass } else if enabled { CheckStatus::Warn } else { CheckStatus::Fail },
        evidence: Some(evidence),
        metadata: [
            ("enabled".to_string(), serde_json::json!(enabled)),
            ("force".to_string(), serde_json::json!(force)),
            ("sha256".to_string(), serde_json::json!(sha256)),
        ].into(),
    })
}

fn check_lockdown_confidentiality(ctx: &mut AuditContext) -> Result<CheckResult> {
    let config = ctx.kernel_info.config.as_ref()
        .ok_or_else(|| anyhow::anyhow!("Kernel config not available"))?;
    
    let enabled = is_kernel_config_enabled(config, "CONFIG_LOCK_DOWN_KERNEL_FORCE_CONFIDENTIALITY");
    let evidence = format!("CONFIG_LOCK_DOWN_KERNEL_FORCE_CONFIDENTIALITY={}", config.get("CONFIG_LOCK_DOWN_KERNEL_FORCE_CONFIDENTIALITY").unwrap_or(&"not set".to_string()));
    
    Ok(CheckResult {
        status: if enabled { CheckStatus::Pass } else { CheckStatus::Warn },
        evidence: Some(evidence),
        metadata: [("config_value".to_string(), serde_json::json!(config.get("CONFIG_LOCK_DOWN_KERNEL_FORCE_CONFIDENTIALITY").unwrap_or(&"not set".to_string())))].into(),
    })
}

fn check_kaslr(ctx: &mut AuditContext) -> Result<CheckResult> {
    let config = ctx.kernel_info.config.as_ref()
        .ok_or_else(|| anyhow::anyhow!("Kernel config not available"))?;
    
    let enabled = is_kernel_config_enabled(config, "CONFIG_RANDOMIZE_BASE");
    let evidence = format!("CONFIG_RANDOMIZE_BASE={}", config.get("CONFIG_RANDOMIZE_BASE").unwrap_or(&"not set".to_string()));
    
    // Check runtime via /proc/kallsyms or kernel cmdline
    let runtime_kaslr = check_kaslr_runtime();
    
    Ok(CheckResult {
        status: if enabled && runtime_kaslr { CheckStatus::Pass } else if enabled { CheckStatus::Warn } else { CheckStatus::Fail },
        evidence: Some(format!("{} (runtime: {})", evidence, runtime_kaslr)),
        metadata: [
            ("config_value".to_string(), serde_json::json!(config.get("CONFIG_RANDOMIZE_BASE").unwrap_or(&"not set".to_string()))),
            ("runtime_enabled".to_string(), serde_json::json!(runtime_kaslr)),
        ].into(),
    })
}

pub fn check_kaslr_runtime() -> bool {
    // Check kernel command line for kaslr
    if let Some(cmdline) = std::fs::read_to_string("/proc/cmdline").ok() {
        if cmdline.contains("nokaslr") {
            return false;
        }
        if cmdline.contains("kaslr") {
            return true;
        }
    }
    // Check if kernel addresses are randomized (heuristic)
    if let Ok(kallsyms) = std::fs::read_to_string("/proc/kallsyms") {
        let lines: Vec<&str> = kallsyms.lines().take(10).collect();
        // If first few symbols have high addresses, likely KASLR
        for line in lines {
            if let Some(addr_str) = line.split_whitespace().next() {
                if let Ok(addr) = u64::from_str_radix(addr_str, 16) {
                    if addr > 0xffffffff80000000 {
                        return true;
                    }
                }
            }
        }
    }
    false
}

// Need to import ctx in check_kpti_runtime
use crate::common::types::AuditContext;