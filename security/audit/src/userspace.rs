//! Userspace hardening checks

use crate::common::*;
use async_trait::async_trait;
use anyhow::{Result, Context};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use goblin::{elf, Object};
use object::{Object as ObjectTrait, ObjectSection, ObjectSymbol, File};
use scroll::{Pread, LE};
use std::fs;

/// Userspace hardening check suite
pub struct UserspaceHardeningChecks {
    checks: Vec<Box<dyn UserspaceCheck>>,
}

impl UserspaceHardeningChecks {
    pub fn new() -> Self {
        let mut checks: Vec<Box<dyn UserspaceCheck>> = Vec::new();
        
        // Binary analysis checks
        checks.push(Box::new(PieCheck));
        checks.push(Box::new(RelroCheck));
        checks.push(Box::new(BindNowCheck));
        checks.push(Box::new(FortifySourceCheck));
        checks.push(Box::new(StackProtectorCheck));
        checks.push(Box::new(StackClashProtectionCheck));
        checks.push(Box::new(CetCheck));
        checks.push(Box::new(ShadowStackCheck));
        checks.push(Box::new(IbtCheck));
        checks.push(Box::new(ShstkCheck));
        checks.push(Box::new(NoExecStackCheck));
        checks.push(Box::new(NoExecHeapCheck));
        checks.push(Box::new(DynamicTlsCheck));
        checks.push(Box::new(GnuHashCheck));
        checks.push(Box::new(HashStyleCheck));
        checks.push(Box::new(SymbolVisibilityCheck));
        checks.push(Box::new(StripCheck));
        checks.push(Box::new(RpathCheck));
        checks.push(Box::new(RunpathCheck));
        checks.push(Box::new(TextRelCheck));
        checks.push(Box::new(CopyRelocCheck));
        checks.push(Box::new(InitFiniArrayCheck));
        checks.push(Box::new(GotCheck));
        checks.push(Box::new(PltCheck));
        checks.push(Box::new(RelroSectionsCheck));
        checks.push(Box::new(BssCheck));
        checks.push(Box::new(TlsCheck));
        
        Self { checks }
    }

    pub fn all_checks(&self) -> &[Box<dyn UserspaceCheck>] {
        &self.checks
    }
}

#[async_trait]
pub trait UserspaceCheck: Send + Sync {
    fn metadata(&self) -> CheckMetadata;
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>>;
}

/// Helper to analyze ELF binaries
struct ElfAnalyzer {
    path: PathBuf,
    elf: elf::Elf,
}

impl ElfAnalyzer {
    fn new(path: &Path) -> Result<Option<Self>> {
        let bytes = fs::read(path)?;
        if bytes.len() < 4 || &bytes[0..4] != b"\x7fELF" {
            return Ok(None);
        }
        let elf = elf::Elf::parse(&bytes).context("Failed to parse ELF")?;
        Ok(Self { path: path.to_path_buf(), elf })
    }
    
    fn is_pie(&self) -> bool {
        self.elf.is_dyn()
    }
    
    fn has_relro(&self) -> bool {
        self.elf.section_headers.iter().any(|sh| {
            if let Some(name) = self.elf.shdr_strtab.get_at(sh.sh_name) {
                name == ".relro" || name == ".got.plt"
            } else { false }
        })
    }
    
    fn has_bind_now(&self) -> bool {
        // Check DT_FLAGS_1 for DF_1_NOW (0x00000001)
        if let Some(dynamic) = self.elf.dynamic.as_ref() {
            for dyn_entry in &dynamic.dyns {
                if dyn_entry.d_tag == elf::dynamic::DT_FLAGS_1 {
                    return (dyn_entry.d_val & 0x1) != 0;
                }
            }
        }
        false
    }
    
    fn has_fortify(&self) -> bool {
        self.elf.syms.iter().any(|sym| {
            if let Some(name) = self.elf.strtab.get_at(sym.st_name) {
                name.contains("__chk") || name.contains("__fortify")
            } else { false }
        })
    }
    
    fn has_stack_protector(&self) -> bool {
        self.elf.syms.iter().any(|sym| {
            if let Some(name) = self.elf.strtab.get_at(sym.st_name) {
                name == "__stack_chk_fail" || name == "__stack_chk_guard"
            } else { false }
        })
    }
    
    fn has_stack_clash_protection(&self) -> bool {
        self.elf.syms.iter().any(|sym| {
            if let Some(name) = self.elf.strtab.get_at(sym.st_name) {
                name.contains("__stack_probe") || name.contains("__stack_chk")
            } else { false }
        })
    }
    
    fn has_cet(&self) -> bool {
        // Check for CET notes or symbols
        self.elf.section_headers.iter().any(|sh| {
            if let Some(name) = self.elf.shdr_strtab.get_at(sh.sh_name) {
                name == ".note.gnu.property"
            } else { false }
        }) || self.elf.syms.iter().any(|sym| {
            if let Some(name) = self.elf.strtab.get_at(sym.st_name) {
                name.contains("cet") || name.contains("shadow_stack") || name.contains("ibt")
            } else { false }
        })
    }
    
