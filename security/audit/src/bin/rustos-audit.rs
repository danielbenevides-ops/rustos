//! RUSTOS Security Audit Binary
//!
//! Command-line tool for running security audits.

use clap::{Parser, Subcommand, ValueEnum};
use rustos_audit::{SecurityAuditor, AuditorConfig, AuditDomain, SecurityAuditError};
use std::fs;
use std::process;

#[derive(Parser)]
#[command(name = "rustos-audit")]
#[command(about = "RUSTOS Security Audit Framework", long_about = None)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
    
    #[arg(short, long, global = true, help = "Verbose output")]
    verbose: bool,
    
    #[arg(long, global = true, help = "Fail on critical severity findings")]
    fail_on_critical: bool,
    
    #[arg(long, global = true, help = "Fail on high severity findings")]
    fail_on_high: bool,
    
    #[arg(short, long, global = true, value_enum, default_value = "markdown", help = "Output format")]
    format: OutputFormat,
    
    #[arg(short, long, global = true, help = "Output file (stdout if not specified)")]
    output: Option<String>,
    
    #[arg(long, global = true, help = "Kernel config path")]
    kernel_config: Option<String>,
    
    #[arg(long, global = true, help = "Binary paths to check (comma-separated)")]
    binary_paths: Option<String>,
}

#[derive(Subcommand)]
enum Commands {
    /// Run full security audit
    Run,
    
    /// Run audit for specific domain
    Domain {
        #[arg(value_enum)]
        domain: CliAuditDomain,
    },
    
    /// List available checks
    List,
    
    /// Show hardening checklist
    Checklist,
}

#[derive(Copy, Clone, Debug, ValueEnum)]
enum CliAuditDomain {
    Kernel,
    Userspace,
    Memory,
    Network,
    Container,
    SupplyChain,
}

impl From<CliAuditDomain> for AuditDomain {
    fn from(d: CliAuditDomain) -> Self {
        match d {
            CliAuditDomain::Kernel => AuditDomain::KernelHardening,
            CliAuditDomain::Userspace => AuditDomain::UserspaceHardening,
            CliAuditDomain::Memory => AuditDomain::MemoryProtection,
            CliAuditDomain::Network => AuditDomain::NetworkSecurity,
            CliAuditDomain::Container => AuditDomain::ContainerSecurity,
            CliAuditDomain::SupplyChain => AuditDomain::SupplyChain,
        }
    }
}

#[derive(Copy, Clone, ValueEnum)]
enum OutputFormat {
    Markdown,
    Json,
    Summary,
}

fn main() {
    let cli = Cli::parse();
    
    let mut config = AuditorConfig::default();
    config.verbose = cli.verbose;
    config.fail_on_critical = cli.fail_on_critical;
    config.fail_on_high = cli.fail_on_high;
    
    if let Some(kernel_config) = cli.kernel_config {
        config.kernel_config_path = Some(kernel_config);
    }
    
    if let Some(binary_paths) = cli.binary_paths {
        config.binary_paths = binary_paths.split(',').map(|s| s.trim().to_string()).collect();
    }
    
    let auditor = SecurityAuditor::new(config);
    
    let report = match cli.command {
        Commands::Run => {
            eprintln!("Running full security audit...");
            auditor.run()
        }
        Commands::Domain { domain } => {
            eprintln!("Running audit for domain: {:?}", domain);
            auditor.run_domain(domain.into())
        }
        Commands::List => {
            list_checks(&auditor);
            return;
        }
        Commands::Checklist => {
            print_checklist();
            return;
        }
    };
    
    match report {
        Ok(report) => {
            let output = match cli.format {
                OutputFormat::Markdown => report.to_markdown(),
                OutputFormat::Json => report.to_json().unwrap_or_else(|e| format!("JSON error: {}", e)),
                OutputFormat::Summary => format_summary(&report),
            };
            
            if let Some(output_path) = cli.output {
                if let Err(e) = fs::write(&output_path, &output) {
                    eprintln!("Failed to write output: {}", e);
                    process::exit(1);
                }
                eprintln!("Report written to {}", output_path);
            } else {
                println!("{}", output);
            }
            
            // Exit with error code if critical/high failures
            if cli.fail_on_critical && !report.critical_findings().is_empty() {
                eprintln!("CRITICAL FAILURES: {}", report.critical_findings().len());
                process::exit(1);
            }
            
            if cli.fail_on_high && !report.high_findings().is_empty() {
                eprintln!("HIGH FAILURES: {}", report.high_findings().len());
                process::exit(1);
            }
        }
        Err(e) => {
            eprintln!("Audit failed: {}", e);
            process::exit(1);
        }
    }
}

