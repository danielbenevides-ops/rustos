//! Memory Protection Hardening
//!
//! Provides memory protection configuration including W^X, ASLR, RELRO,
//! and other memory safety features.

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use alloc::format;
use alloc::collections::BTreeMap;
use serde::{Serialize, Deserialize};

/// Memory protection configuration
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MemoryProtection {
    // W^X (Write XOR Execute)
    pub wxorx: bool,
    pub wxorx_enforce: bool,

    // ASLR (Address Space Layout Randomization)
    pub aslr: AslrLevel,
    pub aslr_heap: bool,
    pub aslr_stack: bool,
    pub aslr_mmap: bool,
    pub aslr_vdso: bool,
    pub aslr_vsyscall: bool,
    pub aslr_entropy_bits: u32,

    // RELRO (RELocation Read-Only)
    pub relro: RelroLevel,
    pub bind_now: bool,

    // Stack protection
    pub stack_guard: StackGuardConfig,
    pub stack_clash_protection: bool,
    pub split_stack: bool,

    // Heap protection
    pub heap_protection: HeapProtectionConfig,
    pub malloc_check: MallocCheckLevel,
    pub malloc_perturb: bool,

    // Memory allocation hardening
    pub page_poisoning: bool,
    pub slab_quarantine: bool,
    pub slab_quarantine_size: u32,
    pub alloc_guard: bool,

    // Kernel memory protection
    pub kernel_text_ro: bool,
    pub kernel_data_rwx: bool,
    pub kernel_rodata_ro: bool,
    pub kernel_modules_ro: bool,
    pub kernel_strict_rwx: bool,

    // User memory protection
    pub user_mmap_min_addr: u64,
    pub user_mmap_rnd_bits: u32,
    pub user_mmap_rnd_compat_bits: u32,
    pub user_unprivileged_userfaultfd: bool,

    // Hardware features
    pub smep: bool,  // Supervisor Mode Execution Prevention
    pub smap: bool,  // Supervisor Mode Access Prevention
    pub umip: bool,  // User Mode Instruction Prevention
    pub cet: CetConfig,  // Control-flow Enforcement Technology
    pub mte: MteConfig,  // Memory Tagging Extension
    pub hwpkeys: bool,  // Hardware PKEYs
    pub pku: bool,  // Protection Keys for Userspace

    // Custom settings
    pub custom: BTreeMap<String, String>,
}

/// ASLR levels
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AslrLevel {
    Disabled = 0,
    Conservative = 1,
    Full = 2,
}

impl Default for AslrLevel {
    fn default() -> Self {
        Self::Full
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

/// Stack guard configuration
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StackGuardConfig {
    pub enabled: bool,
    pub size: u32,
    pub random_offset: bool,
    pub canary: CanaryConfig,
}

/// Stack canary configuration
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CanaryConfig {
    pub enabled: bool,
    pub strong: bool,
    pub regenerate_on_fork: bool,
    pub terminate_on_failure: bool,
}

impl Default for CanaryConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            strong: true,
            regenerate_on_fork: true,
            terminate_on_failure: true,
        }
    }
}

/// Heap protection configuration
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HeapProtectionConfig {
    pub enabled: bool,
    pub guard_pages: bool,
    pub redzone: bool,
    pub quarantine: bool,
    pub quarantine_size: u32,
    pub randomization: bool,
    pub metadata_protection: bool,
}

/// Malloc check levels
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MallocCheckLevel {
    None = 0,
    Basic = 1,
    Extended = 2,
    Abort = 3,
}

impl Default for MallocCheckLevel {
    fn default() -> Self {
        Self::Abort
    }
}

/// CET (Control-flow Enforcement Technology) configuration
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CetConfig {
    pub enabled: bool,
    pub shadow_stacks: bool,
    pub ibt: bool,  // Indirect Branch Tracking
    pub shstk: bool,  // Shadow Stack
    pub no_track: bool,
    pub user_shstk: bool,
}

impl Default for CetConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            shadow_stacks: true,
            ibt: true,
            shstk: true,
            no_track: false,
            user_shstk: true,
        }
    }
}

/// MTE (Memory Tagging Extension) configuration
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MteConfig {
    pub enabled: bool,
    pub synchronous: bool,
    pub asymmetric: bool,
    pub stack_tagging: bool,
    pub heap_tagging: bool,
}