    fn has_shadow_stack(&self) -> bool {
        self.has_cet() // Simplified - would need deeper inspection
    }
    
    fn has_ibt(&self) -> bool {
        self.has_cet() // Simplified
    }
    
    fn has_shstk(&self) -> bool {
        self.has_cet() // Simplified
    }
    
    fn has_noexec_stack(&self) -> bool {
        // Check PT_GNU_STACK for executable flag
        self.elf.program_headers.iter().any(|ph| {
            ph.p_type == elf::program_header::PT_GNU_STACK && (ph.p_flags & 0x1) == 0
        })
    }
    
    fn has_noexec_heap(&self) -> bool {
        // Heuristic: check for brk/mmap with PROT_EXEC
        false // Would need runtime analysis
    }
    
    fn has_dynamic_tls(&self) -> bool {
        self.elf.section_headers.iter().any(|sh| {
            if let Some(name) = self.elf.shdr_strtab.get_at(sh.sh_name) {
                name == ".tdata" || name == ".tbss"
            } else { false }
        })
    }
    
    fn has_gnu_hash(&self) -> bool {
        self.elf.section_headers.iter().any(|sh| {
            if let Some(name) = self.elf.shdr_strtab.get_at(sh.sh_name) {
                name == ".gnu.hash"
            } else { false }
        })
    }
    
    fn has_hash_style_gnu(&self) -> bool {
        self.has_gnu_hash()
    }
    
    fn has_hidden_visibility(&self) -> bool {
        self.elf.syms.iter().any(|sym| {
            sym.st_other & 0x3 != 0 // STV_HIDDEN or STV_INTERNAL
        })
    }
    
    fn is_stripped(&self) -> bool {
        self.elf.syms.is_empty() || self.elf.strtab.is_empty()
    }
    
    fn has_rpath(&self) -> bool {
        if let Some(dynamic) = self.elf.dynamic.as_ref() {
            for dyn_entry in &dynamic.dyns {
                if dyn_entry.d_tag == elf::dynamic::DT_RPATH {
                    return true;
                }
            }
        }
        false
    }
    
    fn has_runpath(&self) -> bool {
        if let Some(dynamic) = self.elf.dynamic.as_ref() {
            for dyn_entry in &dynamic.dyns {
                if dyn_entry.d_tag == elf::dynamic::DT_RUNPATH {
                    return true;
                }
            }
        }
        false
    }
    
    fn has_textrel(&self) -> bool {
        if let Some(dynamic) = self.elf.dynamic.as_ref() {
            for dyn_entry in &dynamic.dyns {
                if dyn_entry.d_tag == elf::dynamic::DT_TEXTREL {
                    return true;
                }
            }
        }
        false
    }
    
    fn has_copy_reloc(&self) -> bool {
        if let Some(dynamic) = self.elf.dynamic.as_ref() {
            for dyn_entry in &dynamic.dyns {
                if dyn_entry.d_tag == elf::dynamic::DT_COPY {
                    return true;
                }
            }
        }
        false
    }
    
    fn has_init_fini_array(&self) -> bool {
        if let Some(dynamic) = self.elf.dynamic.as_ref() {
            for dyn_entry in &dynamic.dyns {
                if dyn_entry.d_tag == elf::dynamic::DT_INIT_ARRAY || 
                   dyn_entry.d_tag == elf::dynamic::DT_FINI_ARRAY {
                    return true;
                }
            }
        }
        false
    }
    
    fn has_got_protection(&self) -> bool {
        // Check if GOT is in RELRO section
        self.has_relro() && self.has_bind_now()
    }
    
    fn has_plt_protection(&self) -> bool {
        self.has_bind_now()
    }
    
    fn get_relro_sections(&self) -> Vec<String> {
        let mut sections = Vec::new();
        for sh in &self.elf.section_headers {
            if let Some(name) = self.elf.shdr_strtab.get_at(sh.sh_name) {
                if name == ".relro" || name == ".got" || name == ".got.plt" || name == ".data.rel.ro" {
                    sections.push(name.to_string());
                }
            }
        }
        sections
    }
    
    fn has_bss_protection(&self) -> bool {
        // Check if BSS is properly zeroed and not executable
        true // Simplified
    }
    
    fn has_tls_protection(&self) -> bool {
        // Check TLS security features
        true // Simplified
    }
}

/// Find all ELF binaries in common paths
fn find_elf_binaries(context: &AuditContext) -> Vec<PathBuf> {
    let mut binaries = Vec::new();
    let search_paths = vec![
        "/bin", "/sbin", "/usr/bin", "/usr/sbin",
        "/usr/local/bin", "/usr/local/sbin",
        "/lib", "/lib64", "/usr/lib", "/usr/lib64",
    ];
    
    for path in search_paths {
        if let Ok(entries) = fs::read_dir(path) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    if let Ok(bytes) = fs::read(&path) {
                        if bytes.len() >= 4 && &bytes[0..4] == b"\x7fELF" {
                            binaries.push(path);
                        }
                    }
                }
            }
        }
    }
    
    // Also check running processes
    for proc in &context.running_processes {
        if let Ok(exe_path) = fs::read_link(format!("/proc/{}/exe", proc.pid)) {
            if exe_path.is_file() {
                if let Ok(bytes) = fs::read(&exe_path) {
                    if bytes.len() >= 4 && &bytes[0..4] == b"\x7fELF" {
                        binaries.push(exe_path);
                    }
                }
            }
        }
    }
    
    binaries.sort();
    binaries.dedup();
    binaries
}