fn list_checks(auditor: &SecurityAuditor) {
    println!("Available Security Checks:\n");
    println!("{:<12} {:<8} {:<40} {}", "ID", "SEVERITY", "TITLE", "DOMAIN");
    println!("{}", "-".repeat(80));
    
    // This would iterate over checks but they're private
    // For now, show the known checks
    let checks = [
        ("KERNEL-001", "CRITICAL", "CONFIG_HARDENED_USERCOPY", "Kernel Hardening"),
        ("KERNEL-002", "HIGH", "CONFIG_FORTIFY_SOURCE", "Kernel Hardening"),
        ("KERNEL-003", "HIGH", "CONFIG_DEBUG_RODATA", "Kernel Hardening"),
        ("KERNEL-004", "HIGH", "CONFIG_DEBUG_SET_MODULE_RONX", "Kernel Hardening"),
        ("KERNEL-005", "HIGH", "CONFIG_STRICT_DEVMEM", "Kernel Hardening"),
        ("KERNEL-006", "CRITICAL", "Secure Boot", "Kernel Hardening"),
        ("KERNEL-007", "CRITICAL", "KPTI (Kernel Page Table Isolation)", "Kernel Hardening"),
        ("KERNEL-008", "CRITICAL", "Spectre/Meltdown Mitigations", "Kernel Hardening"),
        ("KERNEL-009", "MEDIUM", "SLUB_DEBUG and PAGE_POISONING", "Kernel Hardening"),
        ("KERNEL-010", "HIGH", "Hardened Usercopy, Refcount, Allocator", "Kernel Hardening"),
        ("KERNEL-011", "HIGH", "Kernel Lockdown Mode", "Kernel Hardening"),
        ("KERNEL-012", "HIGH", "Module Signature Enforcement", "Kernel Hardening"),
        ("KERNEL-013", "MEDIUM", "Kexec Verification", "Kernel Hardening"),
        ("USERSPACE-001", "HIGH", "PIE/PIC for All Binaries", "Userspace Hardening"),
        ("USERSPACE-002", "HIGH", "Full RELRO", "Userspace Hardening"),
        ("USERSPACE-003", "HIGH", "FORTIFY_SOURCE=2", "Userspace Hardening"),
        ("USERSPACE-004", "HIGH", "Stack Protector Strong", "Userspace Hardening"),
        ("USERSPACE-005", "MEDIUM", "CET/Shadow Stack", "Userspace Hardening"),
        ("USERSPACE-006", "MEDIUM", "Stack Clash Protection", "Userspace Hardening"),
        ("USERSPACE-007", "HIGH", "Heap Protection (Malloc Hardening)", "Userspace Hardening"),
        ("MEMORY-001", "CRITICAL", "W^X Enforcement", "Memory Protection"),
        ("MEMORY-002", "CRITICAL", "Full ASLR", "Memory Protection"),
        ("MEMORY-003", "HIGH", "SELinux/AppArmor Profiles", "Memory Protection"),
        ("MEMORY-004", "MEDIUM", "Landlock Sandboxing", "Memory Protection"),
        ("MEMORY-005", "HIGH", "seccomp-bpf Filters", "Memory Protection"),
        ("NETWORK-001", "HIGH", "nftables Default Deny", "Network Security"),
        ("NETWORK-002", "MEDIUM", "WireGuard VPN", "Network Security"),
        ("NETWORK-003", "MEDIUM", "DNS over HTTPS/TLS", "Network Security"),
        ("NETWORK-004", "MEDIUM", "Certificate Pinning", "Network Security"),
        ("NETWORK-005", "HIGH", "Firewall Rules for Services", "Network Security"),
        ("CONTAINER-001", "HIGH", "Rootless Containers", "Container Security"),
        ("CONTAINER-002", "HIGH", "seccomp Profiles", "Container Security"),
        ("CONTAINER-003", "MEDIUM", "Landlock LSM", "Container Security"),
        ("CONTAINER-004", "HIGH", "Cgroup v2 Delegation", "Container Security"),
        ("SUPPLY-001", "HIGH", "Reproducible Builds (SOURCE_DATE_EPOCH)", "Supply Chain"),
        ("SUPPLY-002", "CRITICAL", "Package Signing (GPG)", "Supply Chain"),
        ("SUPPLY-003", "HIGH", "SBOM Generation (SPDX/CycloneDX)", "Supply Chain"),
        ("SUPPLY-004", "MEDIUM", "Reproducible ISO Builds", "Supply Chain"),
    ];
    
    for (id, severity, title, domain) in checks {
        println!("{:<12} {:<8} {:<40} {}", id, severity, title, domain);
    }
}

fn print_checklist() {
    let checklist = include_str!("../../HARDENING_CHECKLIST.md");
    println!("{}", checklist);
}

fn format_summary(report: &rustos_audit::AuditReport) -> String {
    let mut out = String::new();
    out.push_str(&format!("RUSTOS Security Audit Summary\n"));
    out.push_str(&format!("==============================\n\n"));
    out.push_str(&format!("Score: {:.1}%\n", report.summary.score));
    out.push_str(&format!("Total: {} | Passed: {} | Failed: {} | Warnings: {} | Skipped: {} | Errors: {}\n\n",
        report.summary.total, report.summary.passed, report.summary.failed,
        report.summary.warnings, report.summary.skipped, report.summary.errors));
    
    if report.summary.critical_failures > 0 {
        out.push_str(&format!("🔴 CRITICAL FAILURES: {}\n", report.summary.critical_failures));
        for f in report.critical_findings() {
            out.push_str(&format!("  - {}: {}\n", f.id, f.title));
        }
        out.push_str("\n");
    }
    
    if report.summary.high_failures > 0 {
        out.push_str(&format!("🟠 HIGH FAILURES: {}\n", report.summary.high_failures));
        for f in report.high_findings() {
            out.push_str(&format!("  - {}: {}\n", f.id, f.title));
        }
        out.push_str("\n");
    }
    
    out.push_str("Domain Breakdown:\n");
    for domain in [
        AuditDomain::KernelHardening,
        AuditDomain::UserspaceHardening,
        AuditDomain::MemoryProtection,
        AuditDomain::NetworkSecurity,
        AuditDomain::ContainerSecurity,
        AuditDomain::SupplyChain,
    ] {
        let findings = report.findings_by_domain(domain);
        if !findings.is_empty() {
            let passed = findings.iter().filter(|f| f.status.is_pass()).count();
            let failed = findings.iter().filter(|f| f.status.is_fail()).count();
            let warn = findings.iter().filter(|f| matches!(f.status, rustos_audit::CheckStatus::Warn)).count();
            out.push_str(&format!("  {}: {} passed, {} failed, {} warn\n", domain.as_str(), passed, failed, warn));
        }
    }
    
    out
}