//! Module System for Initramfs
//!
//! Provides a registry of available modules (busybox, kmod, udevd, runit, network, filesystem, crypto)

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Module {
    pub name: String,
    pub category: ModuleCategory,
    pub description: String,
    pub binaries: Vec<String>,
    pub libraries: Vec<String>,
    pub config_files: Vec<String>,
    pub firmware: Vec<String>,
    pub kernel_modules: Vec<String>,
    pub dependencies: Vec<String>,
    pub hooks: Vec<HookPoint>,
    pub size_estimate: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModuleCategory {
    Base,
    Busybox,
    Kmod,
    Udevd,
    Runit,
    Network,
    Filesystem,
    Crypto,
    Custom,
}

impl std::fmt::Display for ModuleCategory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ModuleCategory::Base => write!(f, "base"),
            ModuleCategory::Busybox => write!(f, "busybox"),
            ModuleCategory::Kmod => write!(f, "kmod"),
            ModuleCategory::Udevd => write!(f, "udevd"),
            ModuleCategory::Runit => write!(f, "runit"),
            ModuleCategory::Network => write!(f, "network"),
            ModuleCategory::Filesystem => write!(f, "filesystem"),
            ModuleCategory::Crypto => write!(f, "crypto"),
            ModuleCategory::Custom => write!(f, "custom"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum HookPoint {
    PreMount,
    Mount,
    Cleanup,
    Custom(String),
}

pub struct ModuleRegistry {
    modules: HashMap<String, Module>,
}

impl ModuleRegistry {
    pub fn new() -> Self {
        Self {
            modules: HashMap::new(),
        }
    }

    pub fn load_default() -> Result<Self> {
        let mut registry = Self::new();
        registry.register_builtin_modules();
        Ok(registry)
    }

    fn register_builtin_modules(&mut self) {
        // Busybox module
        self.register(Module {
            name: "busybox".to_string(),
            category: ModuleCategory::Busybox,
            description: "Busybox multi-call binary with essential utilities".to_string(),
            binaries: vec!["busybox".to_string()],
            libraries: vec![],
            config_files: vec![],
            firmware: vec![],
            kernel_modules: vec![],
            dependencies: vec![],
            hooks: vec![],
            size_estimate: 2_000_000,
        });

        // kmod module
        self.register(Module {
            name: "kmod".to_string(),
            category: ModuleCategory::Kmod,
            description: "Kernel module management tools (modprobe, lsmod, etc.)".to_string(),
            binaries: vec!["modprobe".to_string(), "lsmod".to_string(), "insmod".to_string(), "rmmod".to_string(), "depmod".to_string()],
            libraries: vec!["libkmod.so".to_string()],
            config_files: vec!["/etc/modprobe.d/".to_string(), "/etc/modules-load.d/".to_string()],
            firmware: vec![],
            kernel_modules: vec![],
            dependencies: vec!["busybox".to_string()],
            hooks: vec![HookPoint::PreMount],
            size_estimate: 1_500_000,
        });

        // udevd module
        self.register(Module {
            name: "udevd".to_string(),
            category: ModuleCategory::Udevd,
            description: "Dynamic device management daemon".to_string(),
            binaries: vec!["udevd".to_string(), "udevadm".to_string()],
            libraries: vec!["libudev.so".to_string()],
            config_files: vec!["/etc/udev/".to_string(), "/lib/udev/rules.d/".to_string()],
            firmware: vec![],
            kernel_modules: vec![],
            dependencies: vec!["busybox".to_string(), "kmod".to_string()],
            hooks: vec![HookPoint::PreMount, HookPoint::Mount],
            size_estimate: 3_000_000,
        });

        // runit module
        self.register(Module {
            name: "runit".to_string(),
            category: ModuleCategory::Runit,
            description: "Service supervision with runit".to_string(),
            binaries: vec!["runsv".to_string(), "runsvdir".to_string(), "sv".to_string(), "chpst".to_string(), "runit-init".to_string()],
            libraries: vec![],
            config_files: vec!["/etc/runit/".to_string(), "/etc/sv/".to_string()],
            firmware: vec![],
            kernel_modules: vec![],
            dependencies: vec!["busybox".to_string()],
            hooks: vec![HookPoint::Mount, HookPoint::Cleanup],
            size_estimate: 500_000,
        });

        // Network module
        self.register(Module {
            name: "network".to_string(),
            category: ModuleCategory::Network,
            description: "Network utilities and configuration".to_string(),
            binaries: vec!["ip".to_string(), "ss".to_string(), "dhcpcd".to_string(), "wpa_supplicant".to_string(), "iw".to_string()],
            libraries: vec!["libnl-3.so".to_string(), "libnl-genl-3.so".to_string()],
            config_files: vec!["/etc/network/".to_string(), "/etc/wpa_supplicant/".to_string()],
            firmware: vec![],
            kernel_modules: vec!["cfg80211".to_string(), "mac80211".to_string()],
            dependencies: vec!["busybox".to_string(), "kmod".to_string()],
            hooks: vec![HookPoint::PreMount],
            size_estimate: 5_000_000,
        });

        // Filesystem module
        self.register(Module {
            name: "filesystem".to_string(),
            category: ModuleCategory::Filesystem,
            description: "Filesystem tools and mount helpers".to_string(),
            binaries: vec!["mount".to_string(), "umount".to_string(), "blkid".to_string(), "lsblk".to_string(), "fsck".to_string(), "mkfs.ext4".to_string(), "mkfs.btrfs".to_string()],
            libraries: vec!["libblkid.so".to_string(), "libuuid.so".to_string(), "libmount.so".to_string()],
            config_files: vec!["/etc/fstab".to_string(), "/etc/mke2fs.conf".to_string()],
            firmware: vec![],
            kernel_modules: vec!["ext4".to_string(), "btrfs".to_string(), "xfs".to_string(), "vfat".to_string(), "ntfs3".to_string()],
            dependencies: vec!["busybox".to_string(), "kmod".to_string()],
            hooks: vec![HookPoint::Mount],
            size_estimate: 8_000_000,
        });

        // Crypto module
        self.register(Module {
            name: "crypto".to_string(),
            category: ModuleCategory::Crypto,
            description: "Encryption and cryptographic utilities".to_string(),
            binaries: vec!["cryptsetup".to_string(), "veritysetup".to_string(), "dmsetup".to_string()],
            libraries: vec!["libcryptsetup.so".to_string(), "libdevmapper.so".to_string()],
            config_files: vec!["/etc/crypttab".to_string()],
            firmware: vec![],
            kernel_modules: vec!["dm_crypt".to_string(), "dm_verity".to_string(), "aes_x86_64".to_string(), "sha256_ssse3".to_string()],
            dependencies: vec!["busybox".to_string(), "kmod".to_string(), "filesystem".to_string()],
            hooks: vec![HookPoint::PreMount, HookPoint::Mount],
            size_estimate: 4_000_000,
        });

        // Base module (minimal)
        self.register(Module {
            name: "base".to_string(),
            category: ModuleCategory::Base,
            description: "Minimal base system (init, shell, basic commands)".to_string(),
            binaries: vec!["init".to_string(), "sh".to_string(), "mount".to_string(), "umount".to_string()],
            libraries: vec![],
            config_files: vec!["/etc/inittab".to_string()],
            firmware: vec![],
            kernel_modules: vec![],
            dependencies: vec![],
            hooks: vec![],
            size_estimate: 1_000_000,
        });
    }

    pub fn register(&mut self, module: Module) {
        self.modules.insert(module.name.clone(), module);
    }

    pub fn get(&self, name: &str) -> Option<&Module> {
        self.modules.get(name)
    }

    pub fn get_all(&self) -> Vec<&Module> {
        self.modules.values().collect()
    }

    pub fn get_by_category(&self, category: ModuleCategory) -> Vec<&Module> {
        self.modules.values().filter(|m| m.category == category).collect()
    }

    pub fn resolve_dependencies(&self, modules: &[String]) -> Result<Vec<String>> {
        let mut resolved = Vec::new();
        let mut visited = std::collections::HashSet::new();

        fn visit(
            registry: &ModuleRegistry,
            name: &str,
            resolved: &mut Vec<String>,
            visited: &mut std::collections::HashSet<String>,
        ) -> Result<()> {
            if visited.contains(name) {
                return Ok(());
            }
            visited.insert(name.to_string());

            if let Some(module) = registry.get(name) {
                for dep in &module.dependencies {
                    visit(registry, dep, resolved, visited)?;
                }
                if !resolved.contains(&name.to_string()) {
                    resolved.push(name.to_string());
                }
            } else {
                anyhow::bail!("Module not found: {}", name);
            }
            Ok(())
        }

        for module in modules {
            visit(self, module, &mut resolved, &mut visited)?;
        }

        Ok(resolved)
    }
}

impl Default for ModuleRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_module_registry() {
        let registry = ModuleRegistry::load_default().unwrap();
        assert!(registry.get("busybox").is_some());
        assert!(registry.get("kmod").is_some());
        assert!(registry.get("udevd").is_some());
        assert!(registry.get("runit").is_some());
        assert!(registry.get("network").is_some());
        assert!(registry.get("filesystem").is_some());
        assert!(registry.get("crypto").is_some());
        assert!(registry.get("base").is_some());
    }

    #[test]
    fn test_dependency_resolution() {
        let registry = ModuleRegistry::load_default().unwrap();
        let deps = registry.resolve_dependencies(&["crypto".to_string()]).unwrap();
        assert!(deps.contains(&"busybox".to_string()));
        assert!(deps.contains(&"kmod".to_string()));
        assert!(deps.contains(&"filesystem".to_string()));
        assert!(deps.contains(&"crypto".to_string()));
    }
}