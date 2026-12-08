//! Compiler Hardening Flags
//!
//! Provides comprehensive compiler flag management for security hardening
//! including FORTIFY_SOURCE, CFI, Shadow Stack, and more.

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use alloc::format;
use alloc::collections::BTreeSet;
use serde::{Serialize, Deserialize};

/// Compiler hardening flags
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CompilerFlags {
    // FORTIFY_SOURCE
    pub fortify_source: Option<u8>,  // 0, 1, 2, 3
    
    // Control Flow Integrity
    pub cfi: bool,
    pub cfi_cross_dso: bool,
    pub cfi_derived_cast: bool,
    pub cfi_unrelated_cast: bool,
    
    // Shadow Stack (CET)
    pub shadow_stack: bool,
    pub shadow_stack_strict: bool,
    
    // Stack protection
    pub stack_protector: StackProtector,
    pub stack_clash_protection: bool,
    
    // Memory safety
    pub fomit_frame_pointer: bool,
    pub strict_aliasing: bool,
    pub strict_overflow: bool,
    pub delete_null_pointer_checks: bool,
    
    // Linker hardening
    pub relro: RelroLevel,
    pub bind_now: bool,
    pub pie: bool,
    pub pic: bool,
    
    // Sanitizers
    pub sanitize_address: bool,
    pub sanitize_memory: bool,
    pub sanitize_thread: bool,
    pub sanitize_undefined: bool,
    pub sanitize_cfi: bool,
    pub sanitize_shadow_call_stack: bool,
    
    // Other
    pub warn_format_security: bool,
    pub warn_array_bounds: bool,
    pub warn_stringop_overflow: bool,
    pub optimize_for_size: bool,
    pub lto: LtoLevel,
    
    // Architecture-specific
    pub bt_i: bool,  // Branch target identification (ARM)
    pub pac_ret: bool,  // Pointer authentication (ARM)
    pub branch_protection: BranchProtection,
    
    // Custom flags
    pub custom_flags: BTreeSet<String>,
}

/// Stack protector levels
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StackProtector {
    None,
    Normal,
    Strong,
    All,
}

impl Default for StackProtector {
    fn default() -> Self {
        Self::Strong
    }
}

/// RELRO levels
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RelroLevel {
    None,
    Partial,
    Full,
}

impl Default for RelroLevel {
    fn default() -> Self {
        Self::Full
    }
}

/// LTO levels
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LtoLevel {
    Off,
    Thin,
    Full,
    Fat,
}

impl Default for LtoLevel {
    fn default() -> Self {
        Self::Thin
    }
}

/// Branch protection modes
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BranchProtection {
    None,
    Standard,
    PacRet,
    Bti,
    PacRetBti,
}

impl Default for BranchProtection {
    fn default() -> Self {
        Self::Standard
    }
}

impl CompilerFlags {
    /// Minimal hardening flags
    pub fn minimal() -> Self {
        Self {
            fortify_source: Some(1),
            stack_protector: StackProtector::Normal,
            relro: RelroLevel::Partial,
            pie: false,
            lto: LtoLevel::Off,
            ..Default::default()
        }
    }

    /// Standard hardening flags (recommended)
    pub fn standard() -> Self {
        Self {
            fortify_source: Some(2),
            cfi: true,
            cfi_cross_dso: true,
            shadow_stack: true,
            stack_protector: StackProtector::Strong,
            stack_clash_protection: true,
            relro: RelroLevel::Full,
            bind_now: true,
            pie: true,
            pic: true,
            warn_format_security: true,
            warn_array_bounds: true,
            warn_stringop_overflow: true,
            lto: LtoLevel::Thin,
            branch_protection: BranchProtection::Standard,
            ..Default::default()
        }
    }

    /// High hardening flags
    pub fn high() -> Self {
        let mut flags = Self::standard();
        flags.fortify_source = Some(3);
        flags.cfi_derived_cast = true;
        flags.cfi_unrelated_cast = true;
        flags.shadow_stack_strict = true;
        flags.stack_protector = StackProtector::All;
        flags.sanitize_undefined = true;
        flags.sanitize_cfi = true;
        flags.sanitize_shadow_call_stack = true;
        flags.optimize_for_size = true;
        flags.lto = LtoLevel::Full;
        flags.branch_protection = BranchProtection::PacRetBti;
        flags
    }

