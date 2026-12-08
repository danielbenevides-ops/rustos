//! Kernel Hardening Configuration
//!
//! Provides kernel command line parameters and sysctl settings for
//! security hardening including KPTI, Spectre/Meltdown mitigations, etc.

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use alloc::format;
use alloc::collections::BTreeMap;
use serde::{Serialize, Deserialize};

/// Kernel hardening configuration
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct KernelHardening {
    // Page table isolation
    pub kpti: KptiMode,
    pub pti: bool,  // Alias for kpti

    // Spectre/Meltdown mitigations
    pub spectre_v1: SpectreV1Mitigation,
    pub spectre_v2: SpectreV2Mitigation,
    pub meltdown: MeltdownMitigation,
    pub spec_store_bypass: SpecStoreBypassMitigation,
    pub l1tf: L1tfMitigation,
    pub mds: MdsMitigation,
    pub taa: TaaMitigation,
    pub itlb_multihit: ItlbMultihitMitigation,
    pub srso: SrsoMitigation,
    pub mmio_stale_data: MmioStaleDataMitigation,
    pub regbleed: RegbleedMitigation,

    // Speculative execution controls
    pub ibrs: IbrsMode,
    pub ibpb: IbpbMode,
    pub stibp: StibpMode,
    pub ssbd: SsbdMode,

    // Kernel self-protection
    pub lockdown: LockdownMode,
    pub module_sig_enforce: bool,
    pub kernel_sig_enforce: bool,
    pub kexec_verify: bool,
    pub hibernate_verify: bool,
    pub debug_rodata: bool,
    pub debug_set_module_ronx: bool,
    pub debug_credentials: bool,
    pub debug_list: bool,
    pub debug_pagealloc: bool,
    pub debug_object: bool,
    pub debug_kmemleak: bool,

    // Memory protection
    pub page_poisoning: bool,
    pub slab_merging: bool,
    pub kmalloc_harden: bool,
    pub init_on_alloc: bool,
    pub init_on_free: bool,
    pub zeroize_on_free: bool,
    pub refcount_full: bool,
    pub harden_usercopy: HardenUsercopyMode,
    pub harden_usercopy_whitelist: bool,
    pub fortify_source: bool,

    // Stack protection
    pub stack_protector: bool,
    pub stack_leak: StackLeakMode,
    pub vmmap_stack: bool,
    pub refcount: bool,

    // Sysctl hardening
    pub sysctl: SysctlHardening,

    // BPF hardening
    pub bpf_jit_harden: bool,
    pub bpf_jit_kallsyms: bool,
    pub bpf_lsm: bool,

    // Filesystem hardening
    pub fs_protected_hardlinks: bool,
    pub fs_protected_symlinks: bool,
    pub fs_protected_fifos: bool,
    pub fs_protected_regular: bool,

    // Network hardening
    pub net_ipv4_conf_all_accept_redirects: bool,
    pub net_ipv4_conf_all_send_redirects: bool,
    pub net_ipv4_conf_all_secure_redirects: bool,
    pub net_ipv4_conf_all_log_martians: bool,
    pub net_ipv4_conf_all_rp_filter: RpFilterMode,
    pub net_ipv4_tcp_syncookies: bool,
    pub net_ipv4_tcp_timestamps: bool,
    pub net_ipv4_icmp_echo_ignore_all: bool,
    pub net_ipv4_icmp_echo_ignore_broadcasts: bool,
    pub net_ipv4_icmp_ignore_bogus_error_responses: bool,
    pub net_ipv6_conf_all_accept_redirects: bool,
    pub net_ipv6_conf_all_router_solicitations: bool,
    pub net_ipv6_conf_all_forwarding: bool,

    // Custom parameters
    pub custom_params: BTreeMap<String, String>,
}

/// KPTI modes
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum KptiMode {
    Off,
    On,
    Auto,
}

impl Default for KptiMode {
    fn default() -> Self {
        Self::Auto
    }
}