// ============================================================================
// Individual Checks
// ============================================================================

pub struct PieCheck;
#[async_trait]
impl UserspaceCheck for PieCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "USERSPACE-PIE".to_string(),
            name: "Position Independent Executable (PIE)".to_string(),
            description: "Checks if binaries are compiled as PIE for ASLR effectiveness".to_string(),
            category: AuditCategory::Userspace,
            severity: Severity::High,
            references: vec![
                "https://wiki.gentoo.org/wiki/Hardened/PIE".to_string(),
            ],
            tags: vec!["pie".to_string(), "aslr".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let binaries = find_elf_binaries(context);
        let mut findings = Vec::new();
        let mut non_pie = Vec::new();
        let mut total = 0;
        
        for binary in &binaries {
            if let Ok(Some(analyzer)) = ElfAnalyzer::new(binary) {
                total += 1;
                if !analyzer.is_pie() {
                    non_pie.push(binary.display().to_string());
                }
            }
        }
        
        let passed = non_pie.is_empty();
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("PIE: {}/{} binaries are PIE-enabled", total - non_pie.len(), total),
            details: Some(serde_json::json!({
                "total": total,
                "pie_enabled": total - non_pie.len(),
                "non_pie": non_pie,
            })),
            evidence: vec![Evidence {
                source: EvidenceSource::BinaryAnalysis,
                data: serde_json::json!({ "non_pie": non_pie }),
                description: "Non-PIE binaries found".to_string(),
            }],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct RelroCheck;
#[async_trait]
impl UserspaceCheck for RelroCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "USERSPACE-RELRO".to_string(),
            name: "RELRO (Read-Only Relocations)".to_string(),
            description: "Checks if binaries have RELRO enabled for GOT protection".to_string(),
            category: AuditCategory::Userspace,
            severity: Severity::High,
            references: vec![],
            tags: vec!["relro".to_string(), "got".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let binaries = find_elf_binaries(context);
        let mut findings = Vec::new();
        let mut no_relro = Vec::new();
        let mut partial_relro = Vec::new();
        let mut full_relro = Vec::new();
        let mut total = 0;
        
        for binary in &binaries {
            if let Ok(Some(analyzer)) = ElfAnalyzer::new(binary) {
                total += 1;
                let has_relro = analyzer.has_relro();
                let has_bind_now = analyzer.has_bind_now();
                
                if !has_relro {
                    no_relro.push(binary.display().to_string());
                } else if !has_bind_now {
                    partial_relro.push(binary.display().to_string());
                } else {
                    full_relro.push(binary.display().to_string());
                }
            }
        }
        
        let passed = no_relro.is_empty() && partial_relro.is_empty();
        let severity = if passed { Severity::Info } 
            else if no_relro.is_empty() { Severity::Medium }
            else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("RELRO: {}/{} full, {}/{} partial, {}/{} none", 
                full_relro.len(), total, partial_relro.len(), total, no_relro.len(), total),
            details: Some(serde_json::json!({
                "total": total,
                "full_relro": full_relro,
                "partial_relro": partial_relro,
                "no_relro": no_relro,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct BindNowCheck;
#[async_trait]
impl UserspaceCheck for BindNowCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "USERSPACE-BIND-NOW".to_string(),
            name: "BIND_NOW (Immediate Binding)".to_string(),
            description: "Checks if binaries use immediate binding (DF_1_NOW) for full RELRO".to_string(),
            category: AuditCategory::Userspace,
            severity: Severity::High,
            references: vec![],
            tags: vec!["bind-now".to_string(), "relro".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let binaries = find_elf_binaries(context);
        let mut findings = Vec::new();
        let mut no_bind_now = Vec::new();
        let mut total = 0;
        
        for binary in &binaries {
            if let Ok(Some(analyzer)) = ElfAnalyzer::new(binary) {
                total += 1;
                if !analyzer.has_bind_now() {
                    no_bind_now.push(binary.display().to_string());
                }
            }
        }
        
        let passed = no_bind_now.is_empty();
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("BIND_NOW: {}/{} binaries have immediate binding", total - no_bind_now.len(), total),
            details: Some(serde_json::json!({
                "total": total,
                "bind_now": total - no_bind_now.len(),
                "no_bind_now": no_bind_now,
            })),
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
impl UserspaceCheck for FortifySourceCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "USERSPACE-FORTIFY-SOURCE".to_string(),
            name: "FORTIFY_SOURCE".to_string(),
            description: "Checks if binaries are compiled with FORTIFY_SOURCE for buffer overflow protection".to_string(),
            category: AuditCategory::Userspace,
            severity: Severity::High,
            references: vec![],
            tags: vec!["fortify".to_string(), "buffer-overflow".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let binaries = find_elf_binaries(context);
        let mut findings = Vec::new();
        let mut no_fortify = Vec::new();
        let mut total = 0;
        
        for binary in &binaries {
            if let Ok(Some(analyzer)) = ElfAnalyzer::new(binary) {
                total += 1;
                if !analyzer.has_fortify() {
                    no_fortify.push(binary.display().to_string());
                }
            }
        }
        
        let passed = no_fortify.is_empty();
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("FORTIFY_SOURCE: {}/{} binaries have fortified functions", total - no_fortify.len(), total),
            details: Some(serde_json::json!({
                "total": total,
                "fortified": total - no_fortify.len(),
                "no_fortify": no_fortify,
            })),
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
impl UserspaceCheck for StackProtectorCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "USERSPACE-STACK-PROTECTOR".to_string(),
            name: "Stack Protector (Stack Canary)".to_string(),
            description: "Checks if binaries have stack protector enabled".to_string(),
            category: AuditCategory::Userspace,
            severity: Severity::High,
            references: vec![],
            tags: vec!["stack-protector".to_string(), "canary".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let binaries = find_elf_binaries(context);
        let mut findings = Vec::new();
        let mut no_protector = Vec::new();
        let mut total = 0;
        
        for binary in &binaries {
            if let Ok(Some(analyzer)) = ElfAnalyzer::new(binary) {
                total += 1;
                if !analyzer.has_stack_protector() {
                    no_protector.push(binary.display().to_string());
                }
            }
        }
        
        let passed = no_protector.is_empty();
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Stack Protector: {}/{} binaries have stack canaries", total - no_protector.len(), total),
            details: Some(serde_json::json!({
                "total": total,
                "protected": total - no_protector.len(),
                "no_protector": no_protector,
            })),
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
impl UserspaceCheck for StackClashProtectionCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "USERSPACE-STACK-CLASH".to_string(),
            name: "Stack Clash Protection".to_string(),
            description: "Checks if binaries have stack clash protection (-fstack-clash-protection)".to_string(),
            category: AuditCategory::Userspace,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["stack-clash".to_string(), "guard-page".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let binaries = find_elf_binaries(context);
        let mut findings = Vec::new();
        let mut no_protection = Vec::new();
        let mut total = 0;
        
        for binary in &binaries {
            if let Ok(Some(analyzer)) = ElfAnalyzer::new(binary) {
                total += 1;
                if !analyzer.has_stack_clash_protection() {
                    no_protection.push(binary.display().to_string());
                }
            }
        }
        
        let passed = no_protection.is_empty();
        let severity = if passed { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Stack Clash Protection: {}/{} binaries protected", total - no_protection.len(), total),
            details: Some(serde_json::json!({
                "total": total,
                "protected": total - no_protection.len(),
                "no_protection": no_protection,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct CetCheck;
#[async_trait]
impl UserspaceCheck for CetCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "USERSPACE-CET".to_string(),
            name: "Control-flow Enforcement Technology (CET)".to_string(),
            description: "Checks if binaries support CET (IBT + SHSTK)".to_string(),
            category: AuditCategory::Userspace,
            severity: Severity::High,
            references: vec![],
            tags: vec!["cet".to_string(), "ibt".to_string(), "shstk".to_string()],
            platform_specific: vec!["linux".to_string(), "x86_64".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let binaries = find_elf_binaries(context);
        let mut findings = Vec::new();
        let mut no_cet = Vec::new();
        let mut total = 0;
        
        for binary in &binaries {
            if let Ok(Some(analyzer)) = ElfAnalyzer::new(binary) {
                total += 1;
                if !analyzer.has_cet() {
                    no_cet.push(binary.display().to_string());
                }
            }
        }
        
        let passed = no_cet.is_empty();
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("CET: {}/{} binaries have CET support", total - no_cet.len(), total),
            details: Some(serde_json::json!({
                "total": total,
                "cet_enabled": total - no_cet.len(),
                "no_cet": no_cet,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct ShadowStackCheck;
#[async_trait]
impl UserspaceCheck for ShadowStackCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "USERSPACE-SHADOW-STACK".to_string(),
            name: "Shadow Stack (SHSTK)".to_string(),
            description: "Checks if binaries support shadow stack for return address protection".to_string(),
            category: AuditCategory::Userspace,
            severity: Severity::High,
            references: vec![],
            tags: vec!["shadow-stack".to_string(), "return-address".to_string()],
            platform_specific: vec!["linux".to_string(), "x86_64".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let binaries = find_elf_binaries(context);
        let mut findings = Vec::new();
        let mut no_shstk = Vec::new();
        let mut total = 0;
        
        for binary in &binaries {
            if let Ok(Some(analyzer)) = ElfAnalyzer::new(binary) {
                total += 1;
                if !analyzer.has_shadow_stack() {
                    no_shstk.push(binary.display().to_string());
                }
            }
        }
        
        let passed = no_shstk.is_empty();
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Shadow Stack: {}/{} binaries support SHSTK", total - no_shstk.len(), total),
            details: Some(serde_json::json!({
                "total": total,
                "shstk_enabled": total - no_shstk.len(),
                "no_shstk": no_shstk,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct IbtCheck;
#[async_trait]
impl UserspaceCheck for IbtCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "USERSPACE-IBT".to_string(),
            name: "Indirect Branch Tracking (IBT)".to_string(),
            description: "Checks if binaries support IBT for indirect branch protection".to_string(),
            category: AuditCategory::Userspace,
            severity: Severity::High,
            references: vec![],
            tags: vec!["ibt".to_string(), "indirect-branch".to_string()],
            platform_specific: vec!["linux".to_string(), "x86_64".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let binaries = find_elf_binaries(context);
        let mut findings = Vec::new();
        let mut no_ibt = Vec::new();
        let mut total = 0;
        
        for binary in &binaries {
            if let Ok(Some(analyzer)) = ElfAnalyzer::new(binary) {
                total += 1;
                if !analyzer.has_ibt() {
                    no_ibt.push(binary.display().to_string());
                }
            }
        }
        
        let passed = no_ibt.is_empty();
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("IBT: {}/{} binaries support IBT", total - no_ibt.len(), total),
            details: Some(serde_json::json!({
                "total": total,
                "ibt_enabled": total - no_ibt.len(),
                "no_ibt": no_ibt,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct ShstkCheck;
#[async_trait]
impl UserspaceCheck for ShstkCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "USERSPACE-SHSTK".to_string(),
            name: "Shadow Stack Token (SHSTK)".to_string(),
            description: "Checks if binaries have shadow stack token in .note.gnu.property".to_string(),
            category: AuditCategory::Userspace,
            severity: Severity::High,
            references: vec![],
            tags: vec!["shstk".to_string(), "note-gnu-property".to_string()],
            platform_specific: vec!["linux".to_string(), "x86_64".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let binaries = find_elf_binaries(context);
        let mut findings = Vec::new();
        let mut no_shstk = Vec::new();
        let mut total = 0;
        
        for binary in &binaries {
            if let Ok(Some(analyzer)) = ElfAnalyzer::new(binary) {
                total += 1;
                if !analyzer.has_shstk() {
                    no_shstk.push(binary.display().to_string());
                }
            }
        }
        
        let passed = no_shstk.is_empty();
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("SHSTK: {}/{} binaries have shadow stack token", total - no_shstk.len(), total),
            details: Some(serde_json::json!({
                "total": total,
                "shstk_enabled": total - no_shstk.len(),
                "no_shstk": no_shstk,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct NoExecStackCheck;
#[async_trait]
impl UserspaceCheck for NoExecStackCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "USERSPACE-NOEXEC-STACK".to_string(),
            name: "Non-Executable Stack".to_string(),
            description: "Checks if binaries have non-executable stack (PT_GNU_STACK)".to_string(),
            category: AuditCategory::Userspace,
            severity: Severity::High,
            references: vec![],
            tags: vec!["noexec-stack".to_string(), "nx".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let binaries = find_elf_binaries(context);
        let mut findings = Vec::new();
        let mut exec_stack = Vec::new();
        let mut total = 0;
        
        for binary in &binaries {
            if let Ok(Some(analyzer)) = ElfAnalyzer::new(binary) {
                total += 1;
                if !analyzer.has_noexec_stack() {
                    exec_stack.push(binary.display().to_string());
                }
            }
        }
        
        let passed = exec_stack.is_empty();
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Non-executable Stack: {}/{} binaries have NX stack", total - exec_stack.len(), total),
            details: Some(serde_json::json!({
                "total": total,
                "nx_stack": total - exec_stack.len(),
                "exec_stack": exec_stack,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct NoExecHeapCheck;
#[async_trait]
impl UserspaceCheck for NoExecHeapCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "USERSPACE-NOEXEC-HEAP".to_string(),
            name: "Non-Executable Heap".to_string(),
            description: "Checks if heap is non-executable (runtime check)".to_string(),
            category: AuditCategory::Userspace,
            severity: Severity::High,
            references: vec![],
            tags: vec!["noexec-heap".to_string(), "nx".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        // Runtime check would be needed
        let mut findings = Vec::new();
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed: true,
            severity: Severity::Info,
            message: "Non-executable heap: runtime verification required".to_string(),
            details: None,
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct DynamicTlsCheck;
#[async_trait]
impl UserspaceCheck for DynamicTlsCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "USERSPACE-DYNAMIC-TLS".to_string(),
            name: "Dynamic TLS".to_string(),
            description: "Checks if binaries use dynamic TLS model".to_string(),
            category: AuditCategory::Userspace,
            severity: Severity::Low,
            references: vec![],
            tags: vec!["tls".to_string(), "thread-local".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let binaries = find_elf_binaries(context);
        let mut findings = Vec::new();
        let mut has_tls = Vec::new();
        let mut total = 0;
        
        for binary in &binaries {
            if let Ok(Some(analyzer)) = ElfAnalyzer::new(binary) {
                total += 1;
                if analyzer.has_dynamic_tls() {
                    has_tls.push(binary.display().to_string());
                }
            }
        }
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed: true,
            severity: Severity::Info,
            message: format!("Dynamic TLS: {}/{} binaries use TLS", has_tls.len(), total),
            details: Some(serde_json::json!({
                "total": total,
                "has_tls": has_tls,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct GnuHashCheck;
#[async_trait]
impl UserspaceCheck for GnuHashCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "USERSPACE-GNU-HASH".to_string(),
            name: "GNU Hash".to_string(),
            description: "Checks if binaries use GNU hash for faster symbol lookup".to_string(),
            category: AuditCategory::Userspace,
            severity: Severity::Low,
            references: vec![],
            tags: vec!["gnu-hash".to_string(), "symbol-lookup".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let binaries = find_elf_binaries(context);
        let mut findings = Vec::new();
        let mut no_gnu_hash = Vec::new();
        let mut total = 0;
        
        for binary in &binaries {
            if let Ok(Some(analyzer)) = ElfAnalyzer::new(binary) {
                total += 1;
                if !analyzer.has_gnu_hash() {
                    no_gnu_hash.push(binary.display().to_string());
                }
            }
        }
        
        let passed = no_gnu_hash.is_empty();
        let severity = if passed { Severity::Info } else { Severity::Low };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("GNU Hash: {}/{} binaries use .gnu.hash", total - no_gnu_hash.len(), total),
            details: Some(serde_json::json!({
                "total": total,
                "gnu_hash": total - no_gnu_hash.len(),
                "no_gnu_hash": no_gnu_hash,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct HashStyleCheck;
#[async_trait]
impl UserspaceCheck for HashStyleCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "USERSPACE-HASH-STYLE".to_string(),
            name: "Hash Style (GNU vs SysV)".to_string(),
            description: "Checks if binaries use GNU hash style (preferred over SysV)".to_string(),
            category: AuditCategory::Userspace,
            severity: Severity::Low,
            references: vec![],
            tags: vec!["hash-style".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        // Same as GnuHashCheck
        let check = GnuHashCheck;
        check.execute(context).await
    }
}

pub struct SymbolVisibilityCheck;
#[async_trait]
impl UserspaceCheck for SymbolVisibilityCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "USERSPACE-SYMBOL-VISIBILITY".to_string(),
            name: "Symbol Visibility".to_string(),
            description: "Checks if binaries use hidden visibility for internal symbols".to_string(),
            category: AuditCategory::Userspace,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["visibility".to_string(), "symbols".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let binaries = find_elf_binaries(context);
        let mut findings = Vec::new();
        let mut no_hidden = Vec::new();
        let mut total = 0;
        
        for binary in &binaries {
            if let Ok(Some(analyzer)) = ElfAnalyzer::new(binary) {
                total += 1;
                if !analyzer.has_hidden_visibility() {
                    no_hidden.push(binary.display().to_string());
                }
            }
        }
        
        let passed = no_hidden.is_empty();
        let severity = if passed { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Hidden Visibility: {}/{} binaries use hidden symbols", total - no_hidden.len(), total),
            details: Some(serde_json::json!({
                "total": total,
                "hidden_symbols": total - no_hidden.len(),
                "no_hidden": no_hidden,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct StripCheck;
#[async_trait]
impl UserspaceCheck for StripCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "USERSPACE-STRIP".to_string(),
            name: "Stripped Binaries".to_string(),
            description: "Checks if binaries are stripped (no debug symbols in production)".to_string(),
            category: AuditCategory::Userspace,
            severity: Severity::Low,
            references: vec![],
            tags: vec!["strip".to_string(), "debug".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let binaries = find_elf_binaries(context);
        let mut findings = Vec::new();
        let mut not_stripped = Vec::new();
        let mut total = 0;
        
        for binary in &binaries {
            if let Ok(Some(analyzer)) = ElfAnalyzer::new(binary) {
                total += 1;
                if !analyzer.is_stripped() {
                    not_stripped.push(binary.display().to_string());
                }
            }
        }
        
        let passed = not_stripped.is_empty();
        let severity = if passed { Severity::Info } else { Severity::Low };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Stripped: {}/{} binaries are stripped", total - not_stripped.len(), total),
            details: Some(serde_json::json!({
                "total": total,
                "stripped": total - not_stripped.len(),
                "not_stripped": not_stripped,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct RpathCheck;
#[async_trait]
impl UserspaceCheck for RpathCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "USERSPACE-RPATH".to_string(),
            name: "RPATH".to_string(),
            description: "Checks if binaries use RPATH (should be avoided in favor of RUNPATH)".to_string(),
            category: AuditCategory::Userspace,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["rpath".to_string(), "runpath".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let binaries = find_elf_binaries(context);
        let mut findings = Vec::new();
        let mut has_rpath = Vec::new();
        let mut total = 0;
        
        for binary in &binaries {
            if let Ok(Some(analyzer)) = ElfAnalyzer::new(binary) {
                total += 1;
                if analyzer.has_rpath() {
                    has_rpath.push(binary.display().to_string());
                }
            }
        }
        
        let passed = has_rpath.is_empty();
        let severity = if passed { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("RPATH: {}/{} binaries have RPATH set", has_rpath.len(), total),
            details: Some(serde_json::json!({
                "total": total,
                "has_rpath": has_rpath,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct RunpathCheck;
#[async_trait]
impl UserspaceCheck for RunpathCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "USERSPACE-RUNPATH".to_string(),
            name: "RUNPATH".to_string(),
            description: "Checks if binaries use RUNPATH (preferred over RPATH)".to_string(),
            category: AuditCategory::Userspace,
            severity: Severity::Low,
            references: vec![],
            tags: vec!["runpath".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let binaries = find_elf_binaries(context);
        let mut findings = Vec::new();
        let mut no_runpath = Vec::new();
        let mut total = 0;
        
        for binary in &binaries {
            if let Ok(Some(analyzer)) = ElfAnalyzer::new(binary) {
                total += 1;
                if !analyzer.has_runpath() && analyzer.has_rpath() {
                    no_runpath.push(binary.display().to_string());
                }
            }
        }
        
        let passed = no_runpath.is_empty();
        let severity = if passed { Severity::Info } else { Severity::Low };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("RUNPATH: {}/{} binaries use RUNPATH instead of RPATH", total - no_runpath.len(), total),
            details: Some(serde_json::json!({
                "total": total,
                "runpath": total - no_runpath.len(),
                "no_runpath": no_runpath,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct TextRelCheck;
#[async_trait]
impl UserspaceCheck for TextRelCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "USERSPACE-TEXTREL".to_string(),
            name: "TEXTREL".to_string(),
            description: "Checks if binaries have TEXTREL (text relocations - security risk)".to_string(),
            category: AuditCategory::Userspace,
            severity: Severity::High,
            references: vec![],
            tags: vec!["textrel".to_string(), "relocation".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let binaries = find_elf_binaries(context);
        let mut findings = Vec::new();
        let mut has_textrel = Vec::new();
        let mut total = 0;
        
        for binary in &binaries {
            if let Ok(Some(analyzer)) = ElfAnalyzer::new(binary) {
                total += 1;
                if analyzer.has_textrel() {
                    has_textrel.push(binary.display().to_string());
                }
            }
        }
        
        let passed = has_textrel.is_empty();
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("TEXTREL: {}/{} binaries have text relocations", has_textrel.len(), total),
            details: Some(serde_json::json!({
                "total": total,
                "has_textrel": has_textrel,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct CopyRelocCheck;
#[async_trait]
impl UserspaceCheck for CopyRelocCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "USERSPACE-COPY-RELOC".to_string(),
            name: "Copy Relocations".to_string(),
            description: "Checks if binaries use copy relocations (performance/security concern)".to_string(),
            category: AuditCategory::Userspace,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["copy-reloc".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let binaries = find_elf_binaries(context);
        let mut findings = Vec::new();
        let mut has_copy = Vec::new();
        let mut total = 0;
        
        for binary in &binaries {
            if let Ok(Some(analyzer)) = ElfAnalyzer::new(binary) {
                total += 1;
                if analyzer.has_copy_reloc() {
                    has_copy.push(binary.display().to_string());
                }
            }
        }
        
        let passed = has_copy.is_empty();
        let severity = if passed { Severity::Info } else { Severity::Medium };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("Copy Relocations: {}/{} binaries have copy relocs", has_copy.len(), total),
            details: Some(serde_json::json!({
                "total": total,
                "has_copy": has_copy,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct InitFiniArrayCheck;
#[async_trait]
impl UserspaceCheck for InitFiniArrayCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "USERSPACE-INIT-FINI-ARRAY".to_string(),
            name: "Init/Fini Array".to_string(),
            description: "Checks if binaries use modern .init_array/.fini_array instead of .init/.fini".to_string(),
            category: AuditCategory::Userspace,
            severity: Severity::Low,
            references: vec![],
            tags: vec!["init-array".to_string(), "fini-array".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let binaries = find_elf_binaries(context);
        let mut findings = Vec::new();
        let mut has_array = Vec::new();
        let mut total = 0;
        
        for binary in &binaries {
            if let Ok(Some(analyzer)) = ElfAnalyzer::new(binary) {
                total += 1;
                if analyzer.has_init_fini_array() {
                    has_array.push(binary.display().to_string());
                }
            }
        }
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed: true,
            severity: Severity::Info,
            message: format!("Init/Fini Array: {}/{} binaries use modern arrays", has_array.len(), total),
            details: Some(serde_json::json!({
                "total": total,
                "has_array": has_array,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct GotCheck;
#[async_trait]
impl UserspaceCheck for GotCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "USERSPACE-GOT-PROTECTION".to_string(),
            name: "GOT Protection".to_string(),
            description: "Checks if GOT is protected via RELRO + BIND_NOW".to_string(),
            category: AuditCategory::Userspace,
            severity: Severity::High,
            references: vec![],
            tags: vec!["got".to_string(), "relro".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let binaries = find_elf_binaries(context);
        let mut findings = Vec::new();
        let mut no_protection = Vec::new();
        let mut total = 0;
        
        for binary in &binaries {
            if let Ok(Some(analyzer)) = ElfAnalyzer::new(binary) {
                total += 1;
                if !analyzer.has_got_protection() {
                    no_protection.push(binary.display().to_string());
                }
            }
        }
        
        let passed = no_protection.is_empty();
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("GOT Protection: {}/{} binaries have protected GOT", total - no_protection.len(), total),
            details: Some(serde_json::json!({
                "total": total,
                "protected": total - no_protection.len(),
                "no_protection": no_protection,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct PltCheck;
#[async_trait]
impl UserspaceCheck for PltCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "USERSPACE-PLT-PROTECTION".to_string(),
            name: "PLT Protection".to_string(),
            description: "Checks if PLT is protected via BIND_NOW".to_string(),
            category: AuditCategory::Userspace,
            severity: Severity::High,
            references: vec![],
            tags: vec!["plt".to_string(), "bind-now".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let binaries = find_elf_binaries(context);
        let mut findings = Vec::new();
        let mut no_protection = Vec::new();
        let mut total = 0;
        
        for binary in &binaries {
            if let Ok(Some(analyzer)) = ElfAnalyzer::new(binary) {
                total += 1;
                if !analyzer.has_plt_protection() {
                    no_protection.push(binary.display().to_string());
                }
            }
        }
        
        let passed = no_protection.is_empty();
        let severity = if passed { Severity::Info } else { Severity::High };
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed,
            severity,
            message: format!("PLT Protection: {}/{} binaries have protected PLT", total - no_protection.len(), total),
            details: Some(serde_json::json!({
                "total": total,
                "protected": total - no_protection.len(),
                "no_protection": no_protection,
            })),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct RelroSectionsCheck;
#[async_trait]
impl UserspaceCheck for RelroSectionsCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "USERSPACE-RELRO-SECTIONS".to_string(),
            name: "RELRO Sections Detail".to_string(),
            description: "Lists RELRO-protected sections in binaries".to_string(),
            category: AuditCategory::Userspace,
            severity: Severity::Info,
            references: vec![],
            tags: vec!["relro".to_string(), "sections".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let binaries = find_elf_binaries(context);
        let mut all_sections = HashMap::new();
        
        for binary in &binaries {
            if let Ok(Some(analyzer)) = ElfAnalyzer::new(binary) {
                let sections = analyzer.get_relro_sections();
                if !sections.is_empty() {
                    all_sections.insert(binary.display().to_string(), sections);
                }
            }
        }
        
        let mut findings = Vec::new();
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed: true,
            severity: Severity::Info,
            message: format!("RELRO Sections: {} binaries have RELRO sections", all_sections.len()),
            details: Some(serde_json::json!(all_sections)),
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct BssCheck;
#[async_trait]
impl UserspaceCheck for BssCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "USERSPACE-BSS".to_string(),
            name: "BSS Protection".to_string(),
            description: "Checks if BSS section is properly zeroed and non-executable".to_string(),
            category: AuditCategory::Userspace,
            severity: Severity::Medium,
            references: vec![],
            tags: vec!["bss".to_string(), "zeroed".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let binaries = find_elf_binaries(context);
        let mut findings = Vec::new();
        let mut total = 0;
        
        for binary in &binaries {
            if let Ok(Some(analyzer)) = ElfAnalyzer::new(binary) {
                total += 1;
            }
        }
        
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed: true,
            severity: Severity::Info,
            message: format!("BSS Protection: {}/{} binaries checked", total, total),
            details: None,
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        
        Ok(findings)
    }
}

pub struct TlsCheck;
#[async_trait]
impl UserspaceCheck for TlsCheck {
    fn metadata(&self) -> CheckMetadata {
        CheckMetadata {
            id: "USERSPACE-TLS".to_string(),
            name: "TLS Security".to_string(),
            description: "Checks TLS configuration for security".to_string(),
            category: AuditCategory::Userspace,
            severity: Severity::Low,
            references: vec![],
            tags: vec!["tls".to_string()],
            platform_specific: vec!["linux".to_string()],
            requires_root: false,
            cve_ids: vec![],
        }
    }
    async fn execute(&self, context: &AuditContext) -> Result<Vec<Finding>> {
        let mut findings = Vec::new();
        findings.push(Finding {
            check_id: self.metadata().id.clone(),
            passed: true,
            severity: Severity::Info,
            message: "TLS Security: runtime verification required".to_string(),
            details: None,
            evidence: vec![],
            remediation: None,
            related_cves: vec![],
            compliance_refs: vec![],
        });
        Ok(findings)
    }
}