    /// Maximum hardening flags (paranoid)
    pub fn maximum() -> Self {
        let mut flags = Self::high();
        flags.sanitize_address = true;
        flags.sanitize_memory = true;
        flags.delete_null_pointer_checks = true;
        flags.lto = LtoLevel::Fat;
        flags
    }

    /// Convert to rustc flags
    pub fn to_rustc_flags(&self) -> Vec<String> {
        let mut flags = Vec::new();

        // FORTIFY_SOURCE
        if let Some(level) = self.fortify_source {
            flags.push(format!("-C fortify-source={}", level));
        }

        // CFI
        if self.cfi {
            flags.push("-C control-flow-integrity".to_string());
            if self.cfi_cross_dso {
                flags.push("-C control-flow-integrity=cross-dso".to_string());
            }
        }

        // Shadow Stack
        if self.shadow_stack {
            flags.push("-C shadow-call-stack".to_string());
        }

        // Stack protector
        match self.stack_protector {
            StackProtector::None => flags.push("-C stack-protector=none".to_string()),
            StackProtector::Normal => flags.push("-C stack-protector=normal".to_string()),
            StackProtector::Strong => flags.push("-C stack-protector=strong".to_string()),
            StackProtector::All => flags.push("-C stack-protector=all".to_string()),
        }

        // Stack clash protection
        if self.stack_clash_protection {
            flags.push("-C stack-clash-protection".to_string());
        }

        // RELRO
        match self.relro {
            RelroLevel::None => flags.push("-C relro=none".to_string()),
            RelroLevel::Partial => flags.push("-C relro=partial".to_string()),
            RelroLevel::Full => flags.push("-C relro=full".to_string()),
        }

        // BIND_NOW
        if self.bind_now {
            flags.push("-C bind-now".to_string());
        }

        // PIE
        if self.pie {
            flags.push("-C prefer-dynamic".to_string());
            flags.push("-C relocation-model=pie".to_string());
        }

        // LTO
        match self.lto {
            LtoLevel::Off => flags.push("-C lto=off".to_string()),
            LtoLevel::Thin => flags.push("-C lto=thin".to_string()),
            LtoLevel::Full => flags.push("-C lto=full".to_string()),
            LtoLevel::Fat => flags.push("-C lto=fat".to_string()),
        }

        // Sanitizers
        if self.sanitize_address {
            flags.push("-Z sanitizer=address".to_string());
        }
        if self.sanitize_memory {
            flags.push("-Z sanitizer=memory".to_string());
        }
        if self.sanitize_thread {
            flags.push("-Z sanitizer=thread".to_string());
        }
        if self.sanitize_undefined {
            flags.push("-Z sanitizer=undefined".to_string());
        }
        if self.sanitize_cfi {
            flags.push("-Z sanitizer=cfi".to_string());
        }
        if self.sanitize_shadow_call_stack {
            flags.push("-Z sanitizer=shadow-call-stack".to_string());
        }

        // Warnings
        if self.warn_format_security {
            flags.push("-Wformat-security".to_string());
        }
        if self.warn_array_bounds {
            flags.push("-Warray-bounds".to_string());
        }
        if self.warn_stringop_overflow {
            flags.push("-Wstringop-overflow".to_string());
        }

        // Custom flags
        flags.extend(self.custom_flags.iter().cloned());

        flags
    }

