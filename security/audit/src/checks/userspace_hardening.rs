use crate::common::types::*;
use crate::common::utils::*;
use crate::common::error::*;
use anyhow::Result;
use std::path::Path;
#[cfg(unix)]
use std::os::unix::fs::MetadataExt;

/// Register all userspace hardening checks
pub fn register_checks(checks: &mut Vec<Check>) {
    checks.extend(vec![
        Check {
            id: "UH-001".to_string(),
            name: "PIE (Position Independent Executable)".to_string(),
            category: CheckCategory::UserspaceHardening,
            severity: Severity::High,
            description: "Verifies that system binaries are compiled as Position Independent Executables".to_string(),
            references: vec![
                Reference {
                    title: "PIE Documentation".to_string(),
                    url: "https://gcc.gnu.org/onlinedocs/gcc/Code-Gen-Options.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.2.1".to_string(),
                    title: "Ensure PIE is enabled for all binaries".to_string(),
                },
            ],
            run: check_pie,
        },
        Check {
            id: "UH-002".to_string(),
            name: "RELRO (Read-Only Relocations)".to_string(),
            category: CheckCategory::UserspaceHardening,
            severity: Severity::High,
            description: "Checks for full RELRO protection on system binaries".to_string(),
            references: vec![
                Reference {
                    title: "RELRO Documentation".to_string(),
                    url: "https://www.redhat.com/en/blog/hardening-elf-binaries-using-relro-and-bind-now".to_string(),
                    source: ReferenceSource::Vendor,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.2.2".to_string(),
                    title: "Ensure RELRO is enabled".to_string(),
                },
            ],
            run: check_relro,
        },
        Check {
            id: "UH-003".to_string(),
            name: "FORTIFY_SOURCE".to_string(),
            category: CheckCategory::UserspaceHardening,
            severity: Severity::High,
            description: "Verifies FORTIFY_SOURCE is enabled for userspace compilation".to_string(),
            references: vec![
                Reference {
                    title: "FORTIFY_SOURCE Documentation".to_string(),
                    url: "https://gcc.gnu.org/onlinedocs/gcc/Instrumentation-Options.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.2.3".to_string(),
                    title: "Ensure FORTIFY_SOURCE is enabled".to_string(),
                },
            ],
            run: check_fortify_source_userspace,
        },
        Check {
            id: "UH-004".to_string(),
            name: "Stack Protector (SSP)".to_string(),
            category: CheckCategory::UserspaceHardening,
            severity: Severity::High,
            description: "Checks for stack smashing protector in userspace binaries".to_string(),
            references: vec![
                Reference {
                    title: "Stack Smashing Protector Documentation".to_string(),
                    url: "https://gcc.gnu.org/onlinedocs/gcc/Instrumentation-Options.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.2.4".to_string(),
                    title: "Ensure stack protector is enabled".to_string(),
                },
            ],
            run: check_stack_protector,
        },
        Check {
            id: "UH-005".to_string(),
            name: "CET (Control-flow Enforcement Technology)".to_string(),
            category: CheckCategory::UserspaceHardening,
            severity: Severity::Medium,
            description: "Verifies Intel CET support (SHSTK and IBT) in binaries and kernel".to_string(),
            references: vec![
                Reference {
                    title: "Intel CET Documentation".to_string(),
                    url: "https://www.intel.com/content/www/us/en/developer/articles/technical/intel-cet.html".to_string(),
                    source: ReferenceSource::Vendor,
                },
            ],
            compliance_refs: vec![],
            run: check_cet,
        },
        Check {
            id: "UH-006".to_string(),
            name: "BIND_NOW".to_string(),
            category: CheckCategory::UserspaceHardening,
            severity: Severity::Medium,
            description: "Verifies BIND_NOW (lazy binding disabled) for faster and more secure symbol resolution".to_string(),
            references: vec![
                Reference {
                    title: "BIND_NOW Documentation".to_string(),
                    url: "https://man7.org/linux/man-pages/man1/ld.1.html".to_string(),
                    source: ReferenceSource::ManPage,
                },
            ],
            compliance_refs: vec![],
            run: check_bind_now,
        },
        Check {
            id: "UH-007".to_string(),
            name: "NX (No-Execute) Bit".to_string(),
            category: CheckCategory::UserspaceHardening,
            severity: Severity::Critical,
            description: "Verifies NX bit is enabled and enforced for stack and heap".to_string(),
            references: vec![
                Reference {
                    title: "NX Bit Documentation".to_string(),
                    url: "https://www.kernel.org/doc/html/latest/x86/x86_64/mm.html".to_string(),
                    source: ReferenceSource::KernelDoc,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.2.5".to_string(),
                    title: "Ensure NX bit is enabled".to_string(),
                },
            ],
            run: check_nx_bit,
        },
        Check {
            id: "UH-008".to_string(),
            name: "ASLR (Address Space Layout Randomization)".to_string(),
            category: CheckCategory::UserspaceHardening,
            severity: Severity::Critical,
            description: "Verifies ASLR is enabled and configured for maximum entropy".to_string(),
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
                    control_id: "3.2.6".to_string(),
                    title: "Ensure ASLR is enabled".to_string(),
                },
            ],
            run: check_aslr,
        },
        Check {
            id: "UH-009".to_string(),
            name: "Hardened Memory Allocator".to_string(),
            category: CheckCategory::UserspaceHardening,
            severity: Severity::Medium,
            description: "Checks for hardened malloc implementations (hardened_malloc, jemalloc, mimalloc)".to_string(),
            references: vec![
                Reference {
                    title: "hardened_malloc Documentation".to_string(),
                    url: "https://github.com/GrapheneOS/hardened_malloc".to_string(),
                    source: ReferenceSource::Other,
                },
            ],
            compliance_refs: vec![],
            run: check_hardened_allocator,
        },
        Check {
            id: "UH-010".to_string(),
            name: "Binary Hardening Summary".to_string(),
            category: CheckCategory::UserspaceHardening,
            severity: Severity::High,
            description: "Performs comprehensive binary hardening analysis using checksec".to_string(),
            references: vec![
                Reference {
                    title: "checksec Documentation".to_string(),
                    url: "https://github.com/slimm609/checksec.sh".to_string(),
                    source: ReferenceSource::Other,
                },
            ],
            compliance_refs: vec![
                ComplianceRef {
                    framework: ComplianceFramework::Cis,
                    control_id: "3.2.7".to_string(),
                    title: "Ensure binary hardening is applied".to_string(),
                },
            ],
            run: check_binary_hardening_summary,
        },
    ]);
}

