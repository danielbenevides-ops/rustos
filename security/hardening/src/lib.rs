//! Compiler and Kernel Hardening for RUSTOS
//!
//! Provides comprehensive hardening configuration including:
//! - Compiler flags (FORTIFY_SOURCE, CFI, Shadow Stack, etc.)
//! - Kernel hardening (KPTI, Spectre/Meltdown mitigations)
//! - Memory protection (W^X, ASLR, RELRO)
//! - Stack clash protection

#![cfg_attr(not(feature = "std"), no_std)]
#![warn(missing_docs)]
#![deny(unsafe_op_in_unsafe_fn)]

extern crate alloc;

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use alloc::format;
use alloc::collections::BTreeMap;
use thiserror::Error;

pub mod compiler;
pub mod kernel;
pub mod memory;
pub mod stack;

pub use compiler::*;
pub use kernel::*;
pub use memory::*;
pub use stack::*;

/// Hardening profile levels
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum HardeningLevel {
    /// Minimal hardening (compatibility focused)
    Minimal,
    /// Standard hardening (recommended for production)
    Standard,
    /// High hardening (security focused, may break compatibility)
    High,
    /// Maximum hardening (paranoid mode)
    Maximum,
    /// Custom hardening profile
    Custom,
}

/// Hardening configuration
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct HardeningConfig {
    pub level: HardeningLevel,
    pub compiler: CompilerFlags,
    pub kernel: KernelHardening,
    pub memory: MemoryProtection,
    pub stack: StackProtection,
}

impl Default for HardeningConfig {
    fn default() -> Self {
        Self {
            level: HardeningLevel::Standard,
            compiler: CompilerFlags::default(),
            kernel: KernelHardening::default(),
            memory: MemoryProtection::default(),
            stack: StackProtection::default(),
        }
    }
}

impl HardeningConfig {
    /// Create config for a specific level
    pub fn for_level(level: HardeningLevel) -> Self {
        let mut config = Self::default();
        config.level = level;
        config.apply_level();
        config
    }

    /// Apply hardening level presets
    fn apply_level(&mut self) {
        match self.level {
            HardeningLevel::Minimal => {
                self.compiler = CompilerFlags::minimal();
                self.kernel = KernelHardening::minimal();
                self.memory = MemoryProtection::minimal();
                self.stack = StackProtection::minimal();
            }
            HardeningLevel::Standard => {
                self.compiler = CompilerFlags::standard();
                self.kernel = KernelHardening::standard();
                self.memory = MemoryProtection::standard();
                self.stack = StackProtection::standard();
            }
            HardeningLevel::High => {
                self.compiler = CompilerFlags::high();
                self.kernel = KernelHardening::high();
                self.memory = MemoryProtection::high();
                self.stack = StackProtection::high();
            }
            HardeningLevel::Maximum => {
                self.compiler = CompilerFlags::maximum();
                self.kernel = KernelHardening::maximum();
                self.memory = MemoryProtection::maximum();
                self.stack = StackProtection::maximum();
            }
            HardeningLevel::Custom => {}
        }
    }

    /// Generate kernel command line parameters
    pub fn kernel_cmdline(&self) -> Vec<String> {
        let mut params = Vec::new();
        params.extend(self.kernel.to_cmdline());
        params.extend(self.memory.to_cmdline());
        params
    }

    /// Generate compiler flags for rustc
    pub fn rustc_flags(&self) -> Vec<String> {
        self.compiler.to_rustc_flags()
    }

    /// Generate compiler flags for clang/gcc
    pub fn cc_flags(&self) -> Vec<String> {
        self.compiler.to_cc_flags()
    }

    /// Generate linker flags
    pub fn linker_flags(&self) -> Vec<String> {
        self.compiler.to_linker_flags()
    }
}

/// Hardening errors
#[derive(Error, Debug)]
pub enum HardeningError {
    #[error("Unsupported hardening feature: {0}")]
    Unsupported(String),
    #[error("Kernel version too old for feature: {0}")]
    KernelTooOld(String),
    #[error("Compiler does not support flag: {0}")]
    CompilerUnsupported(String),
    #[error("Conflict between hardening options: {0}")]
    Conflict(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

/// Check if a hardening feature is supported
pub fn check_support(feature: &str) -> Result<bool, HardeningError> {
    // This would check kernel version, compiler version, etc.
    Ok(true)
}

/// Initialize hardening subsystem
pub fn init() -> Result<(), HardeningError> {
    tracing::info!("Hardening subsystem initialized");
    Ok(())
}

/// Get recommended hardening config for current system
#[cfg(feature = "std")]
pub fn recommended_config() -> HardeningConfig {
    // Detect kernel version, compiler, etc. and recommend
    HardeningConfig::for_level(HardeningLevel::Standard)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hardening_levels() {
        let minimal = HardeningConfig::for_level(HardeningLevel::Minimal);
        let standard = HardeningConfig::for_level(HardeningLevel::Standard);
        let high = HardeningConfig::for_level(HardeningLevel::High);
        let max = HardeningConfig::for_level(HardeningLevel::Maximum);

        assert_eq!(minimal.level, HardeningLevel::Minimal);
        assert_eq!(standard.level, HardeningLevel::Standard);
        assert_eq!(high.level, HardeningLevel::High);
        assert_eq!(max.level, HardeningLevel::Maximum);
    }

    #[test]
    fn test_config_serialization() {
        let config = HardeningConfig::for_level(HardeningLevel::Standard);
        let json = serde_json::to_string(&config).unwrap();
        assert!(json.contains("Standard"));
    }
}