    /// Convert to C/C++ compiler flags (clang/gcc)
    pub fn to_cc_flags(&self) -> Vec<String> {
        let mut flags = Vec::new();

        // FORTIFY_SOURCE
        if let Some(level) = self.fortify_source {
            flags.push(format!("-D_FORTIFY_SOURCE={}", level));
            if level >= 2 {
                flags.push("-fstack-protector-strong".to_string());
            } else if level >= 1 {
                flags.push("-fstack-protector".to_string());
            }
        }

        // Stack protector
        match self.stack_protector {
            StackProtector::None => flags.push("-fno-stack-protector".to_string()),
            StackProtector::Normal => flags.push("-fstack-protector".to_string()),
            StackProtector::Strong => flags.push("-fstack-protector-strong".to_string()),
            StackProtector::All => flags.push("-fstack-protector-all".to_string()),
        }

        // Stack clash protection
        if self.stack_clash_protection {
            flags.push("-fstack-clash-protection".to_string());
        }

        // CFI
        if self.cfi {
            flags.push("-fsanitize=cfi".to_string());
            flags.push("-fvisibility=hidden".to_string());
            if self.cfi_cross_dso {
                flags.push("-fsanitize=cfi-cross-dso".to_string());
            }
            if self.cfi_derived_cast {
                flags.push("-fsanitize=cfi-derived-cast".to_string());
            }
            if self.cfi_unrelated_cast {
                flags.push("-fsanitize=cfi-unrelated-cast".to_string());
            }
        }

        // Shadow Stack (CET)
        if self.shadow_stack {
            flags.push("-fcf-protection=full".to_string());
            if self.shadow_stack_strict {
                flags.push("-fcf-protection=check".to_string());
            }
        } else {
            flags.push("-fcf-protection=none".to_string());
        }

        // RELRO
        match self.relro {
            RelroLevel::None => flags.push("-Wl,-z,norelro".to_string()),
            RelroLevel::Partial => flags.push("-Wl,-z,relro".to_string()),
            RelroLevel::Full => flags.push("-Wl,-z,relro,-z,now".to_string()),
        }

        // PIE/PIC
        if self.pie {
            flags.push("-fPIE".to_string());
            flags.push("-pie".to_string());
        }
        if self.pic {
            flags.push("-fPIC".to_string());
        }

        // Frame pointer
        if self.fomit_frame_pointer {
            flags.push("-fomit-frame-pointer".to_string());
        } else {
            flags.push("-fno-omit-frame-pointer".to_string());
        }

        // Strict aliasing/overflow
        if self.strict_aliasing {
            flags.push("-fstrict-aliasing".to_string());
        }
        if self.strict_overflow {
            flags.push("-fstrict-overflow".to_string());
        }

        // Null pointer checks
        if self.delete_null_pointer_checks {
            flags.push("-fdelete-null-pointer-checks".to_string());
        }

        // LTO
        match self.lto {
            LtoLevel::Off => flags.push("-fno-lto".to_string()),
            LtoLevel::Thin => flags.push("-flto=thin".to_string()),
            LtoLevel::Full => flags.push("-flto".to_string()),
            LtoLevel::Fat => flags.push("-flto=full".to_string()),
        }

        // Sanitizers
        if self.sanitize_address {
            flags.push("-fsanitize=address".to_string());
        }
        if self.sanitize_memory {
            flags.push("-fsanitize=memory".to_string());
        }
        if self.sanitize_thread {
            flags.push("-fsanitize=thread".to_string());
        }
        if self.sanitize_undefined {
            flags.push("-fsanitize=undefined".to_string());
        }
        if self.sanitize_cfi {
            flags.push("-fsanitize=cfi".to_string());
        }
        if self.sanitize_shadow_call_stack {
            flags.push("-fsanitize=shadow-call-stack".to_string());
        }

        // Warnings
        if self.warn_format_security {
            flags.push("-Wformat-security".to_string());
        }
        if self.warn_array_bounds {
            flags.push("-Warray-bounds".to_string());
        }
        if self.warn_stringop_overflow {
            flags.push("-Wstringop-overflow".to_string());
        }

        // Branch protection (ARM)
        match self.branch_protection {
            BranchProtection::None => {}
            BranchProtection::Standard => flags.push("-mbranch-protection=standard".to_string()),
            BranchProtection::PacRet => flags.push("-mbranch-protection=pac-ret".to_string()),
            BranchProtection::Bti => flags.push("-mbranch-protection=bti".to_string()),
            BranchProtection::PacRetBti => flags.push("-mbranch-protection=pac-ret+bti".to_string()),
        }

        // BTI and PAC (ARM)
        if self.bt_i {
            flags.push("-mbranch-protection=bti".to_string());
        }
        if self.pac_ret {
            flags.push("-msign-return-address=all".to_string());
        }

        // Custom flags
        flags.extend(self.custom_flags.iter().cloned());

        flags
    }

