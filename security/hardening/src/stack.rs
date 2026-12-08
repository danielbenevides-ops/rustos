//! Stack Protection Hardening
//!
//! Provides comprehensive stack clash protection, stack smashing protection,
//! and stack layout randomization.

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use alloc::format;
use alloc::collections::BTreeMap;
use serde::{Serialize, Deserialize};

/// Stack protection configuration
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StackProtection {
    // Stack smashing protection (SSP)
    pub ssp: SspConfig,

    // Stack clash protection
    pub clash_protection: ClashProtectionConfig,

    // Stack layout randomization
    pub layout_randomization: LayoutRandomizationConfig,

    // Stack guard pages
    pub guard_pages: GuardPagesConfig,

    // Stack size limits
    pub size_limits: SizeLimitsConfig,

    // Shadow stack (CET)
    pub shadow_stack: ShadowStackConfig,

    // Stack leak protection
    pub leak_protection: LeakProtectionConfig,

    // Split stack
    pub split_stack: SplitStackConfig,

    // Custom settings
    pub custom: BTreeMap<String, String>,
}

/// Stack Smashing Protection configuration
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SspConfig {
    pub enabled: bool,
    pub level: SspLevel,
    pub canary_type: CanaryType,
    pub terminate_on_failure: bool,
    pub log_on_failure: bool,
}

impl Default for SspConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            level: SspLevel::Strong,
            canary_type: CanaryType::Random,
            terminate_on_failure: true,
            log_on_failure: true,
        }
    }
}

/// SSP levels
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SspLevel {
    None,
    Normal,
    Strong,
    All,
}

impl Default for SspLevel {
    fn default() -> Self {
        Self::Strong
    }
}

/// Canary types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CanaryType {
    Random,
    Terminator,
    Null,
    Custom(u64),
}

impl Default for CanaryType {
    fn default() -> Self {
        Self::Random
    }
}

/// Stack clash protection configuration
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ClashProtectionConfig {
    pub enabled: bool,
    pub probe_interval: u32,
    pub probe_stack_gap: bool,
    pub large_stack_frames: bool,
    pub alloca_protection: bool,
    pub vlA_protection: bool,  // Variable Length Array protection
}

impl Default for ClashProtectionConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            probe_interval: 4096,
            probe_stack_gap: true,
            large_stack_frames: true,
            alloca_protection: true,
            vlA_protection: true,
        }
    }
}

/// Stack layout randomization configuration
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LayoutRandomizationConfig {
    pub enabled: bool,
    pub offset_bits: u32,
    pub per_thread: bool,
    pub per_exec: bool,
    pub vdso_randomization: bool,
    pub vsyscall_randomization: bool,
}

impl Default for LayoutRandomizationConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            offset_bits: 16,
            per_thread: true,
            per_exec: true,
            vdso_randomization: true,
            vsyscall_randomization: true,
        }
    }
}

/// Stack guard pages configuration
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GuardPagesConfig {
    pub enabled: bool,
    pub pages_below: u32,
    pub pages_above: u32,
    pub randomize: bool,
    pub signal_on_overflow: bool,
}

impl Default for GuardPagesConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            pages_below: 1,
            pages_above: 1,
            randomize: true,
            signal_on_overflow: true,
        }
    }
}

/// Stack size limits configuration
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SizeLimitsConfig {
    pub max_stack_size: u64,
    pub default_stack_size: u64,
    pub min_stack_size: u64,
    pub guard_size: u64,
    pub rlimit_stack: u64,
}

impl Default for SizeLimitsConfig {
    fn default() -> Self {
        Self {
            max_stack_size: 8 * 1024 * 1024,      // 8MB
            default_stack_size: 2 * 1024 * 1024,  // 2MB
            min_stack_size: 128 * 1024,           // 128KB
            guard_size: 4096,                     // 4KB
            rlimit_stack: 8 * 1024 * 1024,        // 8MB
        }
    }
}

/// Shadow stack configuration (CET)
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShadowStackConfig {
    pub enabled: bool,
    pub user_shstk: bool,
    pub kernel_shstk: bool,
    pub strict: bool,
    pub no_track: bool,
    pub size: u64,
}