/// Spectre V1 mitigation
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpectreV1Mitigation {
    Off,
    Auto,
    Force,
}

impl Default for SpectreV1Mitigation {
    fn default() -> Self {
        Self::Auto
    }
}

/// Spectre V2 mitigation
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpectreV2Mitigation {
    Off,
    Auto,
    Force,
    Retpoline,
    RetpolineAmd,
    Ibpb,
    IbpbAlways,
    Stibp,
    EnhancedIbrs,
}

impl Default for SpectreV2Mitigation {
    fn default() -> Self {
        Self::Auto
    }
}

/// Meltdown mitigation
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MeltdownMitigation {
    Off,
    Auto,
    Force,
    Pti,
}

impl Default for MeltdownMitigation {
    fn default() -> Self {
        Self::Auto
    }
}

/// Speculative Store Bypass mitigation
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpecStoreBypassMitigation {
    Off,
    Auto,
    Force,
    Seccomp,
    Prctl,
}

impl Default for SpecStoreBypassMitigation {
    fn default() -> Self {
        Self::Auto
    }
}

/// L1TF mitigation
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum L1tfMitigation {
    Off,
    Auto,
    Force,
    Flush,
    FlushNoSMT,
    Full,
    FullNoSMT,
}

impl Default for L1tfMitigation {
    fn default() -> Self {
        Self::Auto
    }
}

/// MDS mitigation
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MdsMitigation {
    Off,
    Auto,
    Force,
    Full,
    FullNoSMT,
}

impl Default for MdsMitigation {
    fn default() -> Self {
        Self::Auto
    }
}

/// TAA mitigation
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaaMitigation {
    Off,
    Auto,
    Force,
    TsxAsyncAbort,
    TsxAsyncAbortNoSMT,
}

impl Default for TaaMitigation {
    fn default() -> Self {
        Self::Auto
    }
}

/// ITLB multihit mitigation
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItlbMultihitMitigation {
    Off,
    Auto,
    Force,
    Flush,
    Disable,
}

impl Default for ItlbMultihitMitigation {
    fn default() -> Self {
        Self::Auto
    }
}

/// SRSO mitigation
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SrsoMitigation {
    Off,
    Auto,
    Force,
    Retpoline,
    RetpolineAmd,
    EnhancedIbrs,
}

impl Default for SrsoMitigation {
    fn default() -> Self {
        Self::Auto
    }
}

/// MMIO stale data mitigation
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MmioStaleDataMitigation {
    Off,
    Auto,
    Force,
    Full,
    FullNoSMT,
}

impl Default for MmioStaleDataMitigation {
    fn default() -> Self {
        Self::Auto
    }
}

/// Regbleed mitigation
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RegbleedMitigation {
    Off,
    Auto,
    Force,
    Ibpb,
    IbpbAlways,
}

impl Default for RegbleedMitigation {
    fn default() -> Self {
        Self::Auto
    }
}

/// IBRS modes
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IbrsMode {
    Off,
    On,
    Auto,
}

impl Default for IbrsMode {
    fn default() -> Self {
        Self::Auto
    }
}

/// IBPB modes
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IbpbMode {
    Off,
    On,
    Auto,
    Always,
}

impl Default for IbpbMode {
    fn default() -> Self {
        Self::Auto
    }
}

/// STIBP modes
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StibpMode {
    Off,
    On,
    Auto,
    Always,
}

impl Default for StibpMode {
    fn default() -> Self {
        Self::Auto
    }
}

/// SSBD modes
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SsbdMode {
    Off,
    On,
    Auto,
    Force,
}

impl Default for SsbdMode {
    fn default() -> Self {
        Self::Auto
    }
}

/// Lockdown modes
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LockdownMode {
    None,
    Integrity,
    Confidentiality,
}

impl Default for LockdownMode {
    fn default() -> Self {
        Self::Integrity
    }
}