impl Default for MteConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            synchronous: true,
            asymmetric: false,
            stack_tagging: true,
            heap_tagging: true,
        }
    }
}

impl MemoryProtection {
    /// Minimal memory protection
    pub fn minimal() -> Self {
        Self {
            wxorx: true,
            wxorx_enforce: false,
            aslr: AslrLevel::Conservative,
            aslr_heap: true,
            aslr_stack: true,
            aslr_mmap: true,
            aslr_vdso: false,
            aslr_vsyscall: false,
            aslr_entropy_bits: 28,
            relro: RelroLevel::Partial,
            bind_now: false,
            stack_guard: StackGuardConfig {
                enabled: true,
                size: 4096,
                random_offset: false,
                canary: CanaryConfig {
                    enabled: true,
                    strong: false,
                    regenerate_on_fork: false,
                    terminate_on_failure: false,
                },
            },
            stack_clash_protection: false,
            split_stack: false,
            heap_protection: HeapProtectionConfig {
                enabled: true,
                guard_pages: false,
                redzone: false,
                quarantine: false,
                quarantine_size: 0,
                randomization: false,
                metadata_protection: false,
            },
            malloc_check: MallocCheckLevel::Basic,
            malloc_perturb: false,
            page_poisoning: false,
            slab_quarantine: false,
            slab_quarantine_size: 0,
            alloc_guard: false,
            kernel_text_ro: true,
            kernel_data_rwx: true,
            kernel_rodata_ro: true,
            kernel_modules_ro: false,
            kernel_strict_rwx: false,
            user_mmap_min_addr: 65536,
            user_mmap_rnd_bits: 28,
            user_mmap_rnd_compat_bits: 8,
            user_unprivileged_userfaultfd: false,
            smep: true,
            smap: true,
            umip: true,
            cet: CetConfig::default(),
            mte: MteConfig::default(),
            hwpkeys: false,
            pku: false,
            ..Default::default()
        }
    }

    /// Standard memory protection (recommended)
    pub fn standard() -> Self {
        let mut config = Self::minimal();
        config.wxorx_enforce = true;
        config.aslr = AslrLevel::Full;
        config.aslr_vdso = true;
        config.aslr_entropy_bits = 32;
        config.relro = RelroLevel::Full;
        config.bind_now = true;
        config.stack_guard = StackGuardConfig {
            enabled: true,
            size: 8192,
            random_offset: true,
            canary: CanaryConfig {
                enabled: true,
                strong: true,
                regenerate_on_fork: true,
                terminate_on_failure: true,
            },
        };
        config.stack_clash_protection = true;
        config.split_stack = true;
        config.heap_protection = HeapProtectionConfig {
            enabled: true,
            guard_pages: true,
            redzone: true,
            quarantine: true,
            quarantine_size: 1024,
            randomization: true,
            metadata_protection: true,
        };
        config.malloc_check = MallocCheckLevel::Abort;
        config.malloc_perturb = true;
        config.page_poisoning = true;
        config.slab_quarantine = true;
        config.slab_quarantine_size = 1024;
        config.alloc_guard = true;
        config.kernel_data_rwx = false;
        config.kernel_modules_ro = true;
        config.kernel_strict_rwx = true;
        config.user_mmap_min_addr = 65536;
        config.user_mmap_rnd_bits = 32;
        config.user_mmap_rnd_compat_bits = 16;
        config.user_unprivileged_userfaultfd = false;
        config.cet = CetConfig {
            enabled: true,
            shadow_stacks: true,
            ibt: true,
            shstk: true,
            no_track: false,
            user_shstk: true,
        };
        config.mte = MteConfig {
            enabled: true,
            synchronous: true,
            asymmetric: false,
            stack_tagging: true,
            heap_tagging: true,
        };
        config.hwpkeys = true;
        config.pku = true;
        config
    }

    /// High memory protection
    pub fn high() -> Self {
        let mut config = Self::standard();
        config.wxorx_enforce = true;
        config.aslr_entropy_bits = 48;
        config.stack_guard.size = 16384;
        config.heap_protection.quarantine_size = 4096;
        config.slab_quarantine_size = 4096;
        config.user_mmap_min_addr = 1048576;  // 1MB
        config.cet.no_track = false;
        config.mte.asymmetric = true;
        config
    }