impl Default for ShadowStackConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            user_shstk: true,
            kernel_shstk: true,
            strict: true,
            no_track: false,
            size: 2 * 1024 * 1024,  // 2MB
        }
    }
}

/// Stack leak protection configuration
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LeakProtectionConfig {
    pub enabled: bool,
    pub erase_on_function_exit: bool,
    pub erase_on_syscall: bool,
    pub erase_on_context_switch: bool,
    pub metrics: bool,
}

impl Default for LeakProtectionConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            erase_on_function_exit: true,
            erase_on_syscall: true,
            erase_on_context_switch: true,
            metrics: false,
        }
    }
}

/// Split stack configuration
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SplitStackConfig {
    pub enabled: bool,
    pub min_split_size: u64,
    pub max_splits: u32,
    pub discontiguous: bool,
}

impl Default for SplitStackConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            min_split_size: 4096,
            max_splits: 1024,
            discontiguous: false,
        }
    }
}

impl StackProtection {
    /// Minimal stack protection
    pub fn minimal() -> Self {
        Self {
            ssp: SspConfig {
                enabled: true,
                level: SspLevel::Normal,
                canary_type: CanaryType::Random,
                terminate_on_failure: false,
                log_on_failure: true,
            },
            clash_protection: ClashProtectionConfig {
                enabled: false,
                ..Default::default()
            },
            layout_randomization: LayoutRandomizationConfig {
                enabled: true,
                offset_bits: 8,
                per_thread: false,
                per_exec: false,
                vdso_randomization: false,
                vsyscall_randomization: false,
            },
            guard_pages: GuardPagesConfig {
                enabled: true,
                pages_below: 1,
                pages_above: 0,
                randomize: false,
                signal_on_overflow: true,
            },
            size_limits: SizeLimitsConfig {
                max_stack_size: 8 * 1024 * 1024,
                default_stack_size: 2 * 1024 * 1024,
                min_stack_size: 64 * 1024,
                guard_size: 4096,
                rlimit_stack: 8 * 1024 * 1024,
            },
            shadow_stack: ShadowStackConfig {
                enabled: false,
                ..Default::default()
            },
            leak_protection: LeakProtectionConfig {
                enabled: false,
                ..Default::default()
            },
            split_stack: SplitStackConfig::default(),
            ..Default::default()
        }
    }

    /// Standard stack protection (recommended)
    pub fn standard() -> Self {
        Self {
            ssp: SspConfig {
                enabled: true,
                level: SspLevel::Strong,
                canary_type: CanaryType::Random,
                terminate_on_failure: true,
                log_on_failure: true,
            },
            clash_protection: ClashProtectionConfig {
                enabled: true,
                probe_interval: 4096,
                probe_stack_gap: true,
                large_stack_frames: true,
                alloca_protection: true,
                vlA_protection: true,
            },
            layout_randomization: LayoutRandomizationConfig {
                enabled: true,
                offset_bits: 16,
                per_thread: true,
                per_exec: true,
                vdso_randomization: true,
                vsyscall_randomization: false,
            },
            guard_pages: GuardPagesConfig {
                enabled: true,
                pages_below: 1,
                pages_above: 1,
                randomize: true,
                signal_on_overflow: true,
            },
            size_limits: SizeLimitsConfig {
                max_stack_size: 8 * 1024 * 1024,
                default_stack_size: 2 * 1024 * 1024,
                min_stack_size: 128 * 1024,
                guard_size: 8192,
                rlimit_stack: 8 * 1024 * 1024,
            },
            shadow_stack: ShadowStackConfig {
                enabled: true,
                user_shstk: true,
                kernel_shstk: true,
                strict: true,
                no_track: false,
                size: 2 * 1024 * 1024,
            },
            leak_protection: LeakProtectionConfig {
                enabled: true,
                erase_on_function_exit: true,
                erase_on_syscall: true,
                erase_on_context_switch: true,
                metrics: false,
            },
            split_stack: SplitStackConfig {
                enabled: true,
                min_split_size: 4096,
                max_splits: 1024,
                discontiguous: false,
            },
            ..Default::default()
        }
    }