/// Harden usercopy modes
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HardenUsercopyMode {
    Off,
    On,
    Fallback,
}

impl Default for HardenUsercopyMode {
    fn default() -> Self {
        Self::On
    }
}

/// Stack leak modes
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StackLeakMode {
    Off,
    Metrics,
    Erase,
}

impl Default for StackLeakMode {
    fn default() -> Self {
        Self::Metrics
    }
}

/// RP filter modes
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RpFilterMode {
    Off,
    Strict,
    Loose,
}

impl Default for RpFilterMode {
    fn default() -> Self {
        Self::Strict
    }
}

/// Sysctl hardening configuration
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SysctlHardening {
    // Kernel parameters
    pub kernel_dmesg_restrict: bool,
    pub kernel_kptr_restrict: KptrRestrictMode,
    pub kernel_perf_event_paranoid: PerfEventParanoidLevel,
    pub kernel_unprivileged_bpf_disabled: bool,
    pub kernel_unprivileged_userns_clone: bool,
    pub kernel_yama_ptrace_scope: PtraceScope,
    pub kernel_sysrq: SysrqMode,
    pub kernel_panic_on_oops: bool,
    pub kernel_panic_on_unrecovered_nmi: bool,
    pub kernel_panic_on_io_nmi: bool,
    pub kernel_panic_on_stackoverflow: bool,
    pub kernel_unknown_nmi_panic: bool,
    pub kernel_nmi_watchdog: bool,
    pub kernel_hardlockup_panic: bool,
    pub kernel_softlockup_panic: bool,
    pub kernel_hung_task_panic: bool,
    pub kernel_watchdog_thresh: u32,
    pub kernel_randomize_va_space: VaSpaceMode,
    pub kernel_coredump_filter: u32,
    pub kernel_core_pattern: String,
    pub kernel_core_uses_pid: bool,

    // VM parameters
    pub vm_mmap_min_addr: u64,
    pub vm_mmap_rnd_bits: u32,
    pub vm_mmap_rnd_compat_bits: u32,
    pub vm_unprivileged_userfaultfd: bool,

    // FS parameters
    pub fs_protected_hardlinks: bool,
    pub fs_protected_symlinks: bool,
    pub fs_protected_fifos: bool,
    pub fs_protected_regular: bool,

    // Network parameters
    pub net_ipv4_conf_all_accept_redirects: bool,
    pub net_ipv4_conf_all_send_redirects: bool,
    pub net_ipv4_conf_all_secure_redirects: bool,
    pub net_ipv4_conf_all_log_martians: bool,
    pub net_ipv4_conf_all_rp_filter: RpFilterMode,
    pub net_ipv4_tcp_syncookies: bool,
    pub net_ipv4_tcp_timestamps: bool,
    pub net_ipv4_icmp_echo_ignore_all: bool,
    pub net_ipv4_icmp_echo_ignore_broadcasts: bool,
    pub net_ipv4_icmp_ignore_bogus_error_responses: bool,
    pub net_ipv6_conf_all_accept_redirects: bool,
    pub net_ipv6_conf_all_router_solicitations: bool,
    pub net_ipv6_conf_all_forwarding: bool,
    pub net_core_bpf_jit_harden: bool,
    pub net_core_bpf_jit_kallsyms: bool,

    // Custom sysctls
    pub custom: BTreeMap<String, String>,
}

/// Kptr restrict modes
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum KptrRestrictMode {
    Off,
    User,
    All,
}

impl Default for KptrRestrictMode {
    fn default() -> Self {
        Self::All
    }
}

/// Perf event paranoid levels
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PerfEventParanoidLevel {
    NoRestriction = -1,
    User = 0,
    Kernel = 1,
    Admin = 2,
    Locked = 3,
}

impl Default for PerfEventParanoidLevel {
    fn default() -> Self {
        Self::Locked
    }
}

/// Ptrace scope modes
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PtraceScope {
    Classic = 0,
    Restricted = 1,
    AdminOnly = 2,
    NoAttach = 3,
}