fn check_pie(ctx: &mut AuditContext) -> Result<CheckResult> {
    let critical_binaries = [
        "/bin/bash", "/bin/sh", "/usr/bin/sudo", "/usr/bin/su",
        "/usr/bin/sshd", "/usr/bin/systemd", "/usr/bin/polkitd",
    ];
    
    let mut results = Vec::new();
    let mut all_pie = true;
    
    for binary in &critical_binaries {
        if Path::new(binary).exists() {
            let is_pie = check_binary_pie(binary);
            results.push(format!("{}: {}", binary, if is_pie { "PIE" } else { "NOT PIE" }));
            if !is_pie {
                all_pie = false;
            }
        }
    }
    
    // Also check random sample of binaries (Unix only)
    #[cfg(unix)]
    {
        let sample_results = check_pie_sample();
        results.extend(sample_results);
    }
    
    Ok(CheckResult {
        status: if all_pie { CheckStatus::Pass } else { CheckStatus::Fail },
        evidence: Some(results.join("\n")),
        metadata: [("all_pie".to_string(), serde_json::json!(all_pie))].into(),
    })
}

fn check_binary_pie(binary: &str) -> bool {
    // Use readelf to check for PIE
    if let Ok(output) = std::process::Command::new("readelf")
        .args(["-h", binary])
        .output()
    {
        let stdout = String::from_utf8_lossy(&output.stdout);
        return stdout.contains("Type:") && stdout.contains("DYN");
    }
    false
}