    /// High stack protection
    pub fn high() -> Self {
        let mut config = Self::standard();
        config.ssp.level = SspLevel::All;
        config.clash_protection.probe_interval = 1024;
        config.layout_randomization.offset_bits = 24;
        config.guard_pages.pages_below = 2;
        config.guard_pages.pages_above = 2;
        config.size_limits.guard_size = 16384;
        config.shadow_stack.strict = true;
        config.shadow_stack.size = 4 * 1024 * 1024;
        config.leak_protection.erase_on_context_switch = true;
        config.leak_protection.metrics = true;
        config.split_stack.max_splits = 4096;
        config
    }

    /// Maximum stack protection
    pub fn maximum() -> Self {
        let mut config = Self::high();
        config.ssp.level = SspLevel::All;
        config.clash_protection.probe_interval = 512;
        config.layout_randomization.offset_bits = 32;
        config.layout_randomization.vdso_randomization = true;
        config.layout_randomization.vsyscall_randomization = true;
        config.guard_pages.pages_below = 4;
        config.guard_pages.pages_above = 4;
        config.size_limits.guard_size = 65536;
        config.shadow_stack.size = 8 * 1024 * 1024;
        config.leak_protection.erase_on_function_exit = true;
        config.leak_protection.erase_on_syscall = true;
        config.leak_protection.erase_on_context_switch = true;
        config.leak_protection.metrics = true;
        config.split_stack.enabled = true;
        config.split_stack.max_splits = 8192;
        config.split_stack.discontiguous = true;
        config
    }

    /// Convert to kernel command line parameters
    pub fn to_cmdline(&self) -> Vec<String> {
        let mut params = Vec::new();

        // Stack smashing protection
        if self.ssp.enabled {
            match self.ssp.level {
                SspLevel::None => params.push("stackprotector=off".to_string()),
                SspLevel::Normal => params.push("stackprotector=normal".to_string()),
                SspLevel::Strong => params.push("stackprotector=strong".to_string()),
                SspLevel::All => params.push("stackprotector=all".to_string()),
            }
        }

        // Stack clash protection
        if self.clash_protection.enabled {
            params.push("stack_clash_protection=on".to_string());
        }

        // Stack layout randomization
        if self.layout_randomization.enabled {
            params.push(format!("stack_randomization_bits={}", self.layout_randomization.offset_bits));
        }
        if self.layout_randomization.vdso_randomization {
            params.push("vdso_randomization=on".to_string());
        }
        if self.layout_randomization.vsyscall_randomization {
            params.push("vsyscall_randomization=on".to_string());
        }

        // Guard pages
        if self.guard_pages.enabled {
            params.push(format!("stack_guard_pages_below={}", self.guard_pages.pages_below));
            params.push(format!("stack_guard_pages_above={}", self.guard_pages.pages_above));
        }

        // Shadow stack
        if self.shadow_stack.enabled {
            params.push("shadow_stack=on".to_string());
            if self.shadow_stack.strict {
                params.push("shadow_stack_strict=on".to_string());
            }
            if self.shadow_stack.user_shstk {
                params.push("user_shstk=on".to_string());
            }
            if self.shadow_stack.kernel_shstk {
                params.push("kernel_shstk=on".to_string());
            }
        }

        // Stack leak protection
        if self.leak_protection.enabled {
            params.push("stack_leak_protection=on".to_string());
        }

        // Split stack
        if self.split_stack.enabled {
            params.push("split_stack=on".to_string());
        }

        // Custom parameters
        for (key, value) in &self.custom {
            params.push(format!("{}={}", key, value));
        }

        params
    }

    /// Generate sysctl settings for stack protection
    pub fn to_sysctl(&self) -> BTreeMap<String, String> {
        let mut sysctls = BTreeMap::new();

        // Stack size limits
        sysctls.insert("vm.max_stack_size".to_string(), self.size_limits.max_stack_size.to_string());
        sysctls.insert("vm.default_stack_size".to_string(), self.size_limits.default_stack_size.to_string());
        sysctls.insert("vm.min_stack_size".to_string(), self.size_limits.min_stack_size.to_string());
        sysctls.insert("vm.stack_guard_size".to_string(), self.size_limits.guard_size.to_string());

        // Stack leak protection
        if self.leak_protection.enabled {
            sysctls.insert("kernel.stack_leak_protection".to_string(), "1".to_string());
        }
        if self.leak_protection.metrics {
            sysctls.insert("kernel.stack_leak_metrics".to_string(), "1".to_string());
        }

        // Custom sysctls
        for (key, value) in &self.custom {
            sysctls.insert(key.clone(), value.clone());
        }

        sysctls
    }
}

