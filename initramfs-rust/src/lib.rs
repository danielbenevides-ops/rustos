//! Initramfs Generator Library
//!
//! A complete initramfs generator with module system, kernel dependency resolution,
//! firmware handling, compression, microcode loading, and hook system.

pub mod module;
pub mod kernel;
pub mod firmware;
pub mod compression;
pub mod microcode;
pub mod hooks;
pub mod profile;
pub mod windows;
pub mod builder;

pub use module::{Module, ModuleCategory, ModuleRegistry, HookPoint};
pub use kernel::{ModuleDep, ModulesDep, detect_kernel_version, resolve_dependencies, scan_kernel_modules};
pub use firmware::{FirmwareCollector, FirmwareFile, known_firmware};
pub use compression::{Algorithm, Compressor, StreamingCompressor};
pub use microcode::{MicrocodeCollector, MicrocodeFile, MicrocodeVendor, detect_cpu_vendor, generate_early_initramfs};
pub use hooks::{Hook, HookPoint as HooksHookPoint, HookManager, HookContext, builtin, HookScriptGenerator};
pub use profile::{Profile, ProfileManager, KernelConfig, ModuleConfig, FirmwareConfig, CompressionConfig, MicrocodeConfig, HookConfig, OutputConfig, BuildConfig, templates};
pub use builder::InitramfsBuilder;
pub use windows::{WindowsBuilder, test_in_qemu};

// Re-export common types
pub use anyhow::Result;
pub use serde::{Deserialize, Serialize};

/// Version of the initramfs generator
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Default kernel module directory
pub const DEFAULT_MODULE_DIR: &str = "/lib/modules";

/// Default firmware directory
pub const DEFAULT_FIRMWARE_DIR: &str = "/usr/lib/firmware";

/// Default output filename pattern
pub const DEFAULT_OUTPUT_PATTERN: &str = "initramfs-{kernel}.img";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version() {
        assert!(!VERSION.is_empty());
    }

    #[test]
    fn test_module_registry() {
        let registry = ModuleRegistry::load_default().unwrap();
        assert!(registry.get("base").is_some());
    }

    #[test]
    fn test_profile_templates() {
        let minimal = templates::minimal();
        assert_eq!(minimal.name, "minimal");
        
        let desktop = templates::desktop();
        assert_eq!(desktop.name, "desktop");
    }
}