    /// Maximum memory protection
    pub fn maximum() -> Self {
        let mut config = Self::high();
        config.aslr_vsyscall = true;
        config.aslr_entropy_bits = 52;
        config.user_mmap_min_addr = 4194304;  // 4MB
        config.mte.synchronous = true;
        config.mte.asymmetric = true
    }

    /// Convert to kernel command line parameters
    pub fn to_cmdline(&self) -> Vec<String> {
        let mut params = Vec::new();

        // W^X
        if self.wxorx {
            params.push("wxorx=on".to_string());
        }
        if self.wxorx_enforce {
            params.push("wxorx_enforce=on".to_string());
        }

        // ASLR
        match self.aslr {
            AslrLevel::Disabled => params.push("aslr=off".to_string()),
            AslrLevel::Conservative => params.push("aslr=conservative".to_string()),
            AslrLevel::Full => params.push("aslr=full".to_string()),
        }

        if self.aslr_heap {
            params.push("aslr_heap=on".to_string());
        }
        if self.aslr_stack {
            params.push("aslr_stack=on".to_string());
        }
        if self.aslr_mmap {
            params.push("aslr_mmap=on".to_string());
        }
        if self.aslr_vdso {
            params.push("aslr_vdso=on".to_string());
        }
        if self.aslr_vsyscall {
            params.push("aslr_vsyscall=on".to_string());
        }

        // ASLR entropy
        if self.aslr_entropy_bits > 0 {
            params.push(format!("aslr_entropy_bits={}", self.aslr_entropy_bits));
        }

        // RELRO
        match self.relro {
            RelroLevel::None => params.push("relro=off".to_string()),
            RelroLevel::Partial => params.push("relro=partial".to_string()),
            RelroLevel::Full => params.push("relro=full".to_string()),
        }

        if self.bind_now {
            params.push("bind_now=on".to_string());
        }

        // Stack protection
        if self.stack_clash_protection {
            params.push("stack_clash_protection=on".to_string());
        }
        if self.split_stack {
            params.push("split_stack=on".to_string());
        }

        // Heap protection
        if self.heap_protection.enabled {
            params.push("heap_protection=on".to_string());
        }
        if self.heap_protection.guard_pages {
            params.push("heap_guard_pages=on".to_string());
        }
        if self.heap_protection.quarantine {
            params.push(format!("heap_quarantine_size={}", self.heap_protection.quarantine_size));
        }

        // Page poisoning
        if self.page_poisoning {
            params.push("page_poison=on".to_string());
        }

        // Slab quarantine
        if self.slab_quarantine {
            params.push(format!("slab_quarantine_size={}", self.slab_quarantine_size));
        }

        // Kernel memory protection
        if self.kernel_text_ro {
            params.push("kernel_text_ro=on".to_string());
        }
        if self.kernel_rodata_ro {
            params.push("kernel_rodata_ro=on".to_string());
        }
        if self.kernel_modules_ro {
            params.push("kernel_modules_ro=on".to_string());
        }
        if self.kernel_strict_rwx {
            params.push("kernel_strict_rwx=on".to_string());
        }

        // Hardware features
        if self.smep {
            params.push("smep=on".to_string());
        }
        if self.smap {
            params.push("smap=on".to_string());
        }
        if self.umip {
            params.push("umip=on".to_string());
        }
        if self.cet.enabled {
            params.push("cet=on".to_string());
        }
        if self.mte.enabled {
            params.push("mte=on".to_string());
        }
        if self.hwpkeys {
            params.push("hwpkeys=on".to_string());
        }
        if self.pku {
            params.push("pku=on".to_string());
        }

        // Custom parameters
        for (key, value) in &self.custom {
            params.push(format!("{}={}", key, value));
        }

        params
    }

    /// Generate sysctl settings for memory protection
    pub fn to_sysctl(&self) -> BTreeMap<String, String> {
        let mut sysctls = BTreeMap::new();

        sysctls.insert("vm.mmap_min_addr".to_string(), self.user_mmap_min_addr.to_string());
        sysctls.insert("vm.mmap_rnd_bits".to_string(), self.user_mmap_rnd_bits.to_string());
        sysctls.insert("vm.mmap_rnd_compat_bits".to_string(), self.user_mmap_rnd_compat_bits.to_string());
        sysctls.insert("vm.unprivileged_userfaultfd".to_string(), (self.user_unprivileged_userfaultfd as u32).to_string());

        // Malloc settings
        sysctls.insert("vm.malloc_check".to_string(), (self.malloc_check as u32).to_string());
        if self.malloc_perturb {
            sysctls.insert("vm.malloc_perturb".to_string(), "1".to_string());
        }

        // Custom sysctls
        for (key, value) in &self.custom {
            sysctls.insert(key.clone(), value.clone());
        }

        sysctls
    }
}