impl Default for PtraceScope {
    fn default() -> Self {
        Self::AdminOnly
    }
}

/// Sysrq modes
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SysrqMode {
    Disabled = 0,
    Enabled = 1,
    Secure = 176,  // Limited set
}

impl Default for SysrqMode {
    fn default() -> Self {
        Self::Secure
    }
}

/// VA space randomization modes
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VaSpaceMode {
    Disabled = 0,
    Conservative = 1,
    Full = 2,
}

impl Default for VaSpaceMode {
    fn default() -> Self {
        Self::Full
    }
}

impl KernelHardening {
    /// Minimal kernel hardening
    pub fn minimal() -> Self {
        Self {
            kpti: KptiMode::Auto,
            spectre_v1: SpectreV1Mitigation::Auto,
            spectre_v2: SpectreV2Mitigation::Auto,
            meltdown: MeltdownMitigation::Auto,
            spec_store_bypass: SpecStoreBypassMitigation::Auto,
            lockdown: LockdownMode::None,
            module_sig_enforce: true,
            kernel_sig_enforce: true,
            debug_rodata: true,
            page_poisoning: false,
            slab_merging: true,
            harden_usercopy: HardenUsercopyMode::On,
            sysctl: SysctlHardening::minimal(),
            fs_protected_hardlinks: true,
            fs_protected_symlinks: true,
            net_ipv4_tcp_syncookies: true,
            net_ipv4_tcp_timestamps: false,
            net_ipv4_icmp_echo_ignore_broadcasts: true,
            net_ipv4_icmp_ignore_bogus_error_responses: true,
            ..Default::default()
        }
    }

    /// Standard kernel hardening (recommended)
    pub fn standard() -> Self {
        let mut config = Self::minimal();
        config.kpti = KptiMode::On;
        config.spectre_v2 = SpectreV2Mitigation::Retpoline;
        config.meltdown = MeltdownMitigation::Pti;
        config.spec_store_bypass = SpecStoreBypassMitigation::Seccomp;
        config.lockdown = LockdownMode::Integrity;
        config.kexec_verify = true;
        config.hibernate_verify = true;
        config.debug_set_module_ronx = true;
        config.debug_credentials = true;
        config.page_poisoning = true;
        config.slab_merging = false;
        config.kmalloc_harden = true;
        config.init_on_alloc = true;
        config.init_on_free = true;
        config.refcount_full = true;
        config.stack_protector = true;
        config.stack_leak = StackLeakMode::Erase;
        config.vmmap_stack = true;
        config.refcount = true;
        config.bpf_jit_harden = true;
        config.bpf_jit_kallsyms = false;
        config.bpf_lsm = true;
        config.fs_protected_fifos = true;
        config.fs_protected_regular = true;
        config.net_ipv4_conf_all_accept_redirects = false;
        config.net_ipv4_conf_all_send_redirects = false;
        config.net_ipv4_conf_all_log_martians = true;
        config.net_ipv4_conf_all_rp_filter = RpFilterMode::Strict;
        config.net_ipv4_icmp_echo_ignore_all = false;
        config.net_ipv6_conf_all_accept_redirects = false;
        config.net_ipv6_conf_all_router_solicitations = false;
        config.net_ipv6_conf_all_forwarding = false;
        config.sysctl = SysctlHardening::standard();
        config
    }

    /// High kernel hardening
    pub fn high() -> Self {
        let mut config = Self::standard();
        config.spectre_v1 = SpectreV1Mitigation::Force;
        config.spectre_v2 = SpectreV2Mitigation::EnhancedIbrs;
        config.l1tf = L1tfMitigation::Full;
        config.mds = MdsMitigation::Full;
        config.taa = TaaMitigation::TsxAsyncAbort;
        config.itlb_multihit = ItlbMultihitMitigation::Disable;
        config.srso = SrsoMitigation::EnhancedIbrs;
        config.mmio_stale_data = MmioStaleDataMitigation::Full;
        config.regbleed = RegbleedMitigation::IbpbAlways;
        config.lockdown = LockdownMode::Confidentiality;
        config.debug_pagealloc = true;
        config.debug_object = true;
        config.debug_kmemleak = true;
        config.zeroize_on_free = true;
        config.harden_usercopy = HardenUsercopyMode::Fallback;
        config.stack_leak = StackLeakMode::Erase;
        config.net_ipv4_icmp_echo_ignore_all = true;
        config.sysctl = SysctlHardening::high();
        config
    }