#[cfg(unix)]
fn check_pie_sample() -> Vec<String> {
    // Unix implementation
    let mut results = Vec::new();
    let dirs = ["/bin", "/usr/bin", "/sbin", "/usr/sbin"];
    
    for dir in &dirs {
        if let Ok(entries) = std::fs::read_dir(dir) {
            let mut count = 0;
            for entry in entries.flatten() {
                if count >= 10 { break; }
                let path = entry.path();
                if path.is_file() {
                    if let Ok(metadata) = path.metadata() {
                        #[cfg(unix)]
                        {
                            use std::os::unix::fs::MetadataExt;
                            if metadata.permissions().mode() & 0o111 != 0 {
                                let is_pie = check_binary_pie(&path.to_string_lossy());
                                results.push(format!("{}: {}", path.display(), if is_pie { "PIE" } else { "NOT PIE" }));
                                count += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    
    results
}

#[cfg(not(unix))]
fn check_pie_sample() -> Vec<String> {
    // Non-Unix implementation - return empty
    Vec::new()
}

fn check_relro(ctx: &mut AuditContext) -> Result<CheckResult> {
    let critical_binaries = [
        "/bin/bash", "/bin/sh", "/usr/bin/sudo", "/usr/bin/sshd",
    ];
    
    let mut results = Vec::new();
    let mut all_full_relro = true;
    
    for binary in &critical_binaries {
        if Path::new(binary).exists() {
            let relro_status = check_binary_relro(binary);
            results.push(format!("{}: {}", binary, relro_status));
            if relro_status != "Full RELRO" {
                all_full_relro = false;
            }
        }
    }
    
    Ok(CheckResult {
        status: if all_full_relro { CheckStatus::Pass } else { CheckStatus::Fail },
        evidence: Some(results.join("\n")),
        metadata: [("all_full_relro".to_string(), serde_json::json!(all_full_relro))].into(),
    })
}

fn check_binary_relro(binary: &str) -> String {
    if let Ok(output) = std::process::Command::new("readelf")
        .args(["-l", binary])
        .output()
    {
        let stdout = String::from_utf8_lossy(&output.stdout);
        if stdout.contains("GNU_RELRO") && stdout.contains("BIND_NOW") {
            return "Full RELRO".to_string();
        } else if stdout.contains("GNU_RELRO") {
            return "Partial RELRO".to_string();
        }
    }
    "No RELRO".to_string()
}

fn check_fortify_source_userspace(ctx: &mut AuditContext) -> Result<CheckResult> {
    // Check compiler flags used for system build
    let mut evidence = Vec::new();
    let mut fortified = false;
    
    // Check if gcc was built with fortify
    if let Ok(output) = std::process::Command::new("gcc")
        .args(["-v"])
        .output()
    {
        let stderr = String::from_utf8_lossy(&output.stderr);
        if stderr.contains("--enable-default-fortify-source") || stderr.contains("_FORTIFY_SOURCE") {
            fortified = true;
            evidence.push("GCC built with FORTIFY_SOURCE support".to_string());
        }
    }
    
    // Check common binaries for fortify symbols
    let test_binaries = ["/bin/bash", "/usr/bin/curl", "/usr/bin/wget"];
    for binary in &test_binaries {
        if Path::new(binary).exists() {
            if check_binary_fortify(binary) {
                evidence.push(format!("{}: FORTIFY_SOURCE detected", binary));
                fortified = true;
            }
        }
    }
    
    // Check /etc/rpm/macros or similar for build flags
    if let Ok(content) = std::fs::read_to_string("/etc/rpm/macros") {
        if content.contains("_FORTIFY_SOURCE") {
            evidence.push("RPM macros contain _FORTIFY_SOURCE".to_string());
            fortified = true;
        }
    }
    
    Ok(CheckResult {
        status: if fortified { CheckStatus::Pass } else { CheckStatus::Warn },
        evidence: Some(evidence.join("\n")),
        metadata: [("fortified".to_string(), serde_json::json!(fortified))].into(),
    })
}

fn check_binary_fortify(binary: &str) -> bool {
    if let Ok(output) = std::process::Command::new("objdump")
        .args(["-T", binary])
        .output()
    {
        let stdout = String::from_utf8_lossy(&output.stdout);
        return stdout.contains("__stack_chk_fail") || stdout.contains("_FORTIFY_SOURCE");
    }
    false
}

fn check_stack_protector(ctx: &mut AuditContext) -> Result<CheckResult> {
    let critical_binaries = [
        "/bin/bash", "/bin/sh", "/usr/bin/sudo", "/usr/bin/sshd",
    ];
    
    let mut results = Vec::new();
    let mut all_protected = true;
    
    for binary in &critical_binaries {
        if Path::new(binary).exists() {
            let has_ssp = check_binary_ssp(binary);
            results.push(format!("{}: {}", binary, if has_ssp { "SSP" } else { "NO SSP" }));
            if !has_ssp {
                all_protected = false;
            }
        }
    }
    
    Ok(CheckResult {
        status: if all_protected { CheckStatus::Pass } else { CheckStatus::Fail },
        evidence: Some(results.join("\n")),
        metadata: [("all_protected".to_string(), serde_json::json!(all_protected))].into(),
    })
}

fn check_binary_ssp(binary: &str) -> bool {
    if let Ok(output) = std::process::Command::new("objdump")
        .args(["-T", binary])
        .output()
    {
        let stdout = String::from_utf8_lossy(&output.stdout);
        return stdout.contains("__stack_chk_fail");
    }
    false
}

fn check_cet(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut cet_supported = false;
    
    // Check CPU support
    if let Ok(cpuinfo) = std::fs::read_to_string("/proc/cpuinfo") {
        if cpuinfo.contains("cet") || cpuinfo.contains("shstk") || cpuinfo.contains("ibt") {
            evidence.push("CPU supports CET".to_string());
            cet_supported = true;
        }
    }
    
    // Check kernel support
    if let Ok(output) = std::process::Command::new("dmesg")
        .args(["|", "grep", "-i", "cet"])
        .output()
    {
        let stdout = String::from_utf8_lossy(&output.stdout);
        if stdout.contains("CET") || stdout.contains("SHSTK") || stdout.contains("IBT") {
            evidence.push("Kernel CET support detected".to_string());
        }
    }
    
    // Check binary support (GCC 8+ with -fcf-protection)
    let test_binary = "/bin/bash";
    if Path::new(test_binary).exists() {
        if check_binary_cet(test_binary) {
            evidence.push("Binary CET support detected".to_string());
        }
    }
    
    Ok(CheckResult {
        status: if cet_supported { CheckStatus::Pass } else { CheckStatus::Warn },
        evidence: Some(evidence.join("\n")),
        metadata: [("cpu_support".to_string(), serde_json::json!(cet_supported))].into(),
    })
}

fn check_binary_cet(binary: &str) -> bool {
    if let Ok(output) = std::process::Command::new("readelf")
        .args(["-n", binary])
        .output()
    {
        let stdout = String::from_utf8_lossy(&output.stdout);
        return stdout.contains("CET") || stdout.contains("SHSTK") || stdout.contains("IBT");
    }
    false
}

fn check_bind_now(ctx: &mut AuditContext) -> Result<CheckResult> {
    let critical_binaries = [
        "/bin/bash", "/bin/sh", "/usr/bin/sudo", "/usr/bin/sshd",
    ];
    
    let mut results = Vec::new();
    let mut all_bind_now = true;
    
    for binary in &critical_binaries {
        if Path::new(binary).exists() {
            let has_bind_now = check_binary_bind_now(binary);
            results.push(format!("{}: {}", binary, if has_bind_now { "BIND_NOW" } else { "LAZY" }));
            if !has_bind_now {
                all_bind_now = false;
            }
        }
    }
    
    Ok(CheckResult {
        status: if all_bind_now { CheckStatus::Pass } else { CheckStatus::Warn },
        evidence: Some(results.join("\n")),
        metadata: [("all_bind_now".to_string(), serde_json::json!(all_bind_now))].into(),
    })
}

fn check_binary_bind_now(binary: &str) -> bool {
    if let Ok(output) = std::process::Command::new("readelf")
        .args(["-d", binary])
        .output()
    {
        let stdout = String::from_utf8_lossy(&output.stdout);
        return stdout.contains("BIND_NOW") || stdout.contains("FLAGS_1") && stdout.contains("0x8000000");
    }
    false
}

fn check_nx_bit(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut nx_enabled = false;
    
    // Check CPU support
    if let Ok(cpuinfo) = std::fs::read_to_string("/proc/cpuinfo") {
        if cpuinfo.contains(" nx ") || cpuinfo.contains(" xd ") {
            evidence.push("CPU supports NX/XD bit".to_string());
            nx_enabled = true;
        }
    }
    
    // Check kernel enforcement
    if let Ok(output) = std::process::Command::new("dmesg")
        .args(["|", "grep", "-i", "nx"])
        .output()
    {
        let stdout = String::from_utf8_lossy(&output.stdout);
        if stdout.contains("NX") && (stdout.contains("enabled") || stdout.contains("active")) {
            evidence.push("Kernel NX protection active".to_string());
        }
    }
    
    // Check /proc/cpuinfo for NX
    if let Ok(cpuinfo) = std::fs::read_to_string("/proc/cpuinfo") {
        for line in cpuinfo.lines() {
            if line.starts_with("flags") && (line.contains(" nx ") || line.contains(" xd ")) {
                nx_enabled = true;
                break;
            }
        }
    }
    
    // Check executable stack on binaries
    let mut exec_stack_count = 0;
    let test_binaries = ["/bin/bash", "/usr/bin/curl", "/usr/bin/wget", "/usr/bin/ssh"];
    for binary in &test_binaries {
        if Path::new(binary).exists() {
            if check_binary_exec_stack(binary) {
                exec_stack_count += 1;
                evidence.push(format!("WARNING: {} has executable stack", binary));
            }
        }
    }
    
    Ok(CheckResult {
        status: if nx_enabled && exec_stack_count == 0 { CheckStatus::Pass } else if nx_enabled { CheckStatus::Warn } else { CheckStatus::Fail },
        evidence: Some(evidence.join("\n")),
        metadata: [
            ("nx_enabled".to_string(), serde_json::json!(nx_enabled)),
            ("exec_stack_binaries".to_string(), serde_json::json!(exec_stack_count)),
        ].into(),
    })
}

fn check_binary_exec_stack(binary: &str) -> bool {
    if let Ok(output) = std::process::Command::new("readelf")
        .args(["-l", binary])
        .output()
    {
        let stdout = String::from_utf8_lossy(&output.stdout);
        // Check for GNU_STACK with RWE permissions
        for line in stdout.lines() {
            if line.contains("GNU_STACK") && line.contains("RWE") {
                return true;
            }
        }
    }
    false
}

fn check_aslr(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    
    // Check kernel.randomize_va_space
    let va_space = read_file_safe(Path::new("/proc/sys/kernel/randomize_va_space"))
        .unwrap_or_else(|| "unknown".to_string())
        .trim()
        .to_string();
    
    evidence.push(format!("kernel.randomize_va_space = {}", va_space));
    
    let aslr_level = match va_space.as_str() {
        "0" => "Disabled",
        "1" => "Conservative (mmap/stack/VDSO)",
        "2" => "Full (mmap/stack/VDSO/heap/brk)",
        _ => "Unknown",
    };
    
    evidence.push(format!("ASLR Level: {}", aslr_level));
    
    // Check entropy settings
    let mmap_rnd_bits = read_file_safe(Path::new("/proc/sys/vm/mmap_rnd_bits"))
        .unwrap_or_else(|| "unknown".to_string())
        .trim()
        .to_string();
    evidence.push(format!("vm.mmap_rnd_bits = {}", mmap_rnd_bits));
    
    let mmap_rnd_compat_bits = read_file_safe(Path::new("/proc/sys/vm/mmap_rnd_compat_bits"))
        .unwrap_or_else(|| "unknown".to_string())
        .trim()
        .to_string();
    evidence.push(format!("vm.mmap_rnd_compat_bits = {}", mmap_rnd_compat_bits));
    
    // Test ASLR effectiveness
    let aslr_effective = test_aslr_effectiveness();
    evidence.push(format!("ASLR effectiveness test: {}", if aslr_effective { "PASS" } else { "FAIL" }));
    
    Ok(CheckResult {
        status: if va_space == "2" && aslr_effective { CheckStatus::Pass } else if va_space == "1" { CheckStatus::Warn } else { CheckStatus::Fail },
        evidence: Some(evidence.join("\n")),
        metadata: [
            ("va_space".to_string(), serde_json::json!(va_space)),
            ("mmap_rnd_bits".to_string(), serde_json::json!(mmap_rnd_bits)),
            ("effective".to_string(), serde_json::json!(aslr_effective)),
        ].into(),
    })
}

fn test_aslr_effectiveness() -> bool {
    // Run a simple test to check if addresses are randomized
    let mut addresses = Vec::new();
    
    for _ in 0..5 {
        if let Ok(output) = std::process::Command::new("bash")
            .args(["-c", "cat /proc/self/maps | head -1 | cut -d'-' -f1"])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if let Ok(addr) = u64::from_str_radix(&stdout, 16) {
                addresses.push(addr);
            }
        }
    }
    
    // Check if addresses differ (basic ASLR test)
    addresses.windows(2).any(|w| w[0] != w[1])
}

fn check_hardened_allocator(ctx: &mut AuditContext) -> Result<CheckResult> {
    let mut evidence = Vec::new();
    let mut found = false;
    
    // Check for hardened_malloc
    if command_exists("hardened_malloc") || Path::new("/usr/lib/libhardened_malloc.so").exists() {
        evidence.push("hardened_malloc found".to_string());
        found = true;
    }
    
    // Check for jemalloc
    if Path::new("/usr/lib/libjemalloc.so").exists() || Path::new("/usr/lib/libjemalloc.so.2").exists() {
        evidence.push("jemalloc found".to_string());
        found = true;
    }
    
    // Check for mimalloc
    if Path::new("/usr/lib/libmimalloc.so").exists() || Path::new("/usr/lib/libmimalloc.so.2").exists() {
        evidence.push("mimalloc found".to_string());
        found = true;
    }
    
    // Check malloc implementation via /proc/self/maps or LD_PRELOAD
    if let Ok(maps) = std::fs::read_to_string("/proc/self/maps") {
        if maps.contains("hardened_malloc") || maps.contains("jemalloc") || maps.contains("mimalloc") {
            evidence.push("Hardened allocator detected in current process".to_string());
            found = true;
        }
    }
    
    // Check environment
    if let Ok(ld_preload) = std::env::var("LD_PRELOAD") {
        if ld_preload.contains("hardened_malloc") || ld_preload.contains("jemalloc") || ld_preload.contains("mimalloc") {
            evidence.push(format!("LD_PRELOAD contains hardened allocator: {}", ld_preload));
            found = true;
        }
    }
    
    Ok(CheckResult {
        status: if found { CheckStatus::Pass } else { CheckStatus::Warn },
        evidence: Some(if evidence.is_empty() { "No hardened allocator detected".to_string() } else { evidence.join("\n") }),
        metadata: [("found".to_string(), serde_json::json!(found))].into(),
    })
}

fn check_binary_hardening_summary(ctx: &mut AuditContext) -> Result<CheckResult> {
    // Try to use checksec if available
    if command_exists("checksec") {
        if let Ok(output) = std::process::Command::new("checksec")
            .args(["--proc-all"])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            return Ok(CheckResult {
                status: CheckStatus::Pass,
                evidence: Some(stdout.to_string()),
                metadata: [("tool".to_string(), serde_json::json!("checksec"))].into(),
            });
        }
    }
    
    // Fallback: manual check of key binaries
    let binaries = [
        "/bin/bash", "/bin/sh", "/usr/bin/sudo", "/usr/bin/su",
        "/usr/bin/sshd", "/usr/bin/systemd", "/usr/bin/polkitd",
        "/usr/bin/curl", "/usr/bin/wget", "/usr/bin/ssh",
    ];
    
    let mut results = Vec::new();
    let mut pass_count = 0;
    let mut total = 0;
    
    for binary in &binaries {
        if Path::new(binary).exists() {
            total += 1;
            let mut hardening = Vec::new();
            
            if check_binary_pie(binary) { hardening.push("PIE"); }
            if check_binary_relro(binary) == "Full RELRO" { hardening.push("Full RELRO"); }
            if check_binary_ssp(binary) { hardening.push("SSP"); }
            if check_binary_bind_now(binary) { hardening.push("BIND_NOW"); }
            if !check_binary_exec_stack(binary) { hardening.push("NX"); }
            
            if hardening.len() >= 4 {
                pass_count += 1;
            }
            
            results.push(format!("{}: [{}]", binary, hardening.join(", ")));
        }
    }
    
    let status = if total > 0 && pass_count as f64 / total as f64 >= 0.8 {
        CheckStatus::Pass
    } else if pass_count > 0 {
        CheckStatus::Warn
    } else {
        CheckStatus::Fail
    };
    
    Ok(CheckResult {
        status,
        evidence: Some(results.join("\n")),
        metadata: [
            ("total_checked".to_string(), serde_json::json!(total)),
            ("passed".to_string(), serde_json::json!(pass_count)),
        ].into(),
    })
}