/// Generate memory protection for hardening level
pub fn generate_memory_protection(level: super::HardeningLevel) -> MemoryProtection {
    match level {
        super::HardeningLevel::Minimal => MemoryProtection::minimal(),
        super::HardeningLevel::Standard => MemoryProtection::standard(),
        super::HardeningLevel::High => MemoryProtection::high(),
        super::HardeningLevel::Maximum => MemoryProtection::maximum(),
        super::HardeningLevel::Custom => MemoryProtection::default(),
    }
}

/// Check if hardware memory protection features are supported
#[cfg(feature = "std")]
pub fn check_hardware_support() -> HardwareSupport {
    let mut support = HardwareSupport::default();

    // Check CPU features from /proc/cpuinfo
    if let Ok(cpuinfo) = std::fs::read_to_string("/proc/cpuinfo") {
        let flags: Vec<&str> = cpuinfo.lines()
            .find(|l| l.starts_with("flags"))
            .map(|l| l.split_whitespace().skip(1).collect())
            .unwrap_or_default();

        support.smep = flags.iter().any(|f| *f == "smep");
        support.smap = flags.iter().any(|f| *f == "smap");
        support.umip = flags.iter().any(|f| *f == "umip");
        support.cet = flags.iter().any(|f| *f == "cet") || flags.iter().any(|f| *f == "shstk") || flags.iter().any(|f| *f == "ibt");
        support.mte = flags.iter().any(|f| *f == "mte");
        support.hwpkeys = flags.iter().any(|f| *f == "pku") || flags.iter().any(|f| *f == "ospke");
        support.pku = flags.iter().any(|f| *f == "pku");
    }

    support
}

/// Hardware memory protection support
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HardwareSupport {
    pub smep: bool,
    pub smap: bool,
    pub umip: bool,
    pub cet: bool,
    pub mte: bool,
    pub hwpkeys: bool,
    pub pku: bool,
}

impl HardwareSupport {
    /// Check if all required features are supported
    pub fn check_required(&self, required: &[&str]) -> Vec<String> {
        let mut missing = Vec::new();
        for feature in required {
            let supported = match *feature {
                "smep" => self.smep,
                "smap" => self.smap,
                "umip" => self.umip,
                "cet" => self.cet,
                "mte" => self.mte,
                "hwpkeys" => self.hwpkeys,
                "pku" => self.pku,
                _ => false,
            };
            if !supported {
                missing.push(feature.to_string());
            }
        }
        missing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_memory_protection_levels() {
        let minimal = MemoryProtection::minimal();
        assert!(minimal.wxorx);
        assert_eq!(minimal.aslr, AslrLevel::Conservative);
        assert_eq!(minimal.relro, RelroLevel::Partial);

        let standard = MemoryProtection::standard();
        assert!(standard.wxorx_enforce);
        assert_eq!(standard.aslr, AslrLevel::Full);
        assert_eq!(standard.relro, RelroLevel::Full);
        assert!(standard.bind_now);
        assert!(standard.stack_clash_protection);

        let high = MemoryProtection::high();
        assert_eq!(high.aslr_entropy_bits, 48);
        assert_eq!(high.heap_protection.quarantine_size, 4096);
    }

    #[test]
    fn test_cmdline_generation() {
        let config = MemoryProtection::standard();
        let cmdline = config.to_cmdline();
        assert!(cmdline.iter().any(|p| p.contains("aslr=full")));
        assert!(cmdline.iter().any(|p| p.contains("relro=full")));
        assert!(cmdline.iter().any(|p| p.contains("bind_now=on")));
        assert!(cmdline.iter().any(|p| p.contains("smep=on")));
        assert!(cmdline.iter().any(|p| p.contains("smap=on")));
    }

    #[test]
    fn test_sysctl_generation() {
        let config = MemoryProtection::standard();
        let sysctls = config.to_sysctl();
        assert!(sysctls.contains_key("vm.mmap_min_addr"));
        assert!(sysctls.contains_key("vm.mmap_rnd_bits"));
    }
}