    /// Maximum kernel hardening
    pub fn maximum() -> Self {
        let mut config = Self::high();
        config.kpti = KptiMode::On;
        config.spectre_v1 = SpectreV1Mitigation::Force;
        config.spectre_v2 = SpectreV2Mitigation::Force;
        config.meltdown = MeltdownMitigation::Force;
        config.spec_store_bypass = SpecStoreBypassMitigation::Force;
        config.l1tf = L1tfMitigation::FullNoSMT;
        config.mds = MdsMitigation::FullNoSMT;
        config.taa = TaaMitigation::TsxAsyncAbortNoSMT;
        config.lockdown = LockdownMode::Confidentiality;
        config.debug_pagealloc = true;
        config.debug_object = true;
        config.debug_kmemleak = true;
        config.zeroize_on_free = true;
        config.sysctl = SysctlHardening::maximum();
        config
    }

    /// Convert to kernel command line parameters
    pub fn to_cmdline(&self) -> Vec<String> {
        let mut params = Vec::new();

        // KPTI
        match self.kpti {
            KptiMode::Off => params.push("nopti".to_string()),
            KptiMode::On => params.push("pti=on".to_string()),
            KptiMode::Auto => params.push("pti=auto".to_string()),
        }

        // Spectre/Meltdown
        match self.spectre_v1 {
            SpectreV1Mitigation::Off => params.push("nospectre_v1".to_string()),
            SpectreV1Mitigation::Force => params.push("spectre_v1=force".to_string()),
            _ => {}
        }

        match self.spectre_v2 {
            SpectreV2Mitigation::Off => params.push("nospectre_v2".to_string()),
            SpectreV2Mitigation::Retpoline => params.push("spectre_v2=retpoline".to_string()),
            SpectreV2Mitigation::RetpolineAmd => params.push("spectre_v2=retpoline,amd".to_string()),
            SpectreV2Mitigation::Ibpb => params.push("spectre_v2=ibpb".to_string()),
            SpectreV2Mitigation::IbpbAlways => params.push("spectre_v2=ibpb=always".to_string()),
            SpectreV2Mitigation::Stibp => params.push("spectre_v2=stibp".to_string()),
            SpectreV2Mitigation::EnhancedIbrs => params.push("spectre_v2=ibrs=on".to_string()),
            SpectreV2Mitigation::Force => params.push("spectre_v2=force".to_string()),
            _ => {}
        }

        match self.meltdown {
            MeltdownMitigation::Off => params.push("nopti".to_string()),
            MeltdownMitigation::Pti => params.push("pti=on".to_string()),
            MeltdownMitigation::Force => params.push("meltdown=force".to_string()),
            _ => {}
        }

        match self.spec_store_bypass {
            SpecStoreBypassMitigation::Off => params.push("spec_store_bypass_disable=off".to_string()),
            SpecStoreBypassMitigation::Force => params.push("spec_store_bypass_disable=on".to_string()),
            SpecStoreBypassMitigation::Seccomp => params.push("spec_store_bypass_disable=seccomp".to_string()),
            SpecStoreBypassMitigation::Prctl => params.push("spec_store_bypass_disable=prctl".to_string()),
            _ => {}
        }

        // Lockdown
        match self.lockdown {
            LockdownMode::None => params.push("lockdown=off".to_string()),
            LockdownMode::Integrity => params.push("lockdown=integrity".to_string()),
            LockdownMode::Confidentiality => params.push("lockdown=confidentiality".to_string()),
        }

        // Module signature enforcement
        if self.module_sig_enforce {
            params.push("module.sig_enforce=1".to_string());
        }

        // Kernel signature enforcement
        if self.kernel_sig_enforce {
            params.push("kernel.sig_enforce=1".to_string());
        }

        // Kexec/hibernate verification
        if self.kexec_verify {
            params.push("kexec_verify=1".to_string());
        }
        if self.hibernate_verify {
            params.push("hibernate_verify=1".to_string());
        }

        // Page poisoning
        if self.page_poisoning {
            params.push("page_poison=1".to_string());
        }

        // Slab merging
        if !self.slab_merging {
            params.push("slab_nomerge".to_string());
        }

        // Harden usercopy
        match self.harden_usercopy {
            HardenUsercopyMode::Off => params.push("harden_usercopy=off".to_string()),
            HardenUsercopyMode::On => params.push("harden_usercopy=on".to_string()),
            HardenUsercopyMode::Fallback => params.push("harden_usercopy=fallback".to_string()),
        }

        // Stack protector
        if self.stack_protector {
            params.push("stackprotector=on".to_string());
        }

        // BPF JIT hardening
        if self.bpf_jit_harden {
            params.push("bpf_jit_harden=1".to_string());
        }

        // Custom parameters
        for (key, value) in &self.custom_params {
            params.push(format!("{}={}", key, value));
        }

        params
    }
}

