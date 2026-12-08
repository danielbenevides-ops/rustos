//! Compiler and Kernel Hardening for RUSTOS
//!
//! This crate provides comprehensive hardening configuration including:
//! - Compiler flags (FORTIFY_SOURCE, CFI, Shadow Stack, etc.)
//! - Kernel hardening (KPTI, Spectre/Meltdown mitigations)
//! - Memory protection (W^X, ASLR, RELRO)
//! - Stack clash protection

pub mod compiler;
pub mod kernel;
pub mod memory;
pub mod stack;

// Re-exports
pub use compiler::{CompilerFlags, StackProtector, RelroLevel, LtoLevel, BranchProtection, generate_hardening_flags};
pub use kernel::{KernelHardening, SysctlHardening, KptiMode, SpectreV1Mitigation, SpectreV2Mitigation, 
                 MeltdownMitigation, SpecStoreBypassMitigation, L1tfMitigation, MdsMitigation, TaaMitigation,
                 ItlbMultihitMitigation, SrsoMitigation, MmioStaleDataMitigation, RegbleedMitigation,
                 IbrsMode, IbpbMode, StibpMode, SsbdMode, LockdownMode, HardenUsercopyMode, StackLeakMode,
                 RpFilterMode, KptrRestrictMode, PerfEventParanoidLevel, PtraceScope, SysrqMode, VaSpaceMode,
                 generate_kernel_cmdline, generate_sysctl_config};
pub use memory::{MemoryProtection, AslrLevel, StackGuardConfig, CanaryConfig, HeapProtectionConfig, MallocCheckLevel,
                 CetConfig, MteConfig, generate_memory_protection, check_hardware_support, HardwareSupport};
pub use stack::{StackProtection, SspConfig, ClashProtectionConfig, LayoutRandomizationConfig, GuardPagesConfig,
                SizeLimitsConfig, ShadowStackConfig, LeakProtectionConfig, SplitStackConfig, SspLevel, CanaryType,
                generate_stack_protection, compiler_flags, linker_flags};

// Main types and functions
pub use crate::{
    HardeningLevel,
    HardeningConfig,
    HardeningError,
    init,
    check_support,
    recommended_config,
};