/// Generate stack protection for hardening level
pub fn generate_stack_protection(level: super::HardeningLevel) -> StackProtection {
    match level {
        super::HardeningLevel::Minimal => StackProtection::minimal(),
        super::HardeningLevel::Standard => StackProtection::standard(),
        super::HardeningLevel::High => StackProtection::high(),
        super::HardeningLevel::Maximum => StackProtection::maximum(),
        super::HardeningLevel::Custom => StackProtection::default(),
    }
}

/// Stack protection compiler flags
pub fn compiler_flags(config: &StackProtection) -> Vec<String> {
    let mut flags = Vec::new();

    // Stack protector
    if config.ssp.enabled {
        match config.ssp.level {
            SspLevel::None => flags.push("-fno-stack-protector".to_string()),
            SspLevel::Normal => flags.push("-fstack-protector".to_string()),
            SspLevel::Strong => flags.push("-fstack-protector-strong".to_string()),
            SspLevel::All => flags.push("-fstack-protector-all".to_string()),
        }
    }

    // Stack clash protection
    if config.clash_protection.enabled {
        flags.push("-fstack-clash-protection".to_string());
    }

    // Stack layout randomization
    if config.layout_randomization.enabled {
        flags.push("-fstack-reuse=none".to_string());
    }

    // Split stack
    if config.split_stack.enabled {
        flags.push("-fsplit-stack".to_string());
    }

    // Shadow stack
    if config.shadow_stack.enabled {
        flags.push("-fcf-protection=full".to_string());
    }

    flags
}

/// Linker flags for stack protection
pub fn linker_flags(config: &StackProtection) -> Vec<String> {
    let mut flags = Vec::new();

    // Stack size
    flags.push(format!("-Wl,-z,stack-size={}", config.size_limits.default_stack_size));

    // Guard pages
    if config.guard_pages.enabled {
        flags.push("-Wl,-z,guard-pages".to_string());
    }

    // Shadow stack
    if config.shadow_stack.enabled {
        flags.push("-Wl,-z,shstk".to_string());
    }

    flags
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stack_protection_levels() {
        let minimal = StackProtection::minimal();
        assert_eq!(minimal.ssp.level, SspLevel::Normal);
        assert!(!minimal.clash_protection.enabled);
        assert!(!minimal.shadow_stack.enabled);

        let standard = StackProtection::standard();
        assert_eq!(standard.ssp.level, SspLevel::Strong);
        assert!(standard.clash_protection.enabled);
        assert!(standard.shadow_stack.enabled);
        assert!(standard.leak_protection.enabled);

        let high = StackProtection::high();
        assert_eq!(high.ssp.level, SspLevel::All);
        assert_eq!(high.clash_protection.probe_interval, 1024);
        assert_eq!(high.layout_randomization.offset_bits, 24);
    }

    #[test]
    fn test_cmdline_generation() {
        let config = StackProtection::standard();
        let cmdline = config.to_cmdline();
        assert!(cmdline.iter().any(|p| p.contains("stackprotector=strong")));
        assert!(cmdline.iter().any(|p| p.contains("stack_clash_protection=on")));
        assert!(cmdline.iter().any(|p| p.contains("shadow_stack=on")));
    }

    #[test]
    fn test_compiler_flags() {
        let config = StackProtection::standard();
        let flags = compiler_flags(&config);
        assert!(flags.iter().any(|f| f.contains("stack-protector-strong")));
        assert!(flags.iter().any(|f| f.contains("stack-clash-protection")));
    }

    #[test]
    fn test_linker_flags() {
        let config = StackProtection::standard();
        let flags = linker_flags(&config);
        assert!(flags.iter().any(|f| f.contains("stack-size")));
    }
}