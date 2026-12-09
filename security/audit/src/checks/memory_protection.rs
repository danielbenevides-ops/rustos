use crate::common::types::*;
use crate::common::utils::*;
use crate::common::error::*;
use anyhow::Result;
use std::path::Path;
use crate::checks::kernel_hardening;

/// Register all memory protection checks
pub fn register_checks(checks: &mut Vec<Check>) {
    checks.extend(vec![
        Check {
            id: "MP-001".to_string(),
            name: "W^X (Write XOR Execute) Enforcement".to_string(),
            category: CheckCategory::MemoryProtection,
            severity: Severity::Critical,
            description: "Verifies that memory pages are never both writable and executable simultaneously".to_string(),
            references: vec![
                Reference {
                    title: "W^X Documentation".to_string(),
                    url: "https://www.kernel.org/doc/html/latest/admin-guide/mm/protection.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.3.1".to_string(),
                    title: "Ensure W^X is enforced".to_string(),
                },
            ],
            run: check_wxorx,
        },
        Check {
            id: "MP-002".to_string(),
            name: "ASLR (Address Space Layout Randomization)".to_string(),
            category: CheckCategory::MemoryProtection,
            severity: Severity::Critical,
            description: "Comprehensive check of ASLR implementation across kernel, mmap, stack, heap, and VDSO".to_string(),
            references: vec![
                Reference {
                    title: "ASLR Documentation".to_string(),
                    url: "https://www.kernel.org/doc/html/latest/admin-guide/sysctl/kernel.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.3.2".to_string(),
                    title: "Ensure ASLR is fully enabled".to_string(),
                },
            ],
            run: check_aslr_comprehensive,
        },
        Check {
            id: "MP-003".to_string(),
            name: "SELinux Status and Configuration".to_string(),
            category: CheckCategory::MemoryProtection,
            severity: Severity::High,
            description: "Verifies SELinux is enabled, in enforcing mode, and properly configured".to_string(),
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
                    control_id: "3.3.3".to_string(),
                    title: "Ensure SELinux is enforcing".to_string(),
                },
            ],
            run: check_selinux,
        },
        Check {
            id: "MP-004".to_string(),
            name: "AppArmor Status and Profiles".to_string(),
            category: CheckCategory::MemoryProtection,
            severity: Severity::High,
            description: "Verifies AppArmor is enabled and profiles are loaded/enforced".to_string(),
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
                    control_id: "3.3.4".to_string(),
                    title: "Ensure AppArmor is enabled".to_string(),
                },
            ],
            run: check_apparmor,
        },
        Check {
            id: "MP-005".to_string(),
            name: "Landlock LSM Support".to_string(),
            category: CheckCategory::MemoryProtection,
            severity: Severity::Medium,
            description: "Checks for Landlock LSM support and availability for unprivileged sandboxing".to_string(),
            references: vec![
                Reference {
                    title: "Landlock Documentation".to_string(),
                    url: "https://www.kernel.org/doc/html/latest/security/landlock.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![],
            run: check_landlock,
        },
        Check {
            id: "MP-006".to_string(),
            name: "Seccomp-bpf Support and Usage".to_string(),
            category: CheckCategory::MemoryProtection,
            severity: Severity::High,
            description: "Verifies seccomp is available and checks for seccomp usage in critical services".to_string(),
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
                    control_id: "3.3.5".to_string(),
                    title: "Ensure seccomp is used by services".to_string(),
                },
            ],
            run: check_seccomp,
        },
        Check {
            id: "MP-007".to_string(),
            name: "Memory Protection Keys (pkeys)".to_string(),
            category: CheckCategory::MemoryProtection,
            severity: Severity::Medium,
            description: "Checks for hardware memory protection keys (pkeys) support and usage".to_string(),
            references: vec![
                Reference {
                    title: "Memory Protection Keys Documentation".to_string(),
                    url: "https://www.kernel.org/doc/html/latest/x86/pkeys.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![],
            run: check_pkeys,
        },
        Check {
            id: "MP-008".to_string(),
            name: "Kernel Page Table Isolation (KPTI)".to_string(),
            category: CheckCategory::MemoryProtection,
            severity: Severity::Critical,
            description: "Verifies KPTI is active to mitigate Meltdown vulnerability".to_string(),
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
                    control_id: "3.3.6".to_string(),
                    title: "Ensure KPTI is active".to_string(),
                },
            ],
            run: check_kpti_memory,
        },
        Check {
            id: "MP-009".to_string(),
            name: "Spectre/Meltdown Mitigations".to_string(),
            category: CheckCategory::MemoryProtection,
            severity: Severity::Critical,
            description: "Comprehensive check of all Spectre and Meltdown mitigations".to_string(),
            references: vec![
                Reference {
                    title: "Spectre/Meltdown Mitigations".to_string(),
                    url: "https://www.kernel.org/doc/html/latest/admin-guide/hw-vuln.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.3.7".to_string(),
                    title: "Ensure Spectre/Meltdown mitigations are active".to_string(),
                },
            ],
            run: check_spectre_meltdown,
        },
        Check {
            id: "MP-010".to_string(),
            name: "User Namespace Restrictions".to_string(),
            category: CheckCategory::MemoryProtection,
            severity: Severity::Medium,
            description: "Checks user namespace restrictions and unprivileged_userns_clone setting".to_string(),
            references: vec![
                Reference {
                    title: "User Namespaces Documentation".to_string(),
                    url: "https://www.kernel.org/doc/html/latest/admin-guide/userns.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![],
            run: check_user_namespaces,
        },
        Check {
            id: "MP-011".to_string(),
            name: "Mmap Min Addr".to_string(),
            category: CheckCategory::MemoryProtection,
            severity: Severity::Medium,
            description: "Verifies vm.mmap_min_addr is set to prevent NULL pointer dereference exploits".to_string(),
            references: vec![
                Reference {
                    title: "mmap_min_addr Documentation".to_string(),
                    url: "https://www.kernel.org/doc/html/latest/admin-guide/sysctl/vm.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.3.8".to_string(),
                    title: "Ensure mmap_min_addr is set".to_string(),
                },
            ],
            run: check_mmap_min_addr,
        },
        Check {
            id: "MP-012".to_string(),
            name: "Kernel Memory Protection (KPTI, SMEP, SMAP, UMIP)".to_string(),
            category: CheckCategory::MemoryProtection,
            severity: Severity::High,
            description: "Checks for SMEP, SMAP, UMIP and other CPU memory protection features".to_string(),
            references: vec![
                Reference {
                    title: "CPU Memory Protection Features".to_string(),
                    url: "https://www.kernel.org/doc/html/latest/x86/x86_64/mm.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![],
            run: check_cpu_memory_protection,
        },
        Check {
            id: "MP-013".to_string(),
            name: "Hardware Memory Encryption (SME/SEV)".to_string(),
            category: CheckCategory::MemoryProtection,
            severity: Severity::Medium,
            description: "Checks for AMD SME/SEV or Intel TME/MKTME memory encryption support".to_string(),
            references: vec![
                Reference {
                    title: "AMD SEV Documentation".to_string(),
                    url: "https://www.kernel.org/doc/html/latest/virt/kvm/amd-memory-encryption.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![],
            run: check_memory_encryption,
        },
        Check {
            id: "MP-014".to_string(),
            name: "Kernel Hardening: slab/slub/slob protections".to_string(),
            category: CheckCategory::MemoryProtection,
            severity: Severity::Medium,
            description: "Verifies slab allocator hardening (freelist hardening, redzoning, etc.)".to_string(),
            references: vec![
                Reference {
                    title: "SLUB Hardening Documentation".to_string(),
                    url: "https://www.kernel.org/doc/html/latest/mm/slub.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![],
            run: check_slab_hardening,
        },
    ]);
}

fn check_wxorx(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut wx_pages_found = false;
    
    // Check /proc/self/maps for RWX pages in current process
    if let Ok(maps) = std::fs::read_to_string("/proc/self/maps") {
        for line in maps.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2 {
                let perms = parts[1];
                if perms.contains('w') && perms.contains('x') {
                    wx_pages_found = true;
                    evidence.push(format!("RWX page found: {}", line));
                }
            }
        }
    }
    
    // Check system-wide via /proc/*/maps (sample)
    if is_root() {
        if let Ok(output) = std::process::Command::new("bash")
            .args(["-c", "grep -r ' rwx' /proc/*/maps 2>/dev/null | head -20"])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            if !stdout.trim().is_empty() {
                wx_pages_found = true;
                evidence.push("System-wide RWX pages detected (sample):".to_string());
                evidence.push(stdout.to_string());
            }
        }
    }
    
    // Check kernel config for W^X related options
    if let Some(config) = &ctx.kernel_info.config {
        let strict_rwx = is_kernel_config_enabled(config, "CONFIG_STRICT_DEVMEM");
        let debug_rodata = is_kernel_config_enabled(config, "CONFIG_DEBUG_RODATA");
        let debug_set_module_ronx = is_kernel_config_enabled(config, "CONFIG_DEBUG_SET_MODULE_RONX");
        
        evidence.push(format!("CONFIG_STRICT_DEVMEM={}", if strict_rwx { "y" } else { "n" }));
        evidence.push(format!("CONFIG_DEBUG_RODATA={}", if debug_rodata { "y" } else { "n" }));
        evidence.push(format!("CONFIG_DEBUG_SET_MODULE_RONX={}", if debug_set_module_ronx { "y" } else { "n" }));
    }
    
    Ok(CheckResult {
        status: if wx_pages_found { CheckStatus::Fail } else { CheckStatus::Pass },
        evidence: Some(if evidence.is_empty() { "No RWX pages detected".to_string() } else { evidence.join("\n") }),
        metadata: [("wx_pages_found".to_string(), serde_json::json!(wx_pages_found))].into(),
    })
}

fn check_aslr_comprehensive(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut all_enabled = true;
    
    // Check kernel.randomize_va_space
    let va_space = read_file_safe(Path::new("/proc/sys/kernel/randomize_va_space"))
        .unwrap_or_else(|| "unknown".to_string())
        .trim()
        .to_string();
    evidence.push(format!("kernel.randomize_va_space = {} ({})", va_space, match va_space.as_str() {
        "0" => "Disabled",
        "1" => "Conservative",
        "2" => "Full",
        _ => "Unknown",
    }));
    if va_space != "2" { all_enabled = false; }
    
    // Check entropy bits
    let mmap_rnd_bits = read_file_safe(Path::new("/proc/sys/vm/mmap_rnd_bits"))
        .unwrap_or_else(|| "unknown".to_string())
        .trim()
        .to_string();
    evidence.push(format!("vm.mmap_rnd_bits = {}", mmap_rnd_bits));
    if mmap_rnd_bits.parse::<u32>().unwrap_or(0) < 28 { all_enabled = false; }
    
    let mmap_rnd_compat_bits = read_file_safe(Path::new("/proc/sys/vm/mmap_rnd_compat_bits"))
        .unwrap_or_else(|| "unknown".to_string())
        .trim()
        .to_string();
    evidence.push(format!("vm.mmap_rnd_compat_bits = {}", mmap_rnd_compat_bits));
    
    // Check KASLR
    let kaslr = kernel_hardening::check_kaslr_runtime();
    evidence.push(format!("KASLR: {}", if kaslr { "Enabled" } else { "Disabled" }));
    if !kaslr { all_enabled = false; }
    
    // Test ASLR effectiveness
    let aslr_effective = test_aslr_effectiveness();
    evidence.push(format!("ASLR effectiveness: {}", if aslr_effective { "Working" } else { "Potentially weak" }));
    
    // Check executable entropy
    let exec_entropy = test_exec_entropy();
    evidence.push(format!("Executable entropy: {}", if exec_entropy { "Good" } else { "Low" }));
    
    Ok(CheckResult {
        status: if all_enabled && aslr_effective { CheckStatus::Pass } else if va_space == "2" { CheckStatus::Warn } else { CheckStatus::Fail },
        evidence: Some(evidence.join("\n")),
        metadata: [
            ("va_space".to_string(), serde_json::json!(va_space)),
            ("mmap_rnd_bits".to_string(), serde_json::json!(mmap_rnd_bits)),
            ("kaslr".to_string(), serde_json::json!(kaslr)),
            ("effective".to_string(), serde_json::json!(aslr_effective)),
        ].into(),
    })
}

fn test_aslr_effectiveness() -> bool {
    // Test stack randomization
    let mut stack_addrs = Vec::new();
    for _ in 0..10 {
        if let Ok(output) = std::process::Command::new("bash")
            .args(["-c", "cat /proc/self/maps | grep '\\[stack\\]' | head -1 | cut -d'-' -f1"])
            .output()
        {
            let addr_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if let Ok(addr) = u64::from_str_radix(&addr_str, 16) {
                stack_addrs.push(addr);
            }
        }
    }
    
    // Test heap randomization
    let mut heap_addrs = Vec::new();
    for _ in 0..10 {
        if let Ok(output) = std::process::Command::new("bash")
            .args(["-c", "cat /proc/self/maps | grep '\\[heap\\]' | head -1 | cut -d'-' -f1"])
            .output()
        {
            let addr_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if let Ok(addr) = u64::from_str_radix(&addr_str, 16) {
                heap_addrs.push(addr);
            }
        }
    }
    
    // Test mmap randomization
    let mut mmap_addrs = Vec::new();
    for _ in 0..10 {
        if let Ok(output) = std::process::Command::new("bash")
            .args(["-c", "cat /proc/self/maps | grep -v '\\[stack\\]\\|\\[heap\\]\\|\\[vdso\\]\\|\\[vvar\\]' | grep 'r-xp' | head -1 | cut -d'-' -f1"])
            .output()
        {
            let addr_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if let Ok(addr) = u64::from_str_radix(&addr_str, 16) {
                mmap_addrs.push(addr);
            }
        }
    }
    
    let stack_randomized = stack_addrs.windows(2).any(|w| w[0] != w[1]);
    let heap_randomized = heap_addrs.windows(2).any(|w| w[0] != w[1]);
    let mmap_randomized = mmap_addrs.windows(2).any(|w| w[0] != w[1]);
    
    stack_randomized && heap_randomized && mmap_randomized
}

fn test_exec_entropy() -> bool {
    // Check if PIE executables load at random addresses
    let mut addrs = Vec::new();
    for _ in 0..5 {
        if let Ok(output) = std::process::Command::new("bash")
            .args(["-c", "ldd /bin/bash | grep 'libc.so' | awk '{print $3}'"])
            .output()
        {
            let addr_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if let Ok(addr) = u64::from_str_radix(&addr_str.trim_start_matches("0x"), 16) {
                addrs.push(addr);
            }
        }
    }
    addrs.windows(2).any(|w| w[0] != w[1])
}

fn check_selinux(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut enforcing = false;
    
    // Check if SELinux is enabled in kernel
    let selinux_fs = Path::new("/sys/fs/selinux");
    if !selinux_fs.exists() {
        evidence.push("SELinux filesystem not mounted".to_string());
        return Ok(CheckResult {
            status: CheckStatus::Fail,
            evidence: Some(evidence.join("\n")),
            metadata: [].into(),
        });
    }
    
    // Check enforce mode
    let enforce = read_file_safe(&selinux_fs.join("enforce"))
        .unwrap_or_else(|| "unknown".to_string())
        .trim()
        .to_string();
    evidence.push(format!("SELinux enforce: {}", match enforce.as_str() {
        "1" => "Enforcing",
        "0" => "Permissive",
        _ => "Unknown",
    }));
    enforcing = enforce == "1";
    
    // Check policy version
    let policyver = read_file_safe(&selinux_fs.join("policyvers"))
        .unwrap_or_else(|| "unknown".to_string())
        .trim()
        .to_string();
    evidence.push(format!("SELinux policy version: {}", policyver));
    
    // Check status
    let status = read_file_safe(&selinux_fs.join("status"))
        .unwrap_or_else(|| "unknown".to_string());
    evidence.push(format!("SELinux status:\n{}", status));
    
    // Check loaded policy
    let policy = read_file_safe(&selinux_fs.join("policy"))
        .unwrap_or_else(|| "unknown".to_string());
    evidence.push(format!("Policy loaded: {}", if !policy.trim().is_empty() { "Yes" } else { "No" }));
    
    // Check sestatus if available
    if command_exists("sestatus") {
        if let Ok(output) = std::process::Command::new("sestatus").output() {
            evidence.push(String::from_utf8_lossy(&output.stdout).to_string());
        }
    }
    
    Ok(CheckResult {
        status: if enforcing { CheckStatus::Pass } else { CheckStatus::Fail },
        evidence: Some(evidence.join("\n")),
        metadata: [("enforcing".to_string(), serde_json::json!(enforcing))].into(),
    })
}

fn check_apparmor(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut enabled = false;
    let mut profiles_loaded = 0;
    let mut profiles_enforcing = 0;
    
    // Check if AppArmor module is loaded
    if !Path::new("/sys/module/apparmor").exists() {
        evidence.push("AppArmor kernel module not loaded".to_string());
        return Ok(CheckResult {
            status: CheckStatus::Fail,
            evidence: Some(evidence.join("\n")),
            metadata: [].into(),
        });
    }
    
    enabled = true;
    evidence.push("AppArmor kernel module: loaded".to_string());
    
    // Check profiles
    let profiles_path = Path::new("/sys/kernel/security/apparmor/profiles");
    if profiles_path.exists() {
        if let Ok(content) = std::fs::read_to_string(profiles_path) {
            for line in content.lines() {
                profiles_loaded += 1;
                if line.contains("(enforce)") {
                    profiles_enforcing += 1;
                }
            }
        }
    }
    
    evidence.push(format!("Profiles loaded: {}", profiles_loaded));
    evidence.push(format!("Profiles enforcing: {}", profiles_enforcing));
    evidence.push(format!("Profiles complain: {}", profiles_loaded - profiles_enforcing));
    
    // Check aa-status if available
    if command_exists("aa-status") {
        if let Ok(output) = std::process::Command::new("aa-status").output() {
            evidence.push("aa-status output:".to_string());
            evidence.push(String::from_utf8_lossy(&output.stdout).to_string());
        }
    }
    
    Ok(CheckResult {
        status: if enabled && profiles_enforcing > 0 { CheckStatus::Pass } else if enabled { CheckStatus::Warn } else { CheckStatus::Fail },
        evidence: Some(evidence.join("\n")),
        metadata: [
            ("enabled".to_string(), serde_json::json!(enabled)),
            ("profiles_loaded".to_string(), serde_json::json!(profiles_loaded)),
            ("profiles_enforcing".to_string(), serde_json::json!(profiles_enforcing)),
        ].into(),
    })
}

fn check_landlock(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut supported = false;
    
    // Check kernel config
    if let Some(config) = &ctx.kernel_info.config {
        let landlock_enabled = is_kernel_config_enabled(config, "CONFIG_SECURITY_LANDLOCK");
        evidence.push(format!("CONFIG_SECURITY_LANDLOCK: {}", if landlock_enabled { "y" } else { "n" }));
        supported = landlock_enabled;
    }
    
    // Check if landlock syscall is available
    if let Ok(output) = std::process::Command::new("bash")
        .args(["-c", "grep -i landlock /proc/sys/kernel/ 2>/dev/null || echo 'not found'"])
        .output()
    {
        evidence.push(String::from_utf8_lossy(&output.stdout).to_string());
    }
    
    // Check landlock ABI version
    if let Ok(output) = std::process::Command::new("bash")
        .args(["-c", "cat /sys/kernel/security/landlock/version 2>/dev/null || echo 'not available'"])
        .output()
    {
        let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
        evidence.push(format!("Landlock ABI version: {}", version));
        if version != "not available" {
            supported = true;
        }
    }
    
    // Check for landlock rules in use
    if let Ok(output) = std::process::Command::new("bash")
        .args(["-c", "ls -la /proc/*/attr/current 2>/dev/null | grep -i landlock | head -5"])
        .output()
    {
        let stdout = String::from_utf8_lossy(&output.stdout);
        if !stdout.trim().is_empty() {
            evidence.push("Processes with Landlock restrictions:".to_string());
            evidence.push(stdout.to_string());
        }
    }
    
    Ok(CheckResult {
        status: if supported { CheckStatus::Pass } else { CheckStatus::Warn },
        evidence: Some(evidence.join("\n")),
        metadata: [("supported".to_string(), serde_json::json!(supported))].into(),
    })
}

fn check_seccomp(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut seccomp_used = false;
    
    // Check kernel config
    if let Some(config) = &ctx.kernel_info.config {
        let seccomp_enabled = is_kernel_config_enabled(config, "CONFIG_SECCOMP");
        let seccomp_filter = is_kernel_config_enabled(config, "CONFIG_SECCOMP_FILTER");
        evidence.push(format!("CONFIG_SECCOMP: {}", if seccomp_enabled { "y" } else { "n" }));
        evidence.push(format!("CONFIG_SECCOMP_FILTER: {}", if seccomp_filter { "y" } else { "n" }));
    }
    
    // Check seccomp status for critical processes
    let critical_processes = ["systemd", "sshd", "docker", "containerd", "crio", "podman"];
    for proc_name in &critical_processes {
        if let Ok(output) = std::process::Command::new("pgrep")
            .args([proc_name])
            .output()
        {
            let pids = String::from_utf8_lossy(&output.stdout);
            for pid in pids.trim().split_whitespace() {
                let status_path = format!("/proc/{}/status", pid);
                if let Ok(status) = std::fs::read_to_string(&status_path) {
                    for line in status.lines() {
                        if line.starts_with("Seccomp:") {
                            let mode = line.split_whitespace().nth(1).unwrap_or("unknown");
                            evidence.push(format!("{} (PID {}): Seccomp mode {}", proc_name, pid, mode));
                            if mode != "0" && mode != "disabled" {
                                seccomp_used = true;
                            }
                        }
                    }
                }
            }
        }
    }
    
    // Check for seccomp profiles in use
    if command_exists("scmp_sys_resolver") {
        evidence.push("libseccomp tools available".to_string());
    }
    
    Ok(CheckResult {
        status: if seccomp_used { CheckStatus::Pass } else { CheckStatus::Warn },
        evidence: Some(evidence.join("\n")),
        metadata: [("seccomp_used".to_string(), serde_json::json!(seccomp_used))].into(),
    })
}

fn check_pkeys(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut supported = false;
    
    // Check CPU support
    if let Ok(cpuinfo) = std::fs::read_to_string("/proc/cpuinfo") {
        if cpuinfo.contains(" pku ") || cpuinfo.contains(" ospke ") {
            evidence.push("CPU supports Memory Protection Keys (PKU/OSPKE)".to_string());
            supported = true;
        }
    }
    
    // Check kernel support
    if let Some(config) = &ctx.kernel_info.config {
        let pkey_enabled = is_kernel_config_enabled(config, "CONFIG_X86_INTEL_MEMORY_PROTECTION_KEYS");
        evidence.push(format!("CONFIG_X86_INTEL_MEMORY_PROTECTION_KEYS: {}", if pkey_enabled { "y" } else { "n" }));
        if pkey_enabled {
            supported = true;
        }
    }
    
    // Check if any process uses pkeys
    if let Ok(output) = std::process::Command::new("bash")
        .args(["-c", "grep -r 'pkey' /proc/*/status 2>/dev/null | head -5"])
        .output()
    {
        let stdout = String::from_utf8_lossy(&output.stdout);
        if !stdout.trim().is_empty() {
            evidence.push("Processes using pkeys:".to_string());
            evidence.push(stdout.to_string());
        }
    }
    
    Ok(CheckResult {
        status: if supported { CheckStatus::Pass } else { CheckStatus::Warn },
        evidence: Some(evidence.join("\n")),
        metadata: [("supported".to_string(), serde_json::json!(supported))].into(),
    })
}

fn check_kpti_memory(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut kpti_active = false;
    
    // Check CPU vulnerabilities
    let vuln_dir = Path::new("/sys/devices/system/cpu/vulnerabilities");
    if vuln_dir.exists() {
        if let Ok(entries) = std::fs::read_dir(vuln_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                    if let Ok(content) = std::fs::read_to_string(&path) {
                        let status = content.trim();
                        evidence.push(format!("{}: {}", name, status));
                        if name == "meltdown" && status != "Vulnerable" {
                            kpti_active = true;
                        }
                    }
                }
            }
        }
    }
    
    // Check kernel command line
    if let Some(cmdline) = &ctx.kernel_info.cmdline {
        if cmdline.contains("pti=on") || cmdline.contains("nopti") == false {
            evidence.push("Kernel command line: KPTI likely enabled".to_string());
            kpti_active = true;
        } else if cmdline.contains("nopti") {
            evidence.push("Kernel command line: KPTI disabled (nopti)".to_string());
            kpti_active = false;
        }
    }
    
    // Check config
    if let Some(config) = &ctx.kernel_info.config {
        let pti_config = is_kernel_config_enabled(config, "CONFIG_PAGE_TABLE_ISOLATION");
        evidence.push(format!("CONFIG_PAGE_TABLE_ISOLATION: {}", if pti_config { "y" } else { "n" }));
    }
    
    Ok(CheckResult {
        status: if kpti_active { CheckStatus::Pass } else { CheckStatus::Fail },
        evidence: Some(evidence.join("\n")),
        metadata: [("kpti_active".to_string(), serde_json::json!(kpti_active))].into(),
    })
}

fn check_spectre_meltdown(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut all_mitigated = true;
    
    let vuln_dir = Path::new("/sys/devices/system/cpu/vulnerabilities");
    if !vuln_dir.exists() {
        evidence.push("CPU vulnerability information not available".to_string());
        return Ok(CheckResult {
            status: CheckStatus::Warn,
            evidence: Some(evidence.join("\n")),
            metadata: [].into(),
        });
    }
    
    let vulnerabilities = [
        ("meltdown", "Meltdown (CVE-2017-5754)"),
        ("spectre_v1", "Spectre v1 (CVE-2017-5753)"),
        ("spectre_v2", "Spectre v2 (CVE-2017-5715)"),
        ("spec_store_bypass", "Speculative Store Bypass (CVE-2018-3639)"),
        ("l1tf", "L1TF/Foreshadow (CVE-2018-3646)"),
        ("mds", "MDS (CVE-2018-12130)"),
        ("tsx_async_abort", "TAA (CVE-2019-11135)"),
        ("itlb_multihit", "iTLB Multihit (CVE-2018-12207)"),
        ("srbds", "SRBDS (CVE-2020-0543)"),
        ("mmio_stale_data", "MMIO Stale Data"),
        ("retbleed", "Retbleed"),
        ("spec_rstack_overflow", "Speculative Return Stack Overflow"),
    ];
    
    for (vuln_file, vuln_name) in &vulnerabilities {
        let path = vuln_dir.join(vuln_file);
        if path.exists() {
            if let Ok(content) = std::fs::read_to_string(&path) {
                let status = content.trim();
                let mitigated = status != "Vulnerable";
                evidence.push(format!("{}: {} [{}]", vuln_name, status, if mitigated { "MITIGATED" } else { "VULNERABLE" }));
                if !mitigated {
                    all_mitigated = false;
                }
            }
        } else {
            evidence.push(format!("{}: Not applicable or not exposed", vuln_name));
        }
    }
    
    // Check for specific mitigations in kernel config
    if let Some(config) = &ctx.kernel_info.config {
        let mitigations = [
            ("CONFIG_RETPOLINE", "Retpoline"),
            ("CONFIG_DEBUG_PAGEALLOC", "Page Alloc Debug"),
            ("CONFIG_HARDENED_USERCOPY", "Hardened Usercopy"),
            ("CONFIG_FORTIFY_SOURCE", "Fortify Source"),
            ("CONFIG_STACKPROTECTOR_STRONG", "Stack Protector Strong"),
            ("CONFIG_REFCOUNT_FULL", "Refcount Full"),
        ];
        
        for (config_opt, name) in &mitigations {
            let enabled = is_kernel_config_enabled(config, config_opt);
            evidence.push(format!("{}: {}", name, if enabled { "Enabled" } else { "Disabled" }));
        }
    }
    
    Ok(CheckResult {
        status: if all_mitigated { CheckStatus::Pass } else { CheckStatus::Fail },
        evidence: Some(evidence.join("\n")),
        metadata: [("all_mitigated".to_string(), serde_json::json!(all_mitigated))].into(),
    })
}

fn check_user_namespaces(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    
    // Check kernel.unprivileged_userns_clone
    let userns_clone = read_file_safe(Path::new("/proc/sys/kernel/unprivileged_userns_clone"))
        .unwrap_or_else(|| "unknown".to_string())
        .trim()
        .to_string();
    evidence.push(format!("kernel.unprivileged_userns_clone = {}", userns_clone));
    
    // Check user.max_user_namespaces
    let max_userns = read_file_safe(Path::new("/proc/sys/user/max_user_namespaces"))
        .unwrap_or_else(|| "unknown".to_string())
        .trim()
        .to_string();
    evidence.push(format!("user.max_user_namespaces = {}", max_userns));
    
    // Check if user namespaces are enabled in kernel
    if let Some(config) = &ctx.kernel_info.config {
        let userns_enabled = is_kernel_config_enabled(config, "CONFIG_USER_NS");
        evidence.push(format!("CONFIG_USER_NS: {}", if userns_enabled { "y" } else { "n" }));
    }
    
    // Test if unprivileged user namespace creation works
    let test_works = if let Ok(output) = std::process::Command::new("unshare")
        .args(["-U", "-r", "--", "true"])
        .output()
    {
        output.status.success()
    } else {
        false
    };
    evidence.push(format!("Unprivileged user namespace test: {}", if test_works { "Works" } else { "Blocked/Failed" }));
    
    Ok(CheckResult {
        status: if userns_clone == "0" || max_userns == "0" { CheckStatus::Pass } else { CheckStatus::Warn },
        evidence: Some(evidence.join("\n")),
        metadata: [
            ("unprivileged_userns_clone".to_string(), serde_json::json!(userns_clone)),
            ("max_user_namespaces".to_string(), serde_json::json!(max_userns)),
            ("test_works".to_string(), serde_json::json!(test_works)),
        ].into(),
    })
}

fn check_mmap_min_addr(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    
    let mmap_min_addr = read_file_safe(Path::new("/proc/sys/vm/mmap_min_addr"))
        .unwrap_or_else(|| "unknown".to_string())
        .trim()
        .to_string();
    evidence.push(format!("vm.mmap_min_addr = {}", mmap_min_addr));
    
    let value = mmap_min_addr.parse::<u64>().unwrap_or(0);
    let recommended = 65536; // 64KB
    
    let status = if value >= recommended {
        CheckStatus::Pass
    } else if value > 0 {
        CheckStatus::Warn
    } else {
        CheckStatus::Fail
    };
    
    evidence.push(format!("Recommended: >= {}", recommended));
    evidence.push(format!("Status: {}", if value >= recommended { "OK" } else { "TOO LOW" }));
    
    Ok(CheckResult {
        status,
        evidence: Some(evidence.join("\n")),
        metadata: [
            ("value".to_string(), serde_json::json!(value)),
            ("recommended".to_string(), serde_json::json!(recommended)),
        ].into(),
    })
}

fn check_cpu_memory_protection(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut features = std::collections::HashMap::new();
    
    if let Ok(cpuinfo) = std::fs::read_to_string("/proc/cpuinfo") {
        let flags_line = cpuinfo.lines().find(|l| l.starts_with("flags")).unwrap_or("");
        let flags: Vec<&str> = flags_line.split_whitespace().skip(1).collect();
        
        let cpu_features = [
            ("smep", "SMEP (Supervisor Mode Execution Prevention)"),
            ("smap", "SMAP (Supervisor Mode Access Prevention)"),
            ("umip", "UMIP (User Mode Instruction Prevention)"),
            ("fxsr", "FXSAVE/FXRSTOR"),
            ("xsave", "XSAVE/XRSTOR"),
            ("xsaveopt", "XSAVEOPT"),
            ("xsavec", "XSAVEC"),
            ("xsaves", "XSAVES"),
            ("pku", "PKU (Protection Keys for Userspace)"),
            ("ospke", "OSPKE (OS Protection Keys Enable)"),
            ("rdpid", "RDPID (Read Processor ID)"),
            ("cet", "CET (Control-flow Enforcement Technology)"),
            ("shstk", "SHSTK (Shadow Stack)"),
            ("ibt", "IBT (Indirect Branch Tracking)"),
        ];
        
        for (flag, name) in &cpu_features {
            let supported = flags.contains(flag);
            evidence.push(format!("{}: {}", name, if supported { "Supported" } else { "Not supported" }));
            features.insert(flag.to_string(), supported);
        }
    }
    
    // Check kernel usage of these features
    if let Some(config) = &ctx.kernel_info.config {
        let kernel_features = [
            ("CONFIG_X86_SMEP", "SMEP"),
            ("CONFIG_X86_SMAP", "SMAP"),
            ("CONFIG_X86_UMIP", "UMIP"),
            ("CONFIG_X86_INTEL_MEMORY_PROTECTION_KEYS", "PKU"),
            ("CONFIG_X86_CET", "CET"),
        ];
        
        for (config_opt, name) in &kernel_features {
            let enabled = is_kernel_config_enabled(config, config_opt);
            evidence.push(format!("Kernel {}: {}", name, if enabled { "Enabled" } else { "Disabled" }));
        }
    }
    
    Ok(CheckResult {
        status: CheckStatus::Pass, // Informational
        evidence: Some(evidence.join("\n")),
        metadata: [("features".to_string(), serde_json::json!(features))].into(),
    })
}

fn check_memory_encryption(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut supported = false;
    
    // Check CPU support
    if let Ok(cpuinfo) = std::fs::read_to_string("/proc/cpuinfo") {
        let flags_line = cpuinfo.lines().find(|l| l.starts_with("flags")).unwrap_or("");
        
        if flags_line.contains(" sme ") || flags_line.contains(" sev ") {
            evidence.push("AMD SME/SEV supported".to_string());
            supported = true;
        }
        if flags_line.contains(" tme ") || flags_line.contains(" mktme ") {
            evidence.push("Intel TME/MKTME supported".to_string());
            supported = true;
        }
    }
    
    // Check kernel config
    if let Some(config) = &ctx.kernel_info.config {
        let encryption_configs = [
            ("CONFIG_AMD_MEM_ENCRYPT", "AMD Memory Encryption (SME)"),
            ("CONFIG_AMD_SEV", "AMD SEV"),
            ("CONFIG_INTEL_TME", "Intel TME"),
            ("CONFIG_INTEL_MKTME", "Intel MKTME"),
        ];
        
        for (config_opt, name) in &encryption_configs {
            let enabled = is_kernel_config_enabled(config, config_opt);
            evidence.push(format!("{}: {}", name, if enabled { "Enabled" } else { "Disabled" }));
            if enabled { supported = true; }
        }
    }
    
    // Check if active
    if let Ok(output) = std::process::Command::new("dmesg")
        .args(["|", "grep", "-i", "memory encryption\\|sme\\|sev\\|tme\\|mktme"])
        .output()
    {
        let stdout = String::from_utf8_lossy(&output.stdout);
        if !stdout.trim().is_empty() {
            evidence.push("Kernel memory encryption messages:".to_string());
            evidence.push(stdout.to_string());
        }
    }
    
    Ok(CheckResult {
        status: if supported { CheckStatus::Pass } else { CheckStatus::Warn },
        evidence: Some(evidence.join("\n")),
        metadata: [("supported".to_string(), serde_json::json!(supported))].into(),
    })
}

fn check_slab_hardening(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut hardened = false;
    
    if let Some(config) = &ctx.kernel_info.config {
        let slab_configs = [
            ("CONFIG_SLAB_FREELIST_HARDENED", "Freelist Hardening"),
            ("CONFIG_SLAB_FREELIST_RANDOM", "Freelist Randomization"),
            ("CONFIG_SLAB_HARDENING", "SLAB Hardening"),
            ("CONFIG_DEBUG_SLAB", "SLAB Debug"),
            ("CONFIG_SLUB_DEBUG", "SLUB Debug"),
            ("CONFIG_SLUB_CPU_PARTIAL", "SLUB CPU Partial"),
            ("CONFIG_HARDENED_USERCOPY", "Hardened Usercopy (also affects slab)"),
        ];
        
        for (config_opt, name) in &slab_configs {
            let enabled = is_kernel_config_enabled(config, config_opt);
            evidence.push(format!("{}: {}", name, if enabled { "Enabled" } else { "Disabled" }));
            if enabled { hardened = true; }
        }
    }
    
    // Check slabinfo for runtime info
    if Path::new("/proc/slabinfo").exists() {
        if let Ok(slabinfo) = std::fs::read_to_string("/proc/slabinfo") {
            let lines: Vec<&str> = slabinfo.lines().collect();
            if lines.len() > 1 {
                evidence.push(format!("SLAB caches: {}", lines.len() - 1));
            }
        }
    }
    
    Ok(CheckResult {
        status: if hardened { CheckStatus::Pass } else { CheckStatus::Warn },
        evidence: Some(evidence.join("\n")),
        metadata: [("hardened".to_string(), serde_json::json!(hardened))].into(),
    })
}