    /// Convert to linker flags
    pub fn to_linker_flags(&self) -> Vec<String> {
        let mut flags = Vec::new();

        // RELRO
        match self.relro {
            RelroLevel::None => flags.push("-Wl,-z,norelro".to_string()),
            RelroLevel::Partial => flags.push("-Wl,-z,relro".to_string()),
            RelroLevel::Full => flags.push("-Wl,-z,relro,-z,now".to_string()),
        }

        // BIND_NOW
        if self.bind_now {
            flags.push("-Wl,-z,now".to_string());
        }

        // PIE
        if self.pie {
            flags.push("-Wl,-pie".to_string());
        }

        // Stack protector
        match self.stack_protector {
            StackProtector::None => {}
            StackProtector::Normal => flags.push("-Wl,-z,stack-protector".to_string()),
            StackProtector::Strong => flags.push("-Wl,-z,stack-protector=strong".to_string()),
            StackProtector::All => flags.push("-Wl,-z,stack-protector=all".to_string()),
        }

        // Custom flags
        flags.extend(self.custom_flags.iter().cloned());

        flags
    }

    /// Add custom flag
    pub fn with_custom_flag(mut self, flag: String) -> Self {
        self.custom_flags.insert(flag);
        self
    }

    /// Validate flag compatibility
    pub fn validate(&self) -> Result<(), String> {
        // Check for conflicts
        if self.sanitize_address && self.sanitize_memory {
            return Err("Cannot use AddressSanitizer and MemorySanitizer together".to_string());
        }
        if self.sanitize_address && self.sanitize_thread {
            return Err("Cannot use AddressSanitizer and ThreadSanitizer together".to_string());
        }
        if self.sanitize_memory && self.sanitize_thread {
            return Err("Cannot use MemorySanitizer and ThreadSanitizer together".to_string());
        }

        // Shadow stack requires CFI
        if self.shadow_stack && !self.cfi {
            return Err("Shadow stack requires CFI to be enabled".to_string());
        }

        Ok(())
    }
}

/// Generate hardening flags for a target
pub fn generate_hardening_flags(
    target: &str,
    level: super::HardeningLevel,
) -> Result<CompilerFlags, String> {
    let mut flags = CompilerFlags::for_level(level);
    
    // Target-specific adjustments
    if target.contains("aarch64") || target.contains("arm64") {
        // ARM64: enable BTI and PAC
        flags.bt_i = true;
        flags.pac_ret = true;
        flags.branch_protection = BranchProtection::PacRetBti;
    } else if target.contains("x86_64") {
        // x86_64: enable CET shadow stacks
        flags.shadow_stack = true;
    } else if target.contains("riscv64") {
        // RISC-V: enable CFI
        flags.cfi = true;
    }

    flags.validate()?;
    Ok(flags)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compiler_flags_levels() {
        let minimal = CompilerFlags::minimal();
        assert_eq!(minimal.fortify_source, Some(1));
        assert_eq!(minimal.stack_protector, StackProtector::Normal);

        let standard = CompilerFlags::standard();
        assert_eq!(standard.fortify_source, Some(2));
        assert!(standard.cfi);
        assert!(standard.shadow_stack);
        assert_eq!(standard.stack_protector, StackProtector::Strong);

        let high = CompilerFlags::high();
        assert_eq!(high.fortify_source, Some(3));
        assert!(high.sanitize_undefined);
        assert_eq!(high.lto, LtoLevel::Full);
    }

    #[test]
    fn test_rustc_flags() {
        let flags = CompilerFlags::standard().to_rustc_flags();
        assert!(flags.iter().any(|f| f.contains("fortify-source")));
        assert!(flags.iter().any(|f| f.contains("control-flow-integrity")));
        assert!(flags.iter().any(|f| f.contains("shadow-call-stack")));
    }

    #[test]
    fn test_cc_flags() {
        let flags = CompilerFlags::standard().to_cc_flags();
        assert!(flags.iter().any(|f| f.contains("_FORTIFY_SOURCE")));
        assert!(flags.iter().any(|f| f.contains("stack-protector-strong")));
        assert!(flags.iter().any(|f| f.contains("cf-protection")));
    }

    #[test]
    fn test_validation() {
        let mut flags = CompilerFlags::standard();
        flags.sanitize_address = true;
        flags.sanitize_memory = true;
        assert!(flags.validate().is_err());

        let mut flags = CompilerFlags::standard();
        flags.shadow_stack = true;
        flags.cfi = false;
        assert!(flags.validate().is_err());
    }
}