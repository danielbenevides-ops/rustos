//! Security Audit Checks
//!
//! Individual security checks for each hardening domain.

#![cfg_attr(not(feature = "std"), no_std)]
#![warn(missing_docs)]
#![deny(unsafe_op_in_unsafe_fn)]

extern crate alloc;

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use alloc::format;
use alloc::collections::BTreeMap;

use crate::security_audit::{
    SecurityCheck, SecurityAuditError, Finding, AuditDomain, Severity, CheckStatus,
    AuditorConfig, helpers,
};
use crate::{AuditRecord, AuditEventType, AuditResult};

/// CONFIG_HARDENED_USERCOPY=y
pub struct ConfigHardenedUsercopy;

impl SecurityCheck for ConfigHardenedUsercopy {
    fn id(&self) -> &str { "KERNEL-001" }
    fn title(&self) -> &str { "CONFIG_HARDENED_USERCOPY" }
    fn domain(&self) -> AuditDomain { AuditDomain::KernelHardening }
    fn severity(&self) -> Severity { Severity::Critical }
    
    fn run(&self, config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let kernel_config = helpers::read_kernel_config(config.kernel_config_path.as_deref())?;
            let enabled = helpers::check_kernel_config(&kernel_config, "CONFIG_HARDENED_USERCOPY");
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "Validates that kernel copies between kernel and user space are bounds-checked",
                self.domain(),
                self.severity(),
                if enabled { CheckStatus::Pass } else { CheckStatus::Fail },
                &format!("CONFIG_HARDENED_USERCOPY={}", if enabled { "y" } else { "n" }),
                if enabled { None } else { Some("Enable CONFIG_HARDENED_USERCOPY=y in kernel config".to_string()) },
                vec!["https://www.kernel.org/doc/html/latest/admin-guide/hardening.html#hardened-usercopy".to_string()],
                vec!["CWE-119".to_string(), "CWE-125".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// CONFIG_FORTIFY_SOURCE=y
pub struct ConfigFortifySource;

impl SecurityCheck for ConfigFortifySource {
    fn id(&self) -> &str { "KERNEL-002" }
    fn title(&self) -> &str { "CONFIG_FORTIFY_SOURCE" }
    fn domain(&self) -> AuditDomain { AuditDomain::KernelHardening }
    fn severity(&self) -> Severity { Severity::High }
    
    fn run(&self, config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let kernel_config = helpers::read_kernel_config(config.kernel_config_path.as_deref())?;
            let enabled = helpers::check_kernel_config(&kernel_config, "CONFIG_FORTIFY_SOURCE");
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "Enables compile-time and run-time buffer overflow detection for string/buffer functions",
                self.domain(),
                self.severity(),
                if enabled { CheckStatus::Pass } else { CheckStatus::Fail },
                &format!("CONFIG_FORTIFY_SOURCE={}", if enabled { "y" } else { "n" }),
                if enabled { None } else { Some("Enable CONFIG_FORTIFY_SOURCE=y in kernel config".to_string()) },
                vec!["https://www.kernel.org/doc/html/latest/admin-guide/hardening.html#fortify-source".to_string()],
                vec!["CWE-119".to_string(), "CWE-120".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// CONFIG_DEBUG_RODATA=y
pub struct ConfigDebugRodata;

impl SecurityCheck for ConfigDebugRodata {
    fn id(&self) -> &str { "KERNEL-003" }
    fn title(&self) -> &str { "CONFIG_DEBUG_RODATA" }
    fn domain(&self) -> AuditDomain { AuditDomain::KernelHardening }
    fn severity(&self) -> Severity { Severity::High }
    
    fn run(&self, config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let kernel_config = helpers::read_kernel_config(config.kernel_config_path.as_deref())?;
            let enabled = helpers::check_kernel_config(&kernel_config, "CONFIG_DEBUG_RODATA");
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "Marks kernel read-only data as write-protected to prevent accidental corruption",
                self.domain(),
                self.severity(),
                if enabled { CheckStatus::Pass } else { CheckStatus::Fail },
                &format!("CONFIG_DEBUG_RODATA={}", if enabled { "y" } else { "n" }),
                if enabled { None } else { Some("Enable CONFIG_DEBUG_RODATA=y in kernel config".to_string()) },
                vec!["https://www.kernel.org/doc/html/latest/admin-guide/hardening.html#debug-rodata".to_string()],
                vec!["CWE-119".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// CONFIG_DEBUG_SET_MODULE_RONX=y
pub struct ConfigDebugSetModuleRonx;

impl SecurityCheck for ConfigDebugSetModuleRonx {
    fn id(&self) -> &str { "KERNEL-004" }
    fn title(&self) -> &str { "CONFIG_DEBUG_SET_MODULE_RONX" }
    fn domain(&self) -> AuditDomain { AuditDomain::KernelHardening }
    fn severity(&self) -> Severity { Severity::High }
    
    fn run(&self, config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let kernel_config = helpers::read_kernel_config(config.kernel_config_path.as_deref())?;
            let enabled = helpers::check_kernel_config(&kernel_config, "CONFIG_DEBUG_SET_MODULE_RONX");
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "Sets module text and read-only data as read-only, and module data as NX",
                self.domain(),
                self.severity(),
                if enabled { CheckStatus::Pass } else { CheckStatus::Fail },
                &format!("CONFIG_DEBUG_SET_MODULE_RONX={}", if enabled { "y" } else { "n" }),
                if enabled { None } else { Some("Enable CONFIG_DEBUG_SET_MODULE_RONX=y in kernel config".to_string()) },
                vec!["https://www.kernel.org/doc/html/latest/admin-guide/hardening.html#debug-set-module-ronx".to_string()],
                vec!["CWE-119".to_string(), "CWE-125".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// CONFIG_STRICT_DEVMEM=y
pub struct ConfigStrictDevmem;

impl SecurityCheck for ConfigStrictDevmem {
    fn id(&self) -> &str { "KERNEL-005" }
    fn title(&self) -> &str { "CONFIG_STRICT_DEVMEM" }
    fn domain(&self) -> AuditDomain { AuditDomain::KernelHardening }
    fn severity(&self) -> Severity { Severity::High }
    
    fn run(&self, config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let kernel_config = helpers::read_kernel_config(config.kernel_config_path.as_deref())?;
            let enabled = helpers::check_kernel_config(&kernel_config, "CONFIG_STRICT_DEVMEM");
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "Prevents userspace programs from accessing physical memory via /dev/mem",
                self.domain(),
                self.severity(),
                if enabled { CheckStatus::Pass } else { CheckStatus::Fail },
                &format!("CONFIG_STRICT_DEVMEM={}", if enabled { "y" } else { "n" }),
                if enabled { None } else { Some("Enable CONFIG_STRICT_DEVMEM=y in kernel config".to_string()) },
                vec!["https://www.kernel.org/doc/html/latest/admin-guide/hardening.html#strict-devmem".to_string()],
                vec!["CWE-119".to_string(), "CWE-125".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// Secure Boot
pub struct ConfigSecureBoot;

impl SecurityCheck for ConfigSecureBoot {
    fn id(&self) -> &str { "KERNEL-006" }
    fn title(&self) -> &str { "Secure Boot" }
    fn domain(&self) -> AuditDomain { AuditDomain::KernelHardening }
    fn severity(&self) -> Severity { Severity::Critical }
    
    fn run(&self, _config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let secure_boot = std::process::Command::new("mokutil")
                .arg("--sb-state")
                .output()
                .map(|o| String::from_utf8_lossy(&o.stdout).contains("SecureBoot enabled"))
                .unwrap_or(false);
            
            let efivar_check = std::fs::read_to_string("/sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c")
                .map(|s| s.len() > 4 && s.as_bytes()[4] == 1)
                .unwrap_or(false);
            
            let enabled = secure_boot || efivar_check;
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "Ensures only signed bootloaders and kernels can execute",
                self.domain(),
                self.severity(),
                if enabled { CheckStatus::Pass } else { CheckStatus::Fail },
                &format!("Secure Boot: {}", if enabled { "Enabled" } else { "Disabled" }),
                if enabled { None } else { Some("Enable Secure Boot in UEFI firmware settings".to_string()) },
                vec!["https://www.kernel.org/doc/html/latest/admin-guide/hardening.html#secure-boot".to_string()],
                vec!["CWE-119".to_string(), "CWE-354".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// KPTI (Kernel Page Table Isolation)
pub struct KptiMitigation;

impl SecurityCheck for KptiMitigation {
    fn id(&self) -> &str { "KERNEL-007" }
    fn title(&self) -> &str { "KPTI (Kernel Page Table Isolation)" }
    fn domain(&self) -> AuditDomain { AuditDomain::KernelHardening }
    fn severity(&self) -> Severity { Severity::Critical }
    
    fn run(&self, _config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let cmdline = std::fs::read_to_string("/proc/cmdline")
                .unwrap_or_default();
            
            let kpti_enabled = cmdline.contains("pti=on") || cmdline.contains("pti=auto");
            let kpti_disabled = cmdline.contains("nopti") || cmdline.contains("pti=off");
            
            let cpu_mitigations = std::fs::read_to_string("/sys/devices/system/cpu/vulnerabilities/meltdown")
                .unwrap_or_default();
            
            let mitigated = cpu_mitigations.contains("Mitigation: PTI") || cpu_mitigations.contains("Not affected");
            
            let status = if kpti_disabled {
                CheckStatus::Fail
            } else if kpti_enabled || mitigated {
                CheckStatus::Pass
            } else {
                CheckStatus::Warn
            };
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "Isolates kernel page tables from user space to mitigate Meltdown",
                self.domain(),
                self.severity(),
                status,
                &format!("Kernel cmdline: {} | CPU mitigation: {}", cmdline.trim(), cpu_mitigations.trim()),
                if status == CheckStatus::Pass { None } else { Some("Add 'pti=on' to kernel command line".to_string()) },
                vec!["https://www.kernel.org/doc/html/latest/admin-guide/hardening.html#kernel-page-table-isolation-kpti".to_string()],
                vec!["CWE-200".to_string(), "CWE-119".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// Spectre/Meltdown mitigations
pub struct SpectreMeltdownMitigations;

impl SecurityCheck for SpectreMeltdownMitigations {
    fn id(&self) -> &str { "KERNEL-008" }
    fn title(&self) -> &str { "Spectre/Meltdown Mitigations" }
    fn domain(&self) -> AuditDomain { AuditDomain::KernelHardening }
    fn severity(&self) -> Severity { Severity::Critical }
    
    fn run(&self, _config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let vuln_dir = "/sys/devices/system/cpu/vulnerabilities";
            let mut findings = Vec::new();
            let mut all_mitigated = true;
            
            let vulnerabilities = [
                "meltdown",
                "spectre_v1",
                "spectre_v2",
                "spec_store_bypass",
                "l1tf",
                "mds",
                "taa",
                "itlb_multihit",
                "srso",
                "mmio_stale_data",
                "regbleed",
            ];
            
            for vuln in &vulnerabilities {
                let path = format!("{}/{}", vuln_dir, vuln);
                let status = std::fs::read_to_string(&path)
                    .unwrap_or_else(|_| "unknown".to_string());
                
                let mitigated = status.contains("Mitigation:") || status.contains("Not affected") || status.contains("Vulnerable: No");
                if !mitigated {
                    all_mitigated = false;
                }
                
                findings.push(format!("{}: {}", vuln, status.trim()));
            }
            
            let evidence = findings.join("\n");
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "Verifies all speculative execution vulnerabilities are mitigated",
                self.domain(),
                self.severity(),
                if all_mitigated { CheckStatus::Pass } else { CheckStatus::Fail },
                &evidence,
                if all_mitigated { None } else { Some("Update kernel and microcode, enable mitigations in kernel config".to_string()) },
                vec!["https://www.kernel.org/doc/html/latest/admin-guide/hardware-vuln/index.html".to_string()],
                vec!["CWE-200".to_string(), "CWE-119".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// SLUB_DEBUG and PAGE_POISONING
pub struct SlubDebugPagePoisoning;

impl SecurityCheck for SlubDebugPagePoisoning {
    fn id(&self) -> &str { "KERNEL-009" }
    fn title(&self) -> &str { "SLUB_DEBUG and PAGE_POISONING" }
    fn domain(&self) -> AuditDomain { AuditDomain::KernelHardening }
    fn severity(&self) -> Severity { Severity::Medium }
    
    fn run(&self, config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let kernel_config = helpers::read_kernel_config(config.kernel_config_path.as_deref())?;
            
            let slub_debug = helpers::check_kernel_config(&kernel_config, "CONFIG_SLUB_DEBUG");
            let page_poisoning = helpers::check_kernel_config(&kernel_config, "CONFIG_PAGE_POISONING");
            let page_poisoning_no_sanity = helpers::check_kernel_config(&kernel_config, "CONFIG_PAGE_POISONING_NO_SANITY");
            
            let slub_debug_enabled = std::fs::read_to_string("/sys/kernel/slab/validate")
                .map(|s| s.trim() == "1")
                .unwrap_or(false);
            
            let passed = slub_debug && page_poisoning && slub_debug_enabled;
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "Enables SLUB allocator validation and page poisoning to detect use-after-free and buffer overflows",
                self.domain(),
                self.severity(),
                if passed { CheckStatus::Pass } else { CheckStatus::Warn },
                &format!("CONFIG_SLUB_DEBUG={} | CONFIG_PAGE_POISONING={} | Runtime SLUB validate={}", 
                    if slub_debug { "y" } else { "n" },
                    if page_poisoning { "y" } else { "n" },
                    if slub_debug_enabled { "enabled" } else { "disabled" }),
                if passed { None } else { Some("Enable CONFIG_SLUB_DEBUG=y, CONFIG_PAGE_POISONING=y, and add 'slub_debug=P' to kernel cmdline".to_string()) },
                vec!["https://www.kernel.org/doc/html/latest/admin-guide/hardening.html#slub-debug".to_string()],
                vec!["CWE-416".to_string(), "CWE-119".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// Hardened usercopy, refcount, allocator
pub struct HardenedUsercopyRefcountAllocator;

impl SecurityCheck for HardenedUsercopyRefcountAllocator {
    fn id(&self) -> &str { "KERNEL-010" }
    fn title(&self) -> &str { "Hardened Usercopy, Refcount, Allocator" }
    fn domain(&self) -> AuditDomain { AuditDomain::KernelHardening }
    fn severity(&self) -> Severity { Severity::High }
    
    fn run(&self, config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let kernel_config = helpers::read_kernel_config(config.kernel_config_path.as_deref())?;
            
            let hardened_usercopy = helpers::check_kernel_config(&kernel_config, "CONFIG_HARDENED_USERCOPY");
            let refcount_full = helpers::check_kernel_config(&kernel_config, "CONFIG_REFCOUNT_FULL");
            let kmalloc_harden = helpers::check_kernel_config(&kernel_config, "CONFIG_KMALLOC_HARDEN");
            let init_on_alloc = helpers::check_kernel_config(&kernel_config, "CONFIG_INIT_ON_ALLOC_DEFAULT_ON");
            let init_on_free = helpers::check_kernel_config(&kernel_config, "CONFIG_INIT_ON_FREE_DEFAULT_ON");
            let zeroize_on_free = helpers::check_kernel_config(&kernel_config, "CONFIG_ZEROIZE_ON_FREE");
            
            let passed = hardened_usercopy && refcount_full && kmalloc_harden && init_on_alloc && init_on_free;
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "Enables comprehensive kernel memory safety features",
                self.domain(),
                self.severity(),
                if passed { CheckStatus::Pass } else { CheckStatus::Warn },
                &format!(
                    "HARDENED_USERCOPY={} | REFCOUNT_FULL={} | KMALLOC_HARDEN={} | INIT_ON_ALLOC={} | INIT_ON_FREE={} | ZEROIZE_ON_FREE={}",
                    if hardened_usercopy { "y" } else { "n" },
                    if refcount_full { "y" } else { "n" },
                    if kmalloc_harden { "y" } else { "n" },
                    if init_on_alloc { "y" } else { "n" },
                    if init_on_free { "y" } else { "n" },
                    if zeroize_on_free { "y" } else { "n" }
                ),
                if passed { None } else { Some("Enable CONFIG_HARDENED_USERCOPY, CONFIG_REFCOUNT_FULL, CONFIG_KMALLOC_HARDEN, CONFIG_INIT_ON_ALLOC_DEFAULT_ON, CONFIG_INIT_ON_FREE_DEFAULT_ON, CONFIG_ZEROIZE_ON_FREE".to_string()) },
                vec!["https://www.kernel.org/doc/html/latest/admin-guide/hardening.html".to_string()],
                vec!["CWE-119".to_string(), "CWE-125".to_string(), "CWE-416".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// Kernel lockdown mode
pub struct LockdownMode;

impl SecurityCheck for LockdownMode {
    fn id(&self) -> &str { "KERNEL-011" }
    fn title(&self) -> &str { "Kernel Lockdown Mode" }
    fn domain(&self) -> AuditDomain { AuditDomain::KernelHardening }
    fn severity(&self) -> Severity { Severity::High }
    
    fn run(&self, _config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let lockdown = std::fs::read_to_string("/sys/kernel/security/lockdown")
                .unwrap_or_default();
            
            let mode = lockdown.lines().find(|l| l.contains('['))
                .and_then(|l| {
                    let start = l.find('[')?;
                    let end = l.find(']')?;
                    Some(l[start+1..end].to_string())
                })
                .unwrap_or("none".to_string());
            
            let is_integrity = mode == "integrity";
            let is_confidentiality = mode == "confidentiality";
            let passed = is_integrity || is_confidentiality;
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "Prevents root from modifying kernel code or extracting secrets",
                self.domain(),
                self.severity(),
                if passed { CheckStatus::Pass } else { CheckStatus::Warn },
                &format!("Lockdown mode: {}", mode),
                if passed { None } else { Some("Enable lockdown mode: add 'lockdown=integrity' or 'lockdown=confidentiality' to kernel cmdline".to_string()) },
                vec!["https://www.kernel.org/doc/html/latest/admin-guide/hardening.html#lockdown".to_string()],
                vec!["CWE-250".to_string(), "CWE-269".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// Module signature enforcement
pub struct ModuleSigEnforce;

impl SecurityCheck for ModuleSigEnforce {
    fn id(&self) -> &str { "KERNEL-012" }
    fn title(&self) -> &str { "Module Signature Enforcement" }
    fn domain(&self) -> AuditDomain { AuditDomain::KernelHardening }
    fn severity(&self) -> Severity { Severity::High }
    
    fn run(&self, config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let kernel_config = helpers::read_kernel_config(config.kernel_config_path.as_deref())?;
            let module_sig = helpers::check_kernel_config(&kernel_config, "CONFIG_MODULE_SIG");
            let module_sig_enforce = helpers::check_kernel_config(&kernel_config, "CONFIG_MODULE_SIG_FORCE");
            
            let passed = module_sig && module_sig_enforce;
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "Requires all kernel modules to be cryptographically signed",
                self.domain(),
                self.severity(),
                if passed { CheckStatus::Pass } else { CheckStatus::Warn },
                &format!("CONFIG_MODULE_SIG={} | CONFIG_MODULE_SIG_FORCE={}",
                    if module_sig { "y" } else { "n" },
                    if module_sig_enforce { "y" } else { "n" }),
                if passed { None } else { Some("Enable CONFIG_MODULE_SIG=y and CONFIG_MODULE_SIG_FORCE=y".to_string()) },
                vec!["https://www.kernel.org/doc/html/latest/admin-guide/hardening.html#module-signing".to_string()],
                vec!["CWE-354".to_string(), "CWE-250".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// Kexec verification
pub struct KexecVerify;

impl SecurityCheck for KexecVerify {
    fn id(&self) -> &str { "KERNEL-013" }
    fn title(&self) -> &str { "Kexec Verification" }
    fn domain(&self) -> AuditDomain { AuditDomain::KernelHardening }
    fn severity(&self) -> Severity { Severity::Medium }
    
    fn run(&self, config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let kernel_config = helpers::read_kernel_config(config.kernel_config_path.as_deref())?;
            let kexec_verify = helpers::check_kernel_config(&kernel_config, "CONFIG_KEXEC_VERIFY_SIG");
            
            let kexec_disabled = !helpers::check_kernel_config(&kernel_config, "CONFIG_KEXEC");
            
            let passed = kexec_verify || kexec_disabled;
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "Ensures kexec only loads signed kernels",
                self.domain(),
                self.severity(),
                if passed { CheckStatus::Pass } else { CheckStatus::Warn },
                &format!("CONFIG_KEXEC_VERIFY_SIG={} | CONFIG_KEXEC={}",
                    if kexec_verify { "y" } else { "n" },
                    if kexec_disabled { "n (disabled)" } else { "y" }),
                if passed { None } else { Some("Enable CONFIG_KEXEC_VERIFY_SIG=y or disable CONFIG_KEXEC".to_string()) },
                vec!["https://www.kernel.org/doc/html/latest/admin-guide/hardening.html#kexec-verification".to_string()],
                vec!["CWE-354".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// PIE/PIC for all binaries
pub struct PiePicBinaries;

impl SecurityCheck for PiePicBinaries {
    fn id(&self) -> &str { "USERSPACE-001" }
    fn title(&self) -> &str { "PIE/PIC for All Binaries" }
    fn domain(&self) -> AuditDomain { AuditDomain::UserspaceHardening }
    fn severity(&self) -> Severity { Severity::High }
    
    fn run(&self, config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let mut total = 0;
            let mut pie_count = 0;
            let mut non_pie = Vec::new();
            
            for path in &config.binary_paths {
                if let Ok(entries) = std::fs::read_dir(path) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path.is_file() {
                            if let Ok(metadata) = entry.metadata() {
                                #[cfg(target_os = "linux")]
                                let is_executable = metadata.permissions().mode() & 0o111 != 0;
                                #[cfg(not(target_os = "linux"))]
                                let is_executable = false;
                                if is_executable {
                                    total += 1;
                                    match helpers::check_binary_hardening(&path.to_string_lossy()) {
                                        Ok(info) => {
                                            if info.pie {
                                                pie_count += 1;
                                            } else {
                                                non_pie.push(path.to_string_lossy().to_string());
                                            }
                                        }
                                        Err(_) => {}
                                    }
                                }
                            }
                        }
                    }
                }
            }
            
            let percentage = if total > 0 { (pie_count as f32 / total as f32) * 100.0 } else { 0.0 };
            let status = if percentage >= 95.0 { CheckStatus::Pass } 
                         else if percentage >= 80.0 { CheckStatus::Warn } 
                         else { CheckStatus::Fail };
            
            let evidence = format!("{}/{} binaries are PIE ({:.1}%)", pie_count, total, percentage);
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "Position Independent Executables enable full ASLR for all binaries",
                self.domain(),
                self.severity(),
                status,
                &evidence,
                if status == CheckStatus::Pass { None } else { 
                    Some(format!("Rebuild non-PIE binaries with -fPIE -pie: {}", non_pie.join(", "))) 
                },
                vec!["https://wiki.gentoo.org/wiki/Hardening/PIE".to_string()],
                vec!["CWE-200".to_string(), "CWE-119".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// Full RELRO
pub struct RelroFull;

impl SecurityCheck for RelroFull {
    fn id(&self) -> &str { "USERSPACE-002" }
    fn title(&self) -> &str { "Full RELRO" }
    fn domain(&self) -> AuditDomain { AuditDomain::UserspaceHardening }
    fn severity(&self) -> Severity { Severity::High }
    
    fn run(&self, config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let mut total = 0;
            let mut full_relro = 0;
            let mut partial_relro = 0;
            let mut no_relro = Vec::new();
            
            for path in &config.binary_paths {
                if let Ok(entries) = std::fs::read_dir(path) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path.is_file() {
                            if let Ok(metadata) = entry.metadata() {
                                #[cfg(target_os = "linux")]
                                let is_executable = metadata.permissions().mode() & 0o111 != 0;
                                #[cfg(not(target_os = "linux"))]
                                let is_executable = false;
                                if is_executable {
                                    total += 1;
                                    match helpers::check_binary_hardening(&path.to_string_lossy()) {
                                        Ok(info) => {
                                            if info.relro_full {
                                                full_relro += 1;
                                            } else if info.relro_partial {
                                                partial_relro += 1;
                                            } else {
                                                no_relro.push(path.to_string_lossy().to_string());
                                            }
                                        }
                                        Err(_) => {}
                                    }
                                }
                            }
                        }
                    }
                }
            }
            
            let percentage = if total > 0 { (full_relro as f32 / total as f32) * 100.0 } else { 0.0 };
            let status = if percentage >= 95.0 { CheckStatus::Pass } 
                         else if percentage >= 80.0 { CheckStatus::Warn } 
                         else { CheckStatus::Fail };
            
            let evidence = format!("Full RELRO: {}/{}, Partial: {}/{}, None: {}/{}", 
                full_relro, total, partial_relro, total, no_relro.len(), total);
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "Full RELRO makes GOT read-only after relocation, preventing GOT overwrite attacks",
                self.domain(),
                self.severity(),
                status,
                &evidence,
                if status == CheckStatus::Pass { None } else { 
                    Some(format!("Link with -Wl,-z,relro,-z,now: {}", no_relro.join(", "))) 
                },
                vec!["https://wiki.gentoo.org/wiki/Hardening/RELRO".to_string()],
                vec!["CWE-119".to_string(), "CWE-125".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// FORTIFY_SOURCE=2
pub struct FortifySource2;

impl SecurityCheck for FortifySource2 {
    fn id(&self) -> &str { "USERSPACE-003" }
    fn title(&self) -> &str { "FORTIFY_SOURCE=2" }
    fn domain(&self) -> AuditDomain { AuditDomain::UserspaceHardening }
    fn severity(&self) -> Severity { Severity::High }
    
    fn run(&self, config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let mut total = 0;
            let mut fortified = 0;
            let mut not_fortified = Vec::new();
            
            for path in &config.binary_paths {
                if let Ok(entries) = std::fs::read_dir(path) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path.is_file() {
                            if let Ok(metadata) = entry.metadata() {
                                #[cfg(target_os = "linux")]
                                let is_executable = metadata.permissions().mode() & 0o111 != 0;
                                #[cfg(not(target_os = "linux"))]
                                let is_executable = false;
                                if is_executable {
                                    total += 1;
                                    match helpers::check_binary_hardening(&path.to_string_lossy()) {
                                        Ok(info) => {
                                            if info.fortify_source {
                                                fortified += 1;
                                            } else {
                                                not_fortified.push(path.to_string_lossy().to_string());
                                            }
                                        }
                                        Err(_) => {}
                                    }
                                }
                            }
                        }
                    }
                }
            }
            
            let percentage = if total > 0 { (fortified as f32 / total as f32) * 100.0 } else { 0.0 };
            let status = if percentage >= 90.0 { CheckStatus::Pass } 
                         else if percentage >= 70.0 { CheckStatus::Warn } 
                         else { CheckStatus::Fail };
            
            let evidence = format!("{}/{} binaries have FORTIFY_SOURCE ({:.1}%)", fortified, total, percentage);
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "FORTIFY_SOURCE adds runtime checks for buffer overflows in string/format functions",
                self.domain(),
                self.severity(),
                status,
                &evidence,
                if status == CheckStatus::Pass { None } else { 
                    Some(format!("Compile with -D_FORTIFY_SOURCE=2 -O2: {}", not_fortified.join(", "))) 
                },
                vec!["https://wiki.gentoo.org/wiki/Hardening/FORTIFY_SOURCE".to_string()],
                vec!["CWE-119".to_string(), "CWE-120".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// Stack protector strong
pub struct StackProtectorStrong;

impl SecurityCheck for StackProtectorStrong {
    fn id(&self) -> &str { "USERSPACE-004" }
    fn title(&self) -> &str { "Stack Protector Strong" }
    fn domain(&self) -> AuditDomain { AuditDomain::UserspaceHardening }
    fn severity(&self) -> Severity { Severity::High }
    
    fn run(&self, config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let mut total = 0;
            let mut protected = 0;
            let mut unprotected = Vec::new();
            
            for path in &config.binary_paths {
                if let Ok(entries) = std::fs::read_dir(path) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path.is_file() {
                            if let Ok(metadata) = entry.metadata() {
                                #[cfg(target_os = "linux")]
                                let is_executable = metadata.permissions().mode() & 0o111 != 0;
                                #[cfg(not(target_os = "linux"))]
                                let is_executable = false;
                                if is_executable {
                                    total += 1;
                                    match helpers::check_binary_hardening(&path.to_string_lossy()) {
                                        Ok(info) => {
                                            if info.stack_protector {
                                                protected += 1;
                                            } else {
                                                unprotected.push(path.to_string_lossy().to_string());
                                            }
                                        }
                                        Err(_) => {}
                                    }
                                }
                            }
                        }
                    }
                }
            }
            
            let percentage = if total > 0 { (protected as f32 / total as f32) * 100.0 } else { 0.0 };
            let status = if percentage >= 90.0 { CheckStatus::Pass } 
                         else if percentage >= 70.0 { CheckStatus::Warn } 
                         else { CheckStatus::Fail };
            
            let evidence = format!("{}/{} binaries have stack protector ({:.1}%)", protected, total, percentage);
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "Stack protector adds canaries to detect stack buffer overflows",
                self.domain(),
                self.severity(),
                status,
                &evidence,
                if status == CheckStatus::Pass { None } else { 
                    Some(format!("Compile with -fstack-protector-strong: {}", unprotected.join(", "))) 
                },
                vec!["https://wiki.gentoo.org/wiki/Hardening/Stack_Protector".to_string()],
                vec!["CWE-121".to_string(), "CWE-122".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// CET/Shadow Stack
pub struct CetShadowStack;

impl SecurityCheck for CetShadowStack {
    fn id(&self) -> &str { "USERSPACE-005" }
    fn title(&self) -> &str { "CET/Shadow Stack" }
    fn domain(&self) -> AuditDomain { AuditDomain::UserspaceHardening }
    fn severity(&self) -> Severity { Severity::Medium }
    
    fn run(&self, config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let cpu_supports_cet = std::fs::read_to_string("/proc/cpuinfo")
                .map(|s| s.contains("cet") || s.contains("shstk"))
                .unwrap_or(false);
            
            let kernel_supports_cet = std::fs::read_to_string("/proc/sys/kernel/cet")
                .map(|s| s.trim() == "1")
                .unwrap_or(false);
            
            let mut total = 0;
            let mut cet_enabled = 0;
            
            for path in &config.binary_paths {
                if let Ok(entries) = std::fs::read_dir(path) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path.is_file() {
                            if let Ok(metadata) = entry.metadata() {
                                #[cfg(target_os = "linux")]
                                let is_executable = metadata.permissions().mode() & 0o111 != 0;
                                #[cfg(not(target_os = "linux"))]
                                let is_executable = false;
                                if is_executable {
                                    total += 1;
                                    match helpers::check_binary_hardening(&path.to_string_lossy()) {
                                        Ok(info) => {
                                            if info.cet {
                                                cet_enabled += 1;
                                            }
                                        }
                                        Err(_) => {}
                                    }
                                }
                            }
                        }
                    }
                }
            }
            
            let percentage = if total > 0 { (cet_enabled as f32 / total as f32) * 100.0 } else { 0.0 };
            
            let status = if !cpu_supports_cet {
                CheckStatus::Skip
            } else if kernel_supports_cet && percentage >= 50.0 {
                CheckStatus::Pass
            } else if kernel_supports_cet {
                CheckStatus::Warn
            } else {
                CheckStatus::Fail
            };
            
            let evidence = format!("CPU CET: {} | Kernel CET: {} | Binaries with CET: {}/{} ({:.1}%)", 
                if cpu_supports_cet { "Yes" } else { "No" },
                if kernel_supports_cet { "Enabled" } else { "Disabled" },
                cet_enabled, total, percentage);
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "Control-flow Enforcement Technology (CET) provides hardware shadow stack and indirect branch tracking",
                self.domain(),
                self.severity(),
                status,
                &evidence,
                if status == CheckStatus::Pass { None } else { 
                    Some("Enable CET in kernel (CONFIG_X86_CET=y), compile with -fcf-protection=full".to_string()) 
                },
                vec!["https://www.kernel.org/doc/html/latest/admin-guide/hardening.html#control-flow-enforcement-technology-cet".to_string()],
                vec!["CWE-119".to_string(), "CWE-122".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// Stack clash protection
pub struct StackClashProtection;

impl SecurityCheck for StackClashProtection {
    fn id(&self) -> &str { "USERSPACE-006" }
    fn title(&self) -> &str { "Stack Clash Protection" }
    fn domain(&self) -> AuditDomain { AuditDomain::UserspaceHardening }
    fn severity(&self) -> Severity { Severity::Medium }
    
    fn run(&self, config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let compiler_supports = std::process::Command::new("gcc")
                .args(["-fstack-clash-protection", "--help"])
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false);
            
            let mut total = 0;
            let mut protected = 0;
            
            for path in &config.binary_paths {
                if let Ok(entries) = std::fs::read_dir(path) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path.is_file() {
                            if let Ok(metadata) = entry.metadata() {
                                #[cfg(target_os = "linux")]
                                let is_executable = metadata.permissions().mode() & 0o111 != 0;
                                #[cfg(not(target_os = "linux"))]
                                let is_executable = false;
                                if is_executable {
                                    total += 1;
                                    let output = std::process::Command::new("readelf")
                                        .args(["-s", &path.to_string_lossy()])
                                        .output();
                                    if let Ok(out) = output {
                                        let stdout = String::from_utf8_lossy(&out.stdout);
                                        if stdout.contains("__stack_chk_guard") || stdout.contains("stack_clash") {
                                            protected += 1;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            
            let percentage = if total > 0 { (protected as f32 / total as f32) * 100.0 } else { 0.0 };
            let status = if compiler_supports && percentage >= 50.0 { CheckStatus::Pass }
                         else if compiler_supports { CheckStatus::Warn }
                         else { CheckStatus::Skip };
            
            let evidence = format!("Compiler support: {} | Protected binaries: {}/{} ({:.1}%)", 
                if compiler_supports { "Yes" } else { "No" },
                protected, total, percentage);
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "Stack clash protection prevents stack-pointer manipulation to bypass guard pages",
                self.domain(),
                self.severity(),
                status,
                &evidence,
                if status == CheckStatus::Pass { None } else { 
                    Some("Compile with -fstack-clash-protection (GCC 8+, Clang 7+)".to_string()) 
                },
                vec!["https://gcc.gnu.org/onlinedocs/gcc/Instrumentation-Options.html".to_string()],
                vec!["CWE-119".to_string(), "CWE-122".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// Heap protection (malloc hardening)
pub struct HeapProtection;

impl SecurityCheck for HeapProtection {
    fn id(&self) -> &str { "USERSPACE-007" }
    fn title(&self) -> &str { "Heap Protection (Malloc Hardening)" }
    fn domain(&self) -> AuditDomain { AuditDomain::UserspaceHardening }
    fn severity(&self) -> Severity { Severity::High }
    
    fn run(&self, _config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let malloc_conf = std::env::var("MALLOC_CONF").unwrap_or_default();
            
            let glibc_version = std::process::Command::new("ldd")
                .arg("--version")
                .output()
                .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
                .unwrap_or_default();
            
            let has_guard_pages = std::fs::read_to_string("/proc/self/maps")
                .map(|s| s.contains("[heap]") && s.lines().filter(|l| l.contains("r-xp") || l.contains("r--p")).count() > 1)
                .unwrap_or(false);
            
            let uses_jemalloc = std::process::Command::new("ldd")
                .arg("/usr/bin/true")
                .output()
                .map(|o| String::from_utf8_lossy(&o.stdout).contains("jemalloc"))
                .unwrap_or(false);
            
            let status = if malloc_conf.contains("abort") || uses_jemalloc {
                CheckStatus::Pass
            } else {
                CheckStatus::Warn
            };
            
            let evidence = format!("MALLOC_CONF: {} | glibc: {} | jemalloc: {} | Guard pages: {}", 
                if malloc_conf.is_empty() { "not set" } else { &malloc_conf },
                glibc_version.lines().next().unwrap_or("unknown"),
                if uses_jemalloc { "Yes" } else { "No" },
                if has_guard_pages { "Likely" } else { "Unknown" });
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "Hardened malloc implementations prevent heap exploitation",
                self.domain(),
                self.severity(),
                status,
                &evidence,
                if status == CheckStatus::Pass { None } else { 
                    Some("Set MALLOC_CONF=abort:true or use jemalloc/hardened malloc".to_string()) 
                },
                vec!["https://www.gnu.org/software/libc/manual/html_node/Malloc-Tunable-Parameters.html".to_string()],
                vec!["CWE-119".to_string(), "CWE-122".to_string(), "CWE-416".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// W^X Enforcement
pub struct WxEnforcement;

impl SecurityCheck for WxEnforcement {
    fn id(&self) -> &str { "MEMORY-001" }
    fn title(&self) -> &str { "W^X (Write XOR Execute) Enforcement" }
    fn domain(&self) -> AuditDomain { AuditDomain::MemoryProtection }
    fn severity(&self) -> Severity { Severity::Critical }
    
    fn run(&self, config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let kernel_config = helpers::read_kernel_config(config.kernel_config_path.as_deref())?;
            let debug_rodata = helpers::check_kernel_config(&kernel_config, "CONFIG_DEBUG_RODATA");
            let debug_set_module_ronx = helpers::check_kernel_config(&kernel_config, "CONFIG_DEBUG_SET_MODULE_RONX");
            
            let mut rwx_mappings = 0;
            let mut total_processes = 0;
            
            if let Ok(entries) = std::fs::read_dir("/proc") {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.file_name().and_then(|n| n.to_str()).map_or(false, |n| n.chars().all(|c| c.is_ascii_digit())) {
                        total_processes += 1;
                        let maps_path = path.join("maps");
                        if let Ok(maps) = std::fs::read_to_string(&maps_path) {
                            for line in maps.lines() {
                                if line.contains("rwxp") || (line.contains("rw-p") && line.contains("x")) {
                                    rwx_mappings += 1;
                                }
                            }
                        }
                    }
                }
            }
            
            let passed = debug_rodata && debug_set_module_ronx && rwx_mappings == 0;
            let status = if passed { CheckStatus::Pass } else if rwx_mappings > 0 { CheckStatus::Fail } else { CheckStatus::Warn };
            
            let evidence = format!("CONFIG_DEBUG_RODATA={} | CONFIG_DEBUG_SET_MODULE_RONX={} | RWX mappings: {} in {} processes",
                if debug_rodata { "y" } else { "n" },
                if debug_set_module_ronx { "y" } else { "n" },
                rwx_mappings, total_processes);
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "Write XOR Execute prevents memory pages from being both writable and executable",
                self.domain(),
                self.severity(),
                status,
                &evidence,
                if passed { None } else { 
                    Some("Enable CONFIG_DEBUG_RODATA, CONFIG_DEBUG_SET_MODULE_RONX. Investigate RWX mappings.".to_string()) 
                },
                vec!["https://www.kernel.org/doc/html/latest/admin-guide/hardening.html#write-xor-execute".to_string()],
                vec!["CWE-119".to_string(), "CWE-125".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// ASLR (Full)
pub struct AslrFull;

impl SecurityCheck for AslrFull {
    fn id(&self) -> &str { "MEMORY-002" }
    fn title(&self) -> &str { "Full ASLR" }
    fn domain(&self) -> AuditDomain { AuditDomain::MemoryProtection }
    fn severity(&self) -> Severity { Severity::Critical }
    
    fn run(&self, config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let va_space = helpers::read_sysctl("kernel.randomize_va_space")
                .unwrap_or_else(|_| "0".to_string());
            
            let aslr_level = va_space.parse::<u32>().unwrap_or(0);
            
            let mmap_rnd_bits = helpers::read_sysctl("vm.mmap_rnd_bits")
                .unwrap_or_else(|_| "0".to_string())
                .parse::<u32>().unwrap_or(0);
            
            let mmap_rnd_compat_bits = helpers::read_sysctl("vm.mmap_rnd_compat_bits")
                .unwrap_or_else(|_| "0".to_string())
                .parse::<u32>().unwrap_or(0);
            
            let kernel_config = helpers::read_kernel_config(config.kernel_config_path.as_deref())?;
            let aslr_config = helpers::check_kernel_config(&kernel_config, "CONFIG_RANDOMIZE_BASE");
            
            let passed = aslr_level >= 2 && mmap_rnd_bits >= 28 && aslr_config;
            let status = if passed { CheckStatus::Pass } 
                         else if aslr_level >= 1 { CheckStatus::Warn } 
                         else { CheckStatus::Fail };
            
            let evidence = format!("kernel.randomize_va_space={} | vm.mmap_rnd_bits={} | vm.mmap_rnd_compat_bits={} | CONFIG_RANDOMIZE_BASE={}",
                aslr_level, mmap_rnd_bits, mmap_rnd_compat_bits, if aslr_config { "y" } else { "n" });
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "Address Space Layout Randomization randomizes memory layout to prevent exploitation",
                self.domain(),
                self.severity(),
                status,
                &evidence,
                if passed { None } else { 
                    Some("Set kernel.randomize_va_space=2, vm.mmap_rnd_bits=28+, vm.mmap_rnd_compat_bits=8+".to_string()) 
                },
                vec!["https://www.kernel.org/doc/html/latest/admin-guide/hardening.html#address-space-layout-randomization".to_string()],
                vec!["CWE-200".to_string(), "CWE-119".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// SELinux/AppArmor profiles for services
pub struct SelinuxApparmorProfiles;

impl SecurityCheck for SelinuxApparmorProfiles {
    fn id(&self) -> &str { "MEMORY-003" }
    fn title(&self) -> &str { "SELinux/AppArmor Profiles for Services" }
    fn domain(&self) -> AuditDomain { AuditDomain::MemoryProtection }
    fn severity(&self) -> Severity { Severity::High }
    
    fn run(&self, _config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let selinux_enabled = std::fs::read_to_string("/sys/fs/selinux/enforce")
                .map(|s| s.trim() == "1")
                .unwrap_or(false);
            
            let selinux_mode = std::fs::read_to_string("/sys/fs/selinux/enforce")
                .unwrap_or_else(|_| "unknown".to_string());
            
            let apparmor_enabled = std::path::Path::new("/sys/kernel/security/apparmor").exists();
            let apparmor_profiles = if apparmor_enabled {
                std::fs::read_to_string("/sys/kernel/security/apparmor/profiles")
                    .map(|s| s.lines().filter(|l| l.contains("enforce")).count())
                    .unwrap_or(0)
            } else { 0 };
            
            let apparmor_complain = if apparmor_enabled {
                std::fs::read_to_string("/sys/kernel/security/apparmor/profiles")
                    .map(|s| s.lines().filter(|l| l.contains("complain")).count())
                    .unwrap_or(0)
            } else { 0 };
            
            let passed = (selinux_enabled && selinux_mode == "1") || (apparmor_enabled && apparmor_profiles > 0);
            
            let evidence = format!("SELinux: {} (mode: {}) | AppArmor: {} (enforce: {}, complain: {})",
                if selinux_enabled { "Enabled" } else { "Disabled" }, selinux_mode.trim(),
                if apparmor_enabled { "Enabled" } else { "Disabled" },
                apparmor_profiles, apparmor_complain);
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "Mandatory Access Control (MAC) policies confine services to least privilege",
                self.domain(),
                self.severity(),
                if passed { CheckStatus::Pass } else { CheckStatus::Warn },
                &evidence,
                if passed { None } else { 
                    Some("Enable SELinux (enforcing) or AppArmor with profiles for all services".to_string()) 
                },
                vec!["https://selinuxproject.org/page/Main_Page".to_string(), "https://wiki.ubuntu.com/AppArmor".to_string()],
                vec!["CWE-250".to_string(), "CWE-269".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// Landlock sandboxing for untrusted apps
pub struct LandlockSandboxing;

impl SecurityCheck for LandlockSandboxing {
    fn id(&self) -> &str { "MEMORY-004" }
    fn title(&self) -> &str { "Landlock Sandboxing" }
    fn domain(&self) -> AuditDomain { AuditDomain::MemoryProtection }
    fn severity(&self) -> Severity { Severity::Medium }
    
    fn run(&self, config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let kernel_config = helpers::read_kernel_config(config.kernel_config_path.as_deref())?;
            let landlock = helpers::check_kernel_config(&kernel_config, "CONFIG_SECURITY_LANDLOCK");
            
            let landlock_abi = std::fs::read_to_string("/proc/sys/kernel/landlock")
                .map(|s| s.trim().parse::<u32>().unwrap_or(0))
                .unwrap_or(0);
            
            let mut landlock_processes = 0;
            if let Ok(entries) = std::fs::read_dir("/proc") {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.file_name().and_then(|n| n.to_str()).map_or(false, |n| n.chars().all(|c| c.is_ascii_digit())) {
                        let status_path = path.join("status");
                        if let Ok(status) = std::fs::read_to_string(&status_path) {
                            if status.contains("Landlock:") {
                                landlock_processes += 1;
                            }
                        }
                    }
                }
            }
            
            let status = if landlock && landlock_abi > 0 {
                if landlock_processes > 0 { CheckStatus::Pass } else { CheckStatus::Warn }
            } else {
                CheckStatus::Skip
            };
            
            let evidence = format!("CONFIG_SECURITY_LANDLOCK={} | Landlock ABI version: {} | Processes using Landlock: {}",
                if landlock { "y" } else { "n" }, landlock_abi, landlock_processes);
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "Landlock provides unprivileged sandboxing for applications",
                self.domain(),
                self.severity(),
                status,
                &evidence,
                if status == CheckStatus::Pass { None } else if landlock && landlock_abi > 0 { 
                    Some("Implement Landlock sandboxing in applications".to_string()) 
                } else { 
                    Some("Enable CONFIG_SECURITY_LANDLOCK=y in kernel".to_string()) 
                },
                vec!["https://www.kernel.org/doc/html/latest/userspace-api/landlock.html".to_string()],
                vec!["CWE-250".to_string(), "CWE-269".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// seccomp-bpf filters for services
pub struct SeccompBpfFilters;

impl SecurityCheck for SeccompBpfFilters {
    fn id(&self) -> &str { "MEMORY-005" }
    fn title(&self) -> &str { "seccomp-bpf Filters" }
    fn domain(&self) -> AuditDomain { AuditDomain::MemoryProtection }
    fn severity(&self) -> Severity { Severity::High }
    
    fn run(&self, config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let kernel_config = helpers::read_kernel_config(config.kernel_config_path.as_deref())?;
            let seccomp = helpers::check_kernel_config(&kernel_config, "CONFIG_SECCOMP");
            let seccomp_filter = helpers::check_kernel_config(&kernel_config, "CONFIG_SECCOMP_FILTER");
            
            let mut seccomp_processes = 0;
            let mut total_processes = 0;
            
            if let Ok(entries) = std::fs::read_dir("/proc") {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.file_name().and_then(|n| n.to_str()).map_or(false, |n| n.chars().all(|c| c.is_ascii_digit())) {
                        total_processes += 1;
                        let status_path = path.join("status");
                        if let Ok(status) = std::fs::read_to_string(&status_path) {
                            for line in status.lines() {
                                if line.starts_with("Seccomp:") {
                                    let parts: Vec<&str> = line.split_whitespace().collect();
                                    if parts.len() >= 2 && parts[1] != "0" {
                                        seccomp_processes += 1;
                                    }
                                    break;
                                }
                            }
                        }
                    }
                }
            }
            
            let passed = seccomp && seccomp_filter && seccomp_processes > 0;
            let status = if seccomp && seccomp_filter {
                if seccomp_processes > 0 { CheckStatus::Pass } else { CheckStatus::Warn }
            } else {
                CheckStatus::Fail
            };
            
            let evidence = format!("CONFIG_SECCOMP={} | CONFIG_SECCOMP_FILTER={} | Processes with seccomp: {}/{}",
                if seccomp { "y" } else { "n" },
                if seccomp_filter { "y" } else { "n" },
                seccomp_processes, total_processes);
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "seccomp-bpf filters restrict system calls available to processes",
                self.domain(),
                self.severity(),
                status,
                &evidence,
                if passed { None } else if seccomp && seccomp_filter { 
                    Some("Apply seccomp filters to services (e.g., via systemd, containers)".to_string()) 
                } else { 
                    Some("Enable CONFIG_SECCOMP=y and CONFIG_SECCOMP_FILTER=y".to_string()) 
                },
                vec!["https://www.kernel.org/doc/html/latest/userspace-api/seccomp_filter.html".to_string()],
                vec!["CWE-250".to_string(), "CWE-269".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// nftables default deny
pub struct NftablesDefaultDeny;

impl SecurityCheck for NftablesDefaultDeny {
    fn id(&self) -> &str { "NETWORK-001" }
    fn title(&self) -> &str { "nftables Default Deny" }
    fn domain(&self) -> AuditDomain { AuditDomain::NetworkSecurity }
    fn severity(&self) -> Severity { Severity::High }
    
    fn run(&self, _config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let nft_exists = std::path::Path::new("/usr/sbin/nft").exists() || 
                            std::path::Path::new("/sbin/nft").exists();
            
            let mut ruleset = String::new();
            if nft_exists {
                let output = std::process::Command::new("nft")
                    .args(["list", "ruleset"])
                    .output();
                if let Ok(out) = output {
                    ruleset = String::from_utf8_lossy(&out.stdout).to_string();
                }
            }
            
            let has_default_deny = ruleset.contains("drop") || ruleset.contains("reject");
            let has_base_chains = ruleset.contains("type filter hook input") || ruleset.contains("type filter hook forward");
            
            let passed = nft_exists && has_base_chains && has_default_deny;
            let status = if passed { CheckStatus::Pass } 
                         else if nft_exists { CheckStatus::Warn } 
                         else { CheckStatus::Fail };
            
            let evidence = format!("nftables: {} | Base chains: {} | Default deny: {}",
                if nft_exists { "Available" } else { "Not installed" },
                if has_base_chains { "Yes" } else { "No" },
                if has_default_deny { "Yes" } else { "No" });
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "Default deny firewall policy blocks all traffic except explicitly allowed",
                self.domain(),
                self.severity(),
                status,
                &evidence,
                if passed { None } else { 
                    Some("Configure nftables with default deny policy for input/forward chains".to_string()) 
                },
                vec!["https://wiki.nftables.org/wiki-nftables/index.php/Main_Page".to_string()],
                vec!["CWE-200".to_string(), "CWE-284".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// WireGuard VPN
pub struct WireguardVpn;

impl SecurityCheck for WireguardVpn {
    fn id(&self) -> &str { "NETWORK-002" }
    fn title(&self) -> &str { "WireGuard VPN" }
    fn domain(&self) -> AuditDomain { AuditDomain::NetworkSecurity }
    fn severity(&self) -> Severity { Severity::Medium }
    
    fn run(&self, config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let kernel_config = helpers::read_kernel_config(config.kernel_config_path.as_deref())?;
            let wireguard = helpers::check_kernel_config(&kernel_config, "CONFIG_WIREGUARD");
            
            let wg_tools = std::path::Path::new("/usr/bin/wg").exists() || 
                          std::path::Path::new("/usr/sbin/wg").exists();
            
            let mut wg_interfaces = 0;
            if let Ok(output) = std::process::Command::new("ip").args(["link", "show", "type", "wireguard"]).output() {
                let stdout = String::from_utf8_lossy(&output.stdout);
                wg_interfaces = stdout.lines().filter(|l| l.contains("wireguard")).count();
            }
            
            let status = if wireguard && wg_tools {
                if wg_interfaces > 0 { CheckStatus::Pass } else { CheckStatus::Warn }
            } else if wireguard {
                CheckStatus::Warn
            } else {
                CheckStatus::Fail
            };
            
            let evidence = format!("CONFIG_WIREGUARD={} | wg tools: {} | Active interfaces: {}",
                if wireguard { "y" } else { "n" },
                if wg_tools { "Yes" } else { "No" },
                wg_interfaces);
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "WireGuard provides modern, fast, and secure VPN",
                self.domain(),
                self.severity(),
                status,
                &evidence,
                if status == CheckStatus::Pass { None } else if wireguard && wg_tools { 
                    Some("Configure WireGuard interfaces for VPN access".to_string()) 
                } else if wireguard { 
                    Some("Install wireguard-tools package".to_string()) 
                } else { 
                    Some("Enable CONFIG_WIREGUARD=y in kernel".to_string()) 
                },
                vec!["https://www.wireguard.com/".to_string()],
                vec!["CWE-200".to_string(), "CWE-319".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// DNS over HTTPS/TLS
pub struct DnsOverHttpsTls;

impl SecurityCheck for DnsOverHttpsTls {
    fn id(&self) -> &str { "NETWORK-003" }
    fn title(&self) -> &str { "DNS over HTTPS/TLS" }
    fn domain(&self) -> AuditDomain { AuditDomain::NetworkSecurity }
    fn severity(&self) -> Severity { Severity::Medium }
    
    fn run(&self, _config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let resolved_conf = std::fs::read_to_string("/etc/systemd/resolved.conf")
                .unwrap_or_default();
            
            let has_doh = resolved_conf.contains("DNSOverTLS=yes") || resolved_conf.contains("DNSOverTLS=opportunistic");
            let has_dot = resolved_conf.contains("DNSOverTLS=yes");
            
            let unbound_conf = std::fs::read_to_string("/etc/unbound/unbound.conf")
                .unwrap_or_default();
            let unbound_doh = unbound_conf.contains("tls-upstream: yes") || unbound_conf.contains("https-upstream: yes");
            
            let dnscrypt_running = std::process::Command::new("systemctl")
                .args(["is-active", "dnscrypt-proxy"])
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false);
            
            let passed = (has_doh || has_dot) || unbound_doh || dnscrypt_running;
            let status = if passed { CheckStatus::Pass } else { CheckStatus::Warn };
            
            let evidence = format!("systemd-resolved DoH/DoT: {} | unbound DoH/DoT: {} | dnscrypt-proxy: {}",
                if has_doh || has_dot { "Enabled" } else { "Disabled" },
                if unbound_doh { "Enabled" } else { "Disabled/Not configured" },
                if dnscrypt_running { "Running" } else { "Not running" });
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "Encrypts DNS queries to prevent eavesdropping and manipulation",
                self.domain(),
                self.severity(),
                status,
                &evidence,
                if passed { None } else { 
                    Some("Configure systemd-resolved with DNSOverTLS=opportunistic, or use unbound/dnscrypt-proxy with DoH/DoT".to_string()) 
                },
                vec!["https://www.freedesktop.org/software/systemd/man/resolved.conf.html".to_string()],
                vec!["CWE-319".to_string(), "CWE-200".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// Certificate pinning
pub struct CertificatePinning;

impl SecurityCheck for CertificatePinning {
    fn id(&self) -> &str { "NETWORK-004" }
    fn title(&self) -> &str { "Certificate Pinning" }
    fn domain(&self) -> AuditDomain { AuditDomain::NetworkSecurity }
    fn severity(&self) -> Severity { Severity::Medium }
    
    fn run(&self, _config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let mut pinned_services = 0;
            let mut checked_services = 0;
            
            if std::path::Path::new("/etc/nginx").exists() {
                checked_services += 1;
            }
            
            if std::path::Path::new("/etc/apache2").exists() || std::path::Path::new("/etc/httpd").exists() {
                checked_services += 1;
            }
            
            let status = if checked_services == 0 {
                CheckStatus::Skip
            } else if pinned_services > 0 {
                CheckStatus::Pass
            } else {
                CheckStatus::Warn
            };
            
            let evidence = format!("Services checked: {} | Services with pinning: {}", checked_services, pinned_services);
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "Certificate pinning prevents MITM attacks by pinning expected certificates",
                self.domain(),
                self.severity(),
                status,
                &evidence,
                if status == CheckStatus::Pass { None } else { 
                    Some("Implement certificate pinning in applications (HPKP deprecated, use Expect-CT, CT monitoring, or application-level pinning)".to_string()) 
                },
                vec!["https://owasp.org/www-project-cheat-sheets/cheatsheets/Public_Key_Pinning_Cheat_Sheet.html".to_string()],
                vec!["CWE-295".to_string(), "CWE-319".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// Firewall rules for services
pub struct FirewallRules;

impl SecurityCheck for FirewallRules {
    fn id(&self) -> &str { "NETWORK-005" }
    fn title(&self) -> &str { "Firewall Rules for Services" }
    fn domain(&self) -> AuditDomain { AuditDomain::NetworkSecurity }
    fn severity(&self) -> Severity { Severity::High }
    
    fn run(&self, _config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let mut findings = Vec::new();
            
            let output = std::process::Command::new("ss")
                .args(["-tuln"])
                .output();
            
            let mut listening_ports = Vec::new();
            if let Ok(out) = output {
                let stdout = String::from_utf8_lossy(&out.stdout);
                for line in stdout.lines().skip(1) {
                    let parts: Vec<&str> = line.split_whitespace().collect();
                    if parts.len() >= 5 {
                        let addr = parts[4];
                        if addr.starts_with("0.0.0.0:") || addr.starts_with(":::") {
                            listening_ports.push(addr.to_string());
                        }
                    }
                }
            }
            
            let mut firewall_rules = String::new();
            let nft_output = std::process::Command::new("nft")
                .args(["list", "ruleset"])
                .output();
            if let Ok(out) = nft_output {
                firewall_rules = String::from_utf8_lossy(&out.stdout).to_string();
            } else {
                let ipt_output = std::process::Command::new("iptables")
                    .args(["-L", "-n", "-v"])
                    .output();
                if let Ok(out) = ipt_output {
                    firewall_rules = String::from_utf8_lossy(&out.stdout).to_string();
                }
            }
            
            let has_firewall = !firewall_rules.is_empty();
            let mut exposed_without_rules = 0;
            
            for port in &listening_ports {
                let port_num = port.split(':').last().unwrap_or("");
                let has_rule = firewall_rules.contains(&format!("dpt:{}", port_num)) || 
                              firewall_rules.contains(&format!("dport {}", port_num)) ||
                              firewall_rules.contains(&format!("tcp dport {}", port_num));
                if !has_rule && (port_num == "22" || port_num == "80" || port_num == "443" || port_num == "3306" || port_num == "5432") {
                    exposed_without_rules += 1;
                    findings.push(format!("Port {} exposed without explicit firewall rule", port));
                }
            }
            
            let passed = has_firewall && exposed_without_rules == 0;
            let status = if passed { CheckStatus::Pass } 
                         else if has_firewall { CheckStatus::Warn } 
                         else { CheckStatus::Fail };
            
            let evidence = format!("Listening ports: {} | Firewall: {} | Exposed without rules: {}",
                listening_ports.join(", "),
                if has_firewall { "Configured" } else { "Not configured" },
                exposed_without_rules);
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "Firewall rules should explicitly allow only required service ports",
                self.domain(),
                self.severity(),
                status,
                &evidence,
                if passed { None } else { 
                    Some(format!("Add explicit firewall rules for exposed services: {}", findings.join("; "))) 
                },
                vec!["https://wiki.nftables.org/wiki-nftables/index.php/Main_Page".to_string()],
                vec!["CWE-200".to_string(), "CWE-284".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// Rootless containers by default
pub struct RootlessContainers;

impl SecurityCheck for RootlessContainers {
    fn id(&self) -> &str { "CONTAINER-001" }
    fn title(&self) -> &str { "Rootless Containers by Default" }
    fn domain(&self) -> AuditDomain { AuditDomain::ContainerSecurity }
    fn severity(&self) -> Severity { Severity::High }
    
    fn run(&self, _config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let podman_exists = std::path::Path::new("/usr/bin/podman").exists();
            let docker_exists = std::path::Path::new("/usr/bin/docker").exists();
            
            let mut rootless_capable = false;
            let mut running_rootless = false;
            
            if podman_exists {
                let output = std::process::Command::new("podman")
                    .args(["info", "--format", "{{.Host.Rootless}}"])
                    .output();
                if let Ok(out) = output {
                    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    rootless_capable = stdout == "true";
                }
                
                let output = std::process::Command::new("podman")
                    .args(["ps", "--format", "{{.User}}"])
                    .output();
                if let Ok(out) = output {
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    running_rootless = stdout.lines().any(|l| l != "root" && !l.is_empty());
                }
            }
            
            if docker_exists {
                let output = std::process::Command::new("docker")
                    .args(["info", "--format", "{{.SecurityOptions}}"])
                    .output();
                if let Ok(out) = output {
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    rootless_capable = rootless_capable || stdout.contains("rootless");
                }
            }
            
            let userns_enabled = helpers::read_sysctl("kernel.unprivileged_userns_clone")
                .map(|s| s.trim() == "1")
                .unwrap_or(false);
            
            let status = if rootless_capable && userns_enabled && running_rootless {
                CheckStatus::Pass
            } else if rootless_capable && userns_enabled {
                CheckStatus::Warn
            } else {
                CheckStatus::Fail
            };
            
            let evidence = format!("Podman: {} | Docker: {} | Rootless capable: {} | userns: {} | Running rootless: {}",
                if podman_exists { "Yes" } else { "No" },
                if docker_exists { "Yes" } else { "No" },
                if rootless_capable { "Yes" } else { "No" },
                if userns_enabled { "Enabled" } else { "Disabled" },
                if running_rootless { "Yes" } else { "No" });
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "Rootless containers run without root privileges, reducing attack surface",
                self.domain(),
                self.severity(),
                status,
                &evidence,
                if status == CheckStatus::Pass { None } else { 
                    Some("Enable kernel.unprivileged_userns_clone=1, use Podman/Docker rootless mode".to_string()) 
                },
                vec!["https://rootlesscontaine.rs/".to_string()],
                vec!["CWE-250".to_string(), "CWE-269".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// seccomp profiles
pub struct SeccompProfiles;

impl SecurityCheck for SeccompProfiles {
    fn id(&self) -> &str { "CONTAINER-002" }
    fn title(&self) -> &str { "seccomp Profiles" }
    fn domain(&self) -> AuditDomain { AuditDomain::ContainerSecurity }
    fn severity(&self) -> Severity { Severity::High }
    
    fn run(&self, _config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let podman_profile = std::path::Path::new("/usr/share/containers/seccomp.json").exists();
            let docker_profile = std::path::Path::new("/usr/share/docker/seccomp.json").exists();
            
            let mut containers_with_seccomp = 0;
            let mut total_containers = 0;
            
            let output = std::process::Command::new("podman")
                .args(["ps", "--format", "{{.Id}}"])
                .output();
            if let Ok(out) = output {
                let stdout = String::from_utf8_lossy(&out.stdout);
                for id in stdout.lines() {
                    if !id.is_empty() {
                        total_containers += 1;
                        let inspect = std::process::Command::new("podman")
                            .args(["inspect", id, "--format", "{{.HostConfig.SecurityOpt}}"])
                            .output();
                        if let Ok(out) = inspect {
                            let stdout = String::from_utf8_lossy(&out.stdout);
                            if stdout.contains("seccomp") {
                                containers_with_seccomp += 1;
                            }
                        }
                    }
                }
            }
            
            let output = std::process::Command::new("docker")
                .args(["ps", "--format", "{{.ID}}"])
                .output();
            if let Ok(out) = output {
                let stdout = String::from_utf8_lossy(&out.stdout);
                for id in stdout.lines() {
                    if !id.is_empty() {
                        total_containers += 1;
                        let inspect = std::process::Command::new("docker")
                            .args(["inspect", id, "--format", "{{.HostConfig.SecurityOpt}}"])
                            .output();
                        if let Ok(out) = inspect {
                            let stdout = String::from_utf8_lossy(&out.stdout);
                            if stdout.contains("seccomp") {
                                containers_with_seccomp += 1;
                            }
                        }
                    }
                }
            }
            
            let has_default_profile = podman_profile || docker_profile;
            let passed = has_default_profile && (total_containers == 0 || containers_with_seccomp == total_containers);
            let status = if passed { CheckStatus::Pass } 
                         else if has_default_profile { CheckStatus::Warn } 
                         else { CheckStatus::Fail };
            
            let evidence = format!("Default profile: {} | Containers with seccomp: {}/{}",
                if has_default_profile { "Yes" } else { "No" },
                containers_with_seccomp, total_containers);
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "seccomp profiles restrict system calls available to containers",
                self.domain(),
                self.severity(),
                status,
                &evidence,
                if passed { None } else { 
                    Some("Ensure containers run with --security-opt seccomp=profile.json".to_string()) 
                },
                vec!["https://docs.docker.com/engine/security/seccomp/".to_string()],
                vec!["CWE-250".to_string(), "CWE-269".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// Landlock LSM
pub struct LandlockLsm;

impl SecurityCheck for LandlockLsm {
    fn id(&self) -> &str { "CONTAINER-003" }
    fn title(&self) -> &str { "Landlock LSM for Containers" }
    fn domain(&self) -> AuditDomain { AuditDomain::ContainerSecurity }
    fn severity(&self) -> Severity { Severity::Medium }
    
    fn run(&self, config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let kernel_config = helpers::read_kernel_config(config.kernel_config_path.as_deref())?;
            let landlock = helpers::check_kernel_config(&kernel_config, "CONFIG_SECURITY_LANDLOCK");
            
            let mut landlock_support = false;
            
            let output = std::process::Command::new("podman")
                .args(["info", "--format", "{{.Host.SecurityOptions}}"])
                .output();
            if let Ok(out) = output {
                let stdout = String::from_utf8_lossy(&out.stdout);
                landlock_support = stdout.contains("landlock");
            }
            
            let mut containers_with_landlock = 0;
            let mut total_containers = 0;
            
            let output = std::process::Command::new("podman")
                .args(["ps", "--format", "{{.Id}}"])
                .output();
            if let Ok(out) = output {
                let stdout = String::from_utf8_lossy(&out.stdout);
                for id in stdout.lines() {
                    if !id.is_empty() {
                        total_containers += 1;
                        let inspect = std::process::Command::new("podman")
                            .args(["inspect", id, "--format", "{{.Annotations}}"])
                            .output();
                        if let Ok(out) = inspect {
                            let stdout = String::from_utf8_lossy(&out.stdout);
                            if stdout.contains("landlock") {
                                containers_with_landlock += 1;
                            }
                        }
                    }
                }
            }
            
            let status = if landlock && landlock_support {
                if total_containers == 0 || containers_with_landlock > 0 { CheckStatus::Pass } else { CheckStatus::Warn }
            } else if landlock {
                CheckStatus::Warn
            } else {
                CheckStatus::Fail
            };
            
            let evidence = format!("CONFIG_SECURITY_LANDLOCK={} | Runtime support: {} | Containers with Landlock: {}/{}",
                if landlock { "y" } else { "n" },
                if landlock_support { "Yes" } else { "No" },
                containers_with_landlock, total_containers);
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "Landlock LSM provides unprivileged filesystem sandboxing for containers",
                self.domain(),
                self.severity(),
                status,
                &evidence,
                if status == CheckStatus::Pass { None } else if landlock { 
                    Some("Use container runtime with Landlock support (Podman 4.3+)".to_string()) 
                } else { 
                    Some("Enable CONFIG_SECURITY_LANDLOCK=y in kernel".to_string()) 
                },
                vec!["https://www.kernel.org/doc/html/latest/userspace-api/landlock.html".to_string()],
                vec!["CWE-250".to_string(), "CWE-269".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// Cgroup v2 delegation
pub struct CgroupV2Delegation;

impl SecurityCheck for CgroupV2Delegation {
    fn id(&self) -> &str { "CONTAINER-004" }
    fn title(&self) -> &str { "Cgroup v2 Delegation" }
    fn domain(&self) -> AuditDomain { AuditDomain::ContainerSecurity }
    fn severity(&self) -> Severity { Severity::High }
    
    fn run(&self, _config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let cgroup_v2 = std::fs::read_to_string("/proc/mounts")
                .map(|s| s.contains("cgroup2"))
                .unwrap_or(false);
            
            let mut delegation_supported = false;
            if cgroup_v2 {
                let output = std::process::Command::new("systemctl")
                    .args(["status", "systemd-cgroups-agent"])
                    .output();
                delegation_supported = output.map(|o| o.status.success()).unwrap_or(false);
                
                if let Ok(controllers) = std::fs::read_to_string("/sys/fs/cgroup/cgroup.controllers") {
                    delegation_supported = !controllers.trim().is_empty();
                }
            }
            
            let mut containers_cgroup_v2 = 0;
            let mut total_containers = 0;
            
            let output = std::process::Command::new("podman")
                .args(["ps", "--format", "{{.Id}}"])
                .output();
            if let Ok(out) = output {
                let stdout = String::from_utf8_lossy(&out.stdout);
                for id in stdout.lines() {
                    if !id.is_empty() {
                        total_containers += 1;
                        let inspect = std::process::Command::new("podman")
                            .args(["inspect", id, "--format", "{{.HostConfig.CgroupnsMode}}"])
                            .output();
                        if let Ok(out) = inspect {
                            let stdout = String::from_utf8_lossy(&out.stdout);
                            if stdout.contains("cgroup2") || stdout.contains("v2") {
                                containers_cgroup_v2 += 1;
                            }
                        }
                    }
                }
            }
            
            let passed = cgroup_v2 && delegation_supported && (total_containers == 0 || containers_cgroup_v2 == total_containers);
            let status = if passed { CheckStatus::Pass } 
                         else if cgroup_v2 { CheckStatus::Warn } 
                         else { CheckStatus::Fail };
            
            let evidence = format!("cgroup v2: {} | Delegation: {} | Containers on v2: {}/{}",
                if cgroup_v2 { "Yes" } else { "No" },
                if delegation_supported { "Supported" } else { "Not supported" },
                containers_cgroup_v2, total_containers);
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "Cgroup v2 provides unified hierarchy and proper delegation for container resource control",
                self.domain(),
                self.severity(),
                status,
                &evidence,
                if passed { None } else { 
                    Some("Boot with systemd.unified_cgroup_hierarchy=1, use cgroup v2 native container runtime".to_string()) 
                },
                vec!["https://www.kernel.org/doc/html/latest/admin-guide/cgroup-v2.html".to_string()],
                vec!["CWE-250".to_string(), "CWE-269".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// Reproducible builds (SOURCE_DATE_EPOCH)
pub struct ReproducibleBuilds;

impl SecurityCheck for ReproducibleBuilds {
    fn id(&self) -> &str { "SUPPLY-001" }
    fn title(&self) -> &str { "Reproducible Builds (SOURCE_DATE_EPOCH)" }
    fn domain(&self) -> AuditDomain { AuditDomain::SupplyChain }
    fn severity(&self) -> Severity { Severity::High }
    
    fn run(&self, _config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let mut findings = Vec::new();
            
            let build_scripts = [
                "/etc/makepkg.conf",
                "/etc/portage/make.conf",
                "/etc/rpm/macros",
                "/etc/dpkg/buildflags.conf",
                "Cargo.toml",
                "Makefile",
            ];
            
            let mut source_date_epoch_used = false;
            for script in &build_scripts {
                if std::path::Path::new(script).exists() {
                    if let Ok(content) = std::fs::read_to_string(script) {
                        if content.contains("SOURCE_DATE_EPOCH") {
                            source_date_epoch_used = true;
                            findings.push(format!("Found SOURCE_DATE_EPOCH in {}", script));
                        }
                    }
                }
            }
            
            let reprotest = std::path::Path::new("/usr/bin/reprotest").exists();
            let diffoscope = std::path::Path::new("/usr/bin/diffoscope").exists();
            
            let cargo_lock = std::path::Path::new("Cargo.lock").exists();
            
            let passed = source_date_epoch_used && (reprotest || diffoscope);
            let status = if passed { CheckStatus::Pass } 
                         else if source_date_epoch_used { CheckStatus::Warn } 
                         else { CheckStatus::Fail };
            
            let evidence = format!("SOURCE_DATE_EPOCH in build config: {} | reprotest: {} | diffoscope: {} | Cargo.lock: {}",
                if source_date_epoch_used { "Yes" } else { "No" },
                if reprotest { "Yes" } else { "No" },
                if diffoscope { "Yes" } else { "No" },
                if cargo_lock { "Yes" } else { "No" });
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "Reproducible builds ensure identical output from same source, enabling verification",
                self.domain(),
                self.severity(),
                status,
                &evidence,
                if passed { None } else { 
                    Some("Set SOURCE_DATE_EPOCH in build environment, use reprotest/diffoscope to verify".to_string()) 
                },
                vec!["https://reproducible-builds.org/".to_string()],
                vec!["CWE-354".to_string(), "CWE-494".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// Package signing (GPG)
pub struct PackageSigning;

impl SecurityCheck for PackageSigning {
    fn id(&self) -> &str { "SUPPLY-002" }
    fn title(&self) -> &str { "Package Signing (GPG)" }
    fn domain(&self) -> AuditDomain { AuditDomain::SupplyChain }
    fn severity(&self) -> Severity { Severity::Critical }
    
    fn run(&self, _config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let mut findings = Vec::new();
            
            let xbps_keys = std::path::Path::new("/var/db/xbps/keys").exists();
            let mut xbps_signed = false;
            if xbps_keys {
                if let Ok(entries) = std::fs::read_dir("/var/db/xbps/keys") {
                    xbps_signed = entries.flatten().any(|e| e.path().extension().map_or(false, |ext| ext == "plist"));
                }
            }
            if xbps_keys {
                findings.push(format!("xbps keys: {} (signed: {})", if xbps_keys { "Yes" } else { "No" }, xbps_signed));
            }
            
            let rpm_keys = std::process::Command::new("rpm")
                .args(["-qa", "gpg-pubkey*"])
                .output()
                .map(|o| !String::from_utf8_lossy(&o.stdout).trim().is_empty())
                .unwrap_or(false);
            if rpm_keys {
                findings.push("RPM GPG keys: Yes".to_string());
            }
            
            let apt_keys = std::path::Path::new("/etc/apt/trusted.gpg").exists() || 
                          std::path::Path::new("/etc/apt/trusted.gpg.d").exists();
            if apt_keys {
                findings.push("APT trusted keys: Yes".to_string());
            }
            
            let pacman_keys = std::path::Path::new("/etc/pacman.d/gnupg").exists();
            if pacman_keys {
                findings.push("Pacman keyring: Yes".to_string());
            }
            
            let cosign = std::path::Path::new("/usr/bin/cosign").exists();
            let sigstore = std::path::Path::new("/usr/bin/sigstore").exists();
            
            let passed = (xbps_keys && xbps_signed) || rpm_keys || apt_keys || pacman_keys || cosign || sigstore;
            let status = if passed { CheckStatus::Pass } else { CheckStatus::Fail };
            
            let evidence = findings.join(" | ");
            if evidence.is_empty() {
                "No package signing infrastructure detected".to_string();
            }
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "Cryptographic package signing verifies package authenticity and integrity",
                self.domain(),
                self.severity(),
                status,
                &evidence,
                if passed { None } else { 
                    Some("Configure GPG signing for package manager (xbps, RPM, APT, Pacman) or use cosign/sigstore".to_string()) 
                },
                vec!["https://docs.sigstore.dev/".to_string()],
                vec!["CWE-354".to_string(), "CWE-494".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// SBOM generation (SPDX/CycloneDX)
pub struct SbomGeneration;

impl SecurityCheck for SbomGeneration {
    fn id(&self) -> &str { "SUPPLY-003" }
    fn title(&self) -> &str { "SBOM Generation (SPDX/CycloneDX)" }
    fn domain(&self) -> AuditDomain { AuditDomain::SupplyChain }
    fn severity(&self) -> Severity { Severity::High }
    
    fn run(&self, _config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let syft = std::path::Path::new("/usr/bin/syft").exists();
            let cyclonedx = std::path::Path::new("/usr/bin/cyclonedx-cli").exists() || 
                           std::path::Path::new("/usr/bin/cyclonedx-gomod").exists();
            let spdx = std::path::Path::new("/usr/bin/spdx-tools").exists();
            let cargo_sbom = std::process::Command::new("cargo")
                .args(["sbom", "--help"])
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false);
            
            let mut sbom_files = 0;
            for pattern in &["*.spdx.json", "*.spdx.xml", "*.cyclonedx.json", "*.cyclonedx.xml", "SBOM*", "sbom*"] {
                if let Ok(entries) = glob::glob(pattern) {
                    sbom_files += entries.flatten().count();
                }
            }
            
            let passed = (syft || cyclonedx || spdx || cargo_sbom) && sbom_files > 0;
            let status = if passed { CheckStatus::Pass } 
                         else if syft || cyclonedx || spdx || cargo_sbom { CheckStatus::Warn } 
                         else { CheckStatus::Fail };
            
            let evidence = format!("syft: {} | cyclonedx: {} | spdx: {} | cargo-sbom: {} | SBOM files: {}",
                if syft { "Yes" } else { "No" },
                if cyclonedx { "Yes" } else { "No" },
                if spdx { "Yes" } else { "No" },
                if cargo_sbom { "Yes" } else { "No" },
                sbom_files);
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "Software Bill of Materials (SBOM) provides inventory of components for vulnerability tracking",
                self.domain(),
                self.severity(),
                status,
                &evidence,
                if passed { None } else { 
                    Some("Install syft/cyclonedx-cli, generate SBOMs for all artifacts".to_string()) 
                },
                vec!["https://cyclonedx.org/".to_string(), "https://spdx.dev/".to_string()],
                vec!["CWE-1104".to_string(), "CWE-1350".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

/// Reproducible ISO builds
pub struct ReproducibleIsoBuilds;

impl SecurityCheck for ReproducibleIsoBuilds {
    fn id(&self) -> &str { "SUPPLY-004" }
    fn title(&self) -> &str { "Reproducible ISO Builds" }
    fn domain(&self) -> AuditDomain { AuditDomain::SupplyChain }
    fn severity(&self) -> Severity { Severity::Medium }
    
    fn run(&self, _config: &AuditorConfig) -> Result<Finding, SecurityAuditError> {
        #[cfg(feature = "std")]
        {
            let xorriso = std::path::Path::new("/usr/bin/xorriso").exists();
            let mkisofs = std::path::Path::new("/usr/bin/mkisofs").exists() || 
                         std::path::Path::new("/usr/bin/genisoimage").exists();
            
            let mut reproducible_iso = false;
            let build_dirs = ["/usr/share/reproducible-iso", "/etc/reproducible-iso", "./iso-build"];
            for dir in &build_dirs {
                if std::path::Path::new(dir).exists() {
                    reproducible_iso = true;
                }
            }
            
            let mut source_date_in_iso = false;
            for script in &["build-iso.sh", "make-iso.sh", "create-iso.sh"] {
                if std::path::Path::new(script).exists() {
                    if let Ok(content) = std::fs::read_to_string(script) {
                        if content.contains("SOURCE_DATE_EPOCH") {
                            source_date_in_iso = true;
                        }
                    }
                }
            }
            
            let passed = (xorriso || mkisofs) && reproducible_iso && source_date_in_iso;
            let status = if passed { CheckStatus::Pass } 
                         else if (xorriso || mkisofs) && source_date_in_iso { CheckStatus::Warn } 
                         else { CheckStatus::Skip };
            
            let evidence = format!("xorriso: {} | mkisofs: {} | Reproducible config: {} | SOURCE_DATE_EPOCH in ISO build: {}",
                if xorriso { "Yes" } else { "No" },
                if mkisofs { "Yes" } else { "No" },
                if reproducible_iso { "Yes" } else { "No" },
                if source_date_in_iso { "Yes" } else { "No" });
            
            Ok(helpers::make_finding(
                self.id(),
                self.title(),
                "Reproducible ISO builds enable verification of installation media",
                self.domain(),
                self.severity(),
                status,
                &evidence,
                if passed { None } else { 
                    Some("Use xorriso with SOURCE_DATE_EPOCH, follow reproducible-builds.org ISO guidelines".to_string()) 
                },
                vec!["https://reproducible-builds.org/docs/iso/".to_string()],
                vec!["CWE-354".to_string(), "CWE-494".to_string()],
            ))
        }
        #[cfg(not(feature = "std"))]
        {
            Err(SecurityAuditError::CheckFailed("std feature required".to_string()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::security_audit::{AuditorConfig, AuditDomain, Severity, CheckStatus};

    #[test]
    fn test_check_creation() {
        let check = ConfigHardenedUsercopy;
        assert_eq!(check.id(), "KERNEL-001");
        assert_eq!(check.domain(), AuditDomain::KernelHardening);
        assert_eq!(check.severity(), Severity::Critical);
    }
    
    #[test]
    fn test_auditor_config_default() {
        let config = AuditorConfig::default();
        assert!(config.kernel_config_path.is_some());
        assert!(!config.binary_paths.is_empty());
    }
}