impl SysctlHardening {
    pub fn minimal() -> Self {
        Self {
            kernel_dmesg_restrict: true,
            kernel_kptr_restrict: KptrRestrictMode::User,
            kernel_perf_event_paranoid: PerfEventParanoidLevel::Kernel,
            kernel_unprivileged_bpf_disabled: true,
            kernel_unprivileged_userns_clone: false,
            kernel_yama_ptrace_scope: PtraceScope::Restricted,
            kernel_sysrq: SysrqMode::Secure,
            kernel_panic_on_oops: true,
            kernel_randomize_va_space: VaSpaceMode::Full,
            vm_mmap_min_addr: 65536,
            fs_protected_hardlinks: true,
            fs_protected_symlinks: true,
            net_ipv4_tcp_syncookies: true,
            net_ipv4_tcp_timestamps: false,
            net_ipv4_icmp_echo_ignore_broadcasts: true,
            net_ipv4_icmp_ignore_bogus_error_responses: true,
            ..Default::default()
        }
    }

    pub fn standard() -> Self {
        let mut config = Self::minimal();
        config.kernel_kptr_restrict = KptrRestrictMode::All;
        config.kernel_perf_event_paranoid = PerfEventParanoidLevel::Admin;
        kernel_unprivileged_userns_clone: false,
        kernel_yama_ptrace_scope: PtraceScope::AdminOnly,
        kernel_sysrq: SysrqMode::Secure,
        kernel_panic_on_oops: true,
        kernel_panic_on_unrecovered_nmi: true,
        kernel_panic_on_io_nmi: true,
        kernel_panic_on_stackoverflow: true,
        kernel_unknown_nmi_panic: true,
        kernel_hardlockup_panic: true,
        kernel_softlockup_panic: true,
        kernel_hung_task_panic: true,
        vm_mmap_min_addr: 65536,
        vm_mmap_rnd_bits: 28,
        vm_mmap_rnd_compat_bits: 8,
        vm_unprivileged_userfaultfd: false,
        fs_protected_fifos: true,
        fs_protected_regular: true,
        net_ipv4_conf_all_accept_redirects: false,
        net_ipv4_conf_all_send_redirects: false,
        net_ipv4_conf_all_log_martians: true,
        net_ipv4_conf_all_rp_filter: RpFilterMode::Strict,
        net_ipv4_icmp_echo_ignore_all: false,
        net_ipv6_conf_all_accept_redirects: false,
        net_ipv6_conf_all_router_solicitations: false,
        net_ipv6_conf_all_forwarding: false,
        net_core_bpf_jit_harden: true,
        net_core_bpf_jit_kallsyms: false,
        config
    }

    pub fn high() -> Self {
        let mut config = Self::standard();
        config.kernel_perf_event_paranoid = PerfEventParanoidLevel::Locked;
        config.kernel_yama_ptrace_scope = PtraceScope::NoAttach;
        config.kernel_sysrq = SysrqMode::Disabled;
        config.kernel_panic_on_oops: true,
        config.kernel_panic_on_unrecovered_nmi: true,
        config.kernel_panic_on_io_nmi: true,
        config.kernel_panic_on_stackoverflow: true,
        config.kernel_unknown_nmi_panic: true,
        config.kernel_nmi_watchdog: true,
        config.kernel_hardlockup_panic: true,
        config.kernel_softlockup_panic: true,
        config.kernel_hung_task_panic: true,
        config.vm_mmap_rnd_bits: 32,
        config.vm_mmap_rnd_compat_bits: 16,
        config.net_ipv4_icmp_echo_ignore_all: true,
        config
    }

    pub fn maximum() -> Self {
        Self::high()
    }
}

/// Generate kernel command line for hardening level
pub fn generate_kernel_cmdline(level: super::HardeningLevel) -> Vec<String> {
    let config = KernelHardening::for_level(level);
    config.to_cmdline()
}

/// Generate sysctl configuration for hardening level
pub fn generate_sysctl_config(level: super::HardeningLevel) -> BTreeMap<String, String> {
    let config = KernelHardening::for_level(level);
    let mut sysctls = BTreeMap::new();

    // Convert sysctl hardening to map
    let sysctl = &config.sysctl;
    sysctls.insert("kernel.dmesg_restrict".to_string(), (sysctl.kernel_dmesg_restrict as u32).to_string());
    sysctls.insert("kernel.kptr_restrict".to_string(), (sysctl.kernel_kptr_restrict as u32).to_string());
    sysctls.insert("kernel.perf_event_paranoid".to_string(), (sysctl.kernel_perf_event_paranoid as i32).to_string());
    sysctls.insert("kernel.unprivileged_bpf_disabled".to_string(), (sysctl.kernel_unprivileged_bpf_disabled as u32).to_string());
    sysctls.insert("kernel.unprivileged_userns_clone".to_string(), (sysctl.kernel_unprivileged_userns_clone as u32).to_string());
    sysctls.insert("kernel.yama.ptrace_scope".to_string(), (sysctl.kernel_yama_ptrace_scope as u32).to_string());
    sysctls.insert("kernel.sysrq".to_string(), (sysctl.kernel_sysrq as u32).to_string());
    sysctls.insert("kernel.panic_on_oops".to_string(), (sysctl.kernel_panic_on_oops as u32).to_string());
    sysctls.insert("kernel.randomize_va_space".to_string(), (sysctl.kernel_randomize_va_space as u32).to_string());
    sysctls.insert("vm.mmap_min_addr".to_string(), sysctl.vm_mmap_min_addr.to_string());
    sysctls.insert("vm.mmap_rnd_bits".to_string(), sysctl.vm_mmap_rnd_bits.to_string());
    sysctls.insert("vm.mmap_rnd_compat_bits".to_string(), sysctl.vm_mmap_rnd_compat_bits.to_string());
    sysctls.insert("vm.unprivileged_userfaultfd".to_string(), (sysctl.vm_unprivileged_userfaultfd as u32).to_string());
    sysctls.insert("fs.protected_hardlinks".to_string(), (sysctl.fs_protected_hardlinks as u32).to_string());
    sysctls.insert("fs.protected_symlinks".to_string(), (sysctl.fs_protected_symlinks as u32).to_string());
    sysctls.insert("fs.protected_fifos".to_string(), (sysctl.fs_protected_fifos as u32).to_string());
    sysctls.insert("fs.protected_regular".to_string(), (sysctl.fs_protected_regular as u32).to_string());
    sysctls.insert("net.ipv4.conf.all.accept_redirects".to_string(), (sysctl.net_ipv4_conf_all_accept_redirects as u32).to_string());
    sysctls.insert("net.ipv4.conf.all.send_redirects".to_string(), (sysctl.net_ipv4_conf_all_send_redirects as u32).to_string());
    sysctls.insert("net.ipv4.conf.all.log_martians".to_string(), (sysctl.net_ipv4_conf_all_log_martians as u32).to_string());
    sysctls.insert("net.ipv4.conf.all.rp_filter".to_string(), (sysctl.net_ipv4_conf_all_rp_filter as u32).to_string());
    sysctls.insert("net.ipv4.tcp_syncookies".to_string(), (sysctl.net_ipv4_tcp_syncookies as u32).to_string());
    sysctls.insert("net.ipv4.tcp_timestamps".to_string(), (sysctl.net_ipv4_tcp_timestamps as u32).to_string());
    sysctls.insert("net.ipv4.icmp_echo_ignore_all".to_string(), (sysctl.net_ipv4_icmp_echo_ignore_all as u32).to_string());
    sysctls.insert("net.ipv4.icmp_echo_ignore_broadcasts".to_string(), (sysctl.net_ipv4_icmp_echo_ignore_broadcasts as u32).to_string());
    sysctls.insert("net.ipv4.icmp_ignore_bogus_error_responses".to_string(), (sysctl.net_ipv4_icmp_ignore_bogus_error_responses as u32).to_string());
    sysctls.insert("net.ipv6.conf.all.accept_redirects".to_string(), (sysctl.net_ipv6_conf_all_accept_redirects as u32).to_string());
    sysctls.insert("net.ipv6.conf.all.router_solicitations".to_string(), (sysctl.net_ipv6_conf_all_router_solicitations as u32).to_string());
    sysctls.insert("net.ipv6.conf.all.forwarding".to_string(), (sysctl.net_ipv6_conf_all_forwarding as u32).to_string());
    sysctls.insert("net.core.bpf_jit_harden".to_string(), (sysctl.net_core_bpf_jit_harden as u32).to_string());
    sysctls.insert("net.core.bpf_jit_kallsyms".to_string(), (sysctl.net_core_bpf_jit_kallsyms as u32).to_string());

    // Custom sysctls
    for (key, value) in &sysctl.custom {
        sysctls.insert(key.clone(), value.clone());
    }

    sysctls
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_kernel_hardening_levels() {
        let minimal = KernelHardening::minimal();
        assert_eq!(minimal.kpti, KptiMode::Auto);
        assert_eq!(minimal.lockdown, LockdownMode::None);

        let standard = KernelHardening::standard();
        assert_eq!(standard.kpti, KptiMode::On);
        assert_eq!(standard.lockdown, LockdownMode::Integrity);
        assert!(standard.page_poisoning);

        let high = KernelHardening::high();
        assert_eq!(high.lockdown, LockdownMode::Confidentiality);
        assert!(high.zeroize_on_free);
    }

    #[test]
    fn test_cmdline_generation() {
        let config = KernelHardening::standard();
        let cmdline = config.to_cmdline();
        assert!(cmdline.iter().any(|p| p.contains("pti=on")));
        assert!(cmdline.iter().any(|p| p.contains("lockdown=integrity")));
        assert!(cmdline.iter().any(|p| p.contains("module.sig_enforce=1")));
    }

    #[test]
    fn test_sysctl_generation() {
        let sysctls = generate_sysctl_config(super::HardeningLevel::Standard);
        assert!(sysctls.contains_key("kernel.dmesg_restrict"));
        assert!(sysctls.contains_key("kernel.kptr_restrict"));
        assert!(sysctls.contains_key("vm.mmap_min_addr"));
    }
}