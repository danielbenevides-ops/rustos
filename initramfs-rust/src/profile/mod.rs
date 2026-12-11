//! Profile System
//!
//! Integration with mkiso-rust profile system for consistent configuration

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::fs;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub version: String,
    pub description: String,
    pub kernel: KernelConfig,
    pub modules: ModuleConfig,
    pub firmware: FirmwareConfig,
    pub compression: CompressionConfig,
    pub microcode: MicrocodeConfig,
    pub hooks: HookConfig,
    pub output: OutputConfig,
    pub build: BuildConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KernelConfig {
    pub version: Option<String>,
    pub command_line: Option<String>,
    pub module_dirs: Vec<String>,
    pub builtin_modules: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuleConfig {
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub categories: Vec<String>,
    pub extra_binaries: Vec<String>,
    pub extra_libraries: Vec<String>,
    pub extra_configs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FirmwareConfig {
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub packages: Vec<String>,
    pub extra_dirs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompressionConfig {
    pub algorithm: String,
    pub level: Option<i32>,
    pub threads: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MicrocodeConfig {
    pub enabled: bool,
    pub vendor: Option<String>, // "intel", "amd", or "auto"
    pub early_initrd: bool,
    pub extra_paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HookConfig {
    pub builtin: Vec<String>,
    pub custom: Vec<CustomHook>,
    pub directories: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomHook {
    pub name: String,
    pub point: String,
    pub command: String,
    pub args: Vec<String>,
    pub environment: HashMap<String, String>,
    pub timeout: Option<u64>,
    pub required: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutputConfig {
    pub filename: String,
    pub directory: String,
    pub create_symlinks: bool,
    pub symlink_names: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildConfig {
    pub parallel: bool,
    pub jobs: Option<usize>,
    pub verbose: bool,
    pub dry_run: bool,
    pub keep_temp: bool,
    /// Host/rootfs roots searched for binaries, libraries, and configs. Empty
    /// means the builder default (`/`); configured roots make builds portable
    /// instead of relying on hard-coded host paths.
    pub source_roots: Vec<String>,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            name: "default".to_string(),
            version: "1.0".to_string(),
            description: "Default initramfs profile".to_string(),
            kernel: KernelConfig::default(),
            modules: ModuleConfig::default(),
            firmware: FirmwareConfig::default(),
            compression: CompressionConfig::default(),
            microcode: MicrocodeConfig::default(),
            hooks: HookConfig::default(),
            output: OutputConfig::default(),
            build: BuildConfig::default(),
        }
    }
}

impl Default for KernelConfig {
    fn default() -> Self {
        Self {
            version: None,
            command_line: None,
            module_dirs: vec!["/lib/modules".to_string(), "/usr/lib/modules".to_string()],
            builtin_modules: Vec::new(),
        }
    }
}

impl Default for ModuleConfig {
    fn default() -> Self {
        Self {
            include: vec!["base".to_string(), "busybox".to_string(), "kmod".to_string()],
            exclude: Vec::new(),
            categories: vec!["base".to_string(), "busybox".to_string(), "kmod".to_string()],
            extra_binaries: Vec::new(),
            extra_libraries: Vec::new(),
            extra_configs: Vec::new(),
        }
    }
}

impl Default for FirmwareConfig {
    fn default() -> Self {
        Self {
            include: Vec::new(),
            exclude: Vec::new(),
            packages: vec!["intel-wifi".to_string(), "amd-gpu".to_string(), "ethernet".to_string()],
            extra_dirs: Vec::new(),
        }
    }
}

impl Default for CompressionConfig {
    fn default() -> Self {
        Self {
            algorithm: "zstd".to_string(),
            level: None,
            threads: None,
        }
    }
}

impl Default for MicrocodeConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            vendor: Some("auto".to_string()),
            early_initrd: true,
            extra_paths: Vec::new(),
        }
    }
}

impl Default for HookConfig {
    fn default() -> Self {
        Self {
            builtin: vec!["default".to_string()],
            custom: Vec::new(),
            directories: vec!["/etc/initramfs/hooks".to_string()],
        }
    }
}

impl Default for OutputConfig {
    fn default() -> Self {
        Self {
            filename: "initramfs-{kernel}.img".to_string(),
            directory: ".".to_string(),
            create_symlinks: true,
            symlink_names: vec!["initramfs.img".to_string()],
        }
    }
}

impl Default for BuildConfig {
    fn default() -> Self {
        Self {
            parallel: true,
            jobs: None,
            verbose: false,
            dry_run: false,
            keep_temp: false,
            source_roots: Vec::new(),
        }
    }
}

pub struct ProfileManager {
    profile_dirs: Vec<PathBuf>,
    cache: HashMap<String, Profile>,
}

impl ProfileManager {
    pub fn new() -> Result<Self> {
        let mut dirs = Vec::new();

        // System profiles
        dirs.push(PathBuf::from("/etc/initramfs/profiles"));
        dirs.push(PathBuf::from("/usr/share/initramfs/profiles"));

        // User profiles
        if let Some(home) = dirs::home_dir() {
            dirs.push(home.join(".config/initramfs/profiles"));
        }

        // Current directory
        dirs.push(PathBuf::from("."));

        Ok(Self {
            profile_dirs: dirs,
            cache: HashMap::new(),
        })
    }

    pub fn add_profile_dir<P: AsRef<Path>>(&mut self, dir: P) {
        self.profile_dirs.push(dir.as_ref().to_path_buf());
    }

    pub async fn load_profile(&mut self, name: &str) -> Result<Profile> {
        // Check cache first
        if let Some(profile) = self.cache.get(name) {
            return Ok(profile.clone());
        }

        // Try to find and load profile
        let profile = self.find_and_load(name).await?;
        self.cache.insert(name.to_string(), profile.clone());
        Ok(profile)
    }

    async fn find_and_load(&self, name: &str) -> Result<Profile> {
        // Try as file path first
        let path = PathBuf::from(name);
        if path.exists() {
            return self.load_from_file(&path).await;
        }

        // Try with .toml extension
        let path = PathBuf::from(format!("{}.toml", name));
        if path.exists() {
            return self.load_from_file(&path).await;
        }

        // Search in profile directories
        for dir in &self.profile_dirs {
            let path = dir.join(name);
            if path.exists() {
                return self.load_from_file(&path).await;
            }

            let path = dir.join(format!("{}.toml", name));
            if path.exists() {
                return self.load_from_file(&path).await;
            }
        }

        anyhow::bail!("Profile not found: {}", name)
    }

    async fn load_from_file(&self, path: &Path) -> Result<Profile> {
        let content = fs::read_to_string(path)
            .with_context(|| format!("Failed to read profile {}", path.display()))?;

        let mut profile: Profile = toml::from_str(&content)
            .with_context(|| format!("Failed to parse profile {}", path.display()))?;

        // Set name from file if not set
        if profile.name == "default" {
            profile.name = path.file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("default")
                .to_string();
        }

        Ok(profile)
    }

    pub async fn validate(&self, path: &str) -> Result<()> {
        let path = PathBuf::from(path);
        let content = fs::read_to_string(&path)?;
        let _profile: Profile = toml::from_str(&content)
            .with_context(|| format!("Invalid profile format in {}", path.display()))?;
        Ok(())
    }

    pub fn list_profiles(&self) -> Vec<String> {
        let mut profiles = Vec::new();

        for dir in &self.profile_dirs {
            if let Ok(entries) = fs::read_dir(dir) {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name.ends_with(".toml") {
                        profiles.push(name.trim_end_matches(".toml").to_string());
                    } else if entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
                        profiles.push(name);
                    }
                }
            }
        }

        profiles.sort();
        profiles.dedup();
        profiles
    }

    pub fn save_profile(&self, profile: &Profile, path: &Path) -> Result<()> {
        let content = toml::to_string_pretty(profile)?;
        fs::write(path, content)?;
        Ok(())
    }

    pub fn merge_profiles(&self, base: &Profile, overlay: &Profile) -> Profile {
        let mut merged = base.clone();

        // Merge kernel config
        if overlay.kernel.version.is_some() {
            merged.kernel.version = overlay.kernel.version.clone();
        }
        if overlay.kernel.command_line.is_some() {
            merged.kernel.command_line = overlay.kernel.command_line.clone();
        }
        merged.kernel.module_dirs.extend(overlay.kernel.module_dirs.clone());
        merged.kernel.builtin_modules.extend(overlay.kernel.builtin_modules.clone());

        // Merge modules
        merged.modules.include.extend(overlay.modules.include.clone());
        merged.modules.exclude.extend(overlay.modules.exclude.clone());
        merged.modules.categories.extend(overlay.modules.categories.clone());
        merged.modules.extra_binaries.extend(overlay.modules.extra_binaries.clone());
        merged.modules.extra_libraries.extend(overlay.modules.extra_libraries.clone());
        merged.modules.extra_configs.extend(overlay.modules.extra_configs.clone());

        // Merge firmware
        merged.firmware.include.extend(overlay.firmware.include.clone());
        merged.firmware.exclude.extend(overlay.firmware.exclude.clone());
        merged.firmware.packages.extend(overlay.firmware.packages.clone());
        merged.firmware.extra_dirs.extend(overlay.firmware.extra_dirs.clone());

        // Override compression if set
        if overlay.compression.algorithm != "zstd" || overlay.compression.level.is_some() {
            merged.compression = overlay.compression.clone();
        }

        // Merge microcode
        if overlay.microcode.enabled != base.microcode.enabled {
            merged.microcode.enabled = overlay.microcode.enabled;
        }
        if overlay.microcode.vendor.is_some() {
            merged.microcode.vendor = overlay.microcode.vendor.clone();
        }
        merged.microcode.extra_paths.extend(overlay.microcode.extra_paths.clone());

        // Merge hooks
        merged.hooks.builtin.extend(overlay.hooks.builtin.clone());
        merged.hooks.custom.extend(overlay.hooks.custom.clone());
        merged.hooks.directories.extend(overlay.hooks.directories.clone());

        // Merge output
        if overlay.output.filename != "initramfs-{kernel}.img" {
            merged.output.filename = overlay.output.filename.clone();
        }
        if overlay.output.directory != "." {
            merged.output.directory = overlay.output.directory.clone();
        }

        // Merge build
        merged.build.parallel = overlay.build.parallel;
        merged.build.jobs = overlay.build.jobs.or(merged.build.jobs);
        merged.build.verbose = overlay.build.verbose;
        merged.build.dry_run = overlay.build.dry_run;
        merged.build.keep_temp = overlay.build.keep_temp;

        merged
    }
}

impl Default for ProfileManager {
    fn default() -> Self {
        Self::new().unwrap()
    }
}

// Profile templates
pub mod templates {
    use super::*;

    pub fn minimal() -> Profile {
        Profile {
            name: "minimal".to_string(),
            description: "Minimal initramfs for embedded systems".to_string(),
            modules: ModuleConfig {
                include: vec!["base".to_string()],
                categories: vec!["base".to_string()],
                ..Default::default()
            },
            firmware: FirmwareConfig {
                packages: Vec::new(),
                ..Default::default()
            },
            compression: CompressionConfig {
                algorithm: "lz4".to_string(),
                level: Some(3),
                ..Default::default()
            },
            microcode: MicrocodeConfig {
                enabled: false,
                ..Default::default()
            },
            hooks: HookConfig {
                builtin: vec!["minimal".to_string()],
                ..Default::default()
            },
            ..Default::default()
        }
    }

    pub fn desktop() -> Profile {
        Profile {
            name: "desktop".to_string(),
            description: "Full-featured initramfs for desktop systems".to_string(),
            modules: ModuleConfig {
                include: vec![
                    "base".to_string(),
                    "busybox".to_string(),
                    "kmod".to_string(),
                    "udevd".to_string(),
                    "network".to_string(),
                    "filesystem".to_string(),
                    "crypto".to_string(),
                ],
                categories: vec![
                    "base".to_string(),
                    "busybox".to_string(),
                    "kmod".to_string(),
                    "udevd".to_string(),
                    "network".to_string(),
                    "filesystem".to_string(),
                    "crypto".to_string(),
                ],
                ..Default::default()
            },
            firmware: FirmwareConfig {
                packages: vec![
                    "intel-wifi".to_string(),
                    "amd-gpu".to_string(),
                    "nvidia".to_string(),
                    "bluetooth".to_string(),
                    "ethernet".to_string(),
                    "audio".to_string(),
                ],
                ..Default::default()
            },
            compression: CompressionConfig {
                algorithm: "zstd".to_string(),
                level: Some(3),
                threads: Some(0),
                ..Default::default()
            },
            microcode: MicrocodeConfig {
                enabled: true,
                vendor: Some("auto".to_string()),
                early_initrd: true,
                ..Default::default()
            },
            hooks: HookConfig {
                builtin: vec!["default".to_string()],
                ..Default::default()
            },
            ..Default::default()
        }
    }

    pub fn server() -> Profile {
        Profile {
            name: "server".to_string(),
            description: "Server initramfs with RAID, LVM, and encryption support".to_string(),
            modules: ModuleConfig {
                include: vec![
                    "base".to_string(),
                    "busybox".to_string(),
                    "kmod".to_string(),
                    "udevd".to_string(),
                    "network".to_string(),
                    "filesystem".to_string(),
                    "crypto".to_string(),
                ],
                categories: vec![
                    "base".to_string(),
                    "busybox".to_string(),
                    "kmod".to_string(),
                    "udevd".to_string(),
                    "network".to_string(),
                    "filesystem".to_string(),
                    "crypto".to_string(),
                ],
                ..Default::default()
            },
            firmware: FirmwareConfig {
                packages: vec![
                    "ethernet".to_string(),
                    "storage".to_string(),
                ],
                ..Default::default()
            },
            compression: CompressionConfig {
                algorithm: "zstd".to_string(),
                level: Some(6),
                threads: Some(0),
                ..Default::default()
            },
            microcode: MicrocodeConfig {
                enabled: true,
                vendor: Some("auto".to_string()),
                early_initrd: true,
                ..Default::default()
            },
            hooks: HookConfig {
                builtin: vec!["default".to_string(), "raid".to_string(), "lvm".to_string(), "crypto".to_string()],
                ..Default::default()
            },
            ..Default::default()
        }
    }

    pub fn live() -> Profile {
        Profile {
            name: "live".to_string(),
            description: "Live boot initramfs with overlay filesystem support".to_string(),
            modules: ModuleConfig {
                include: vec![
                    "base".to_string(),
                    "busybox".to_string(),
                    "kmod".to_string(),
                    "udevd".to_string(),
                    "network".to_string(),
                    "filesystem".to_string(),
                ],
                categories: vec![
                    "base".to_string(),
                    "busybox".to_string(),
                    "kmod".to_string(),
                    "udevd".to_string(),
                    "network".to_string(),
                    "filesystem".to_string(),
                ],
                extra_binaries: vec!["overlay".to_string(), "squashfs".to_string()],
                ..Default::default()
            },
            firmware: FirmwareConfig {
                packages: vec!["all".to_string()],
                ..Default::default()
            },
            compression: CompressionConfig {
                algorithm: "zstd".to_string(),
                level: Some(3),
                ..Default::default()
            },
            microcode: MicrocodeConfig {
                enabled: true,
                vendor: Some("auto".to_string()),
                early_initrd: true,
                ..Default::default()
            },
            hooks: HookConfig {
                builtin: vec!["default".to_string(), "overlay".to_string()],
                ..Default::default()
            },
            ..Default::default()
        }
    }

    pub fn get_all_templates() -> HashMap<&'static str, Profile> {
        let mut templates = HashMap::new();
        templates.insert("minimal", minimal());
        templates.insert("desktop", desktop());
        templates.insert("server", server());
        templates.insert("live", live());
        templates
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_profile() {
        let profile = Profile::default();
        assert_eq!(profile.name, "default");
        assert!(!profile.modules.include.is_empty());
    }

    #[test]
    fn test_profile_templates() {
        let minimal = templates::minimal();
        assert_eq!(minimal.name, "minimal");
        assert_eq!(minimal.modules.include, vec!["base"]);

        let desktop = templates::desktop();
        assert_eq!(desktop.name, "desktop");
        assert!(desktop.modules.include.contains(&"crypto".to_string()));

        let server = templates::server();
        assert_eq!(server.name, "server");
        assert!(server.hooks.builtin.contains(&"raid".to_string()));

        let live = templates::live();
        assert_eq!(live.name, "live");
        assert!(live.modules.extra_binaries.contains(&"overlay".to_string()));
    }

    #[test]
    fn test_profile_manager() {
        let manager = ProfileManager::new().unwrap();
        let profiles = manager.list_profiles();
        // May be empty in test environment
    }
}