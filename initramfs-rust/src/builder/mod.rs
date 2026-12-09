//! Initramfs Builder
//!
//! Main builder that coordinates all components to create initramfs

use anyhow::{Context, Result};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::fs;
use std::io::Write;
use tempfile::TempDir;
use walkdir::WalkDir;

use crate::module::{ModuleRegistry, ModuleCategory};
use crate::kernel::ModulesDep;
use crate::firmware::{FirmwareCollector, FirmwareFile};
use crate::compression::{Compressor, Algorithm};
use crate::microcode::{MicrocodeCollector, MicrocodeFile, detect_cpu_vendor, MicrocodeVendor};
use crate::hooks::{HookManager, HookContext, builtin, HookScriptGenerator, HookPoint};
use crate::profile::Profile;

pub struct InitramfsBuilder {
    profile: Profile,
    kernel_version: String,
    temp_dir: TempDir,
    root_dir: PathBuf,
    modules: Vec<String>,
    firmware_files: Vec<FirmwareFile>,
    microcode_files: Vec<MicrocodeFile>,
    kernel_modules: Vec<String>,
    compression: Algorithm,
    compression_level: Option<i32>,
    hook_manager: HookManager,
}

impl InitramfsBuilder {
    pub fn new(profile: &Profile, kernel_version: &str) -> Result<Self> {
        let temp_dir = TempDir::new().context("Failed to create temp directory")?;
        let root_dir = temp_dir.path().to_path_buf();

        // Create basic directory structure
        Self::create_base_dirs(&root_dir)?;

        let mut builder = Self {
            profile: profile.clone(),
            kernel_version: kernel_version.to_string(),
            temp_dir,
            root_dir,
            modules: Vec::new(),
            firmware_files: Vec::new(),
            microcode_files: Vec::new(),
            kernel_modules: Vec::new(),
            compression: Algorithm::default(),
            compression_level: None,
            hook_manager: HookManager::new(),
        };

        // Set compression from profile
        builder.compression = Algorithm::from_extension(&profile.compression.algorithm)
            .unwrap_or(Algorithm::Zstd);
        builder.compression_level = profile.compression.level;

        // Add built-in hooks
        builder.add_builtin_hooks()?;

        Ok(builder)
    }

    fn create_base_dirs(root: &Path) -> Result<()> {
        let dirs = [
            "bin", "sbin", "etc", "lib", "lib64", "usr/bin", "usr/sbin", "usr/lib", "usr/lib64",
            "proc", "sys", "dev", "run", "tmp", "var", "root",
            "etc/modprobe.d", "etc/modules-load.d", "etc/udev/rules.d",
            "lib/firmware", "lib/modules", "kernel/x86/microcode",
            "etc/initramfs/hooks/pre-mount", "etc/initramfs/hooks/mount", "etc/initramfs/hooks/cleanup",
        ];

        for dir in &dirs {
            fs::create_dir_all(root.join(dir))?;
        }

        Ok(())
    }

    fn add_builtin_hooks(&mut self) -> Result<()> {
        let hook_names = &self.profile.hooks.builtin;
        
        for name in hook_names {
            let hooks = match name.as_str() {
                "default" => builtin::get_default_hooks(),
                "minimal" => builtin::get_minimal_hooks(),
                "raid" => self.get_raid_hooks(),
                "lvm" => self.get_lvm_hooks(),
                "crypto" => self.get_crypto_hooks(),
                "overlay" => self.get_overlay_hooks(),
                _ => continue,
            };
            
            self.hook_manager.add_hooks(hooks);
        }

        // Add custom hooks from profile
        for custom in &self.profile.hooks.custom {
            let point = HookPoint::from_str(&custom.point);
            let mut hook = crate::hooks::Hook::new(&custom.name, point, &custom.command)
                .with_args(custom.args.clone())
                .with_timeout(custom.timeout.unwrap_or(30));
            
            if !custom.required {
                hook = hook.optional();
            }
            
            for (k, v) in &custom.environment {
                hook = hook.with_env(k, v);
            }
            
            self.hook_manager.add_hook(hook);
        }

        Ok(())
    }

    fn get_raid_hooks(&self) -> Vec<crate::hooks::Hook> {
        vec![
            crate::hooks::Hook::new("mdadm-assemble", HookPoint::PreMount, "mdadm")
                .with_args(vec!["--assemble".to_string(), "--scan".to_string()])
                .with_description("Assemble RAID arrays")
                .optional(),
        ]
    }

    fn get_lvm_hooks(&self) -> Vec<crate::hooks::Hook> {
        vec![
            crate::hooks::Hook::new("lvm-vgscan", HookPoint::PreMount, "vgscan")
                .with_description("Scan for LVM volume groups")
                .optional(),
            crate::hooks::Hook::new("lvm-vgchange", HookPoint::PreMount, "vgchange")
                .with_args(vec!["-ay".to_string()])
                .with_description("Activate LVM volume groups")
                .optional(),
        ]
    }

    fn get_crypto_hooks(&self) -> Vec<crate::hooks::Hook> {
        vec![
            crate::hooks::Hook::new("cryptsetup-luks", HookPoint::PreMount, "cryptsetup")
                .with_args(vec!["luksOpen".to_string()])
                .with_description("Open LUKS encrypted devices")
                .optional(),
        ]
    }

    fn get_overlay_hooks(&self) -> Vec<crate::hooks::Hook> {
        vec![
            crate::hooks::Hook::new("setup-overlay", HookPoint::Mount, "mount")
                .with_args(vec!["-t".to_string(), "overlay".to_string(), "overlay".to_string(), "/sysroot".to_string()])
                .with_description("Mount overlay filesystem")
                .optional(),
        ]
    }

    pub fn set_compression(&mut self, algorithm: Algorithm) {
        self.compression = algorithm;
    }

    pub fn set_compression_level(&mut self, level: i32) {
        self.compression_level = Some(level);
    }

    /// Build the complete initramfs
    pub async fn build(&mut self, output: &Path) -> Result<()> {
        tracing::info!("Building initramfs for kernel {}", self.kernel_version);

        // 1. Resolve and collect modules
        self.collect_modules().await?;

        // 2. Resolve kernel module dependencies
        self.resolve_kernel_modules().await?;

        // 3. Collect firmware
        self.collect_firmware().await?;

        // 4. Collect microcode
        self.collect_microcode().await?;

        // 5. Copy binaries, libraries, configs
        self.copy_files().await?;

        // 6. Generate init script with hooks
        self.generate_init_script().await?;

        // 7. Execute pre-mount hooks
        self.execute_hooks(HookPoint::PreMount).await?;

        // 8. Create cpio archive
        self.create_cpio_archive(output).await?;

        // 9. Compress
        self.compress_output(output).await?;

        tracing::info!("Initramfs built successfully: {}", output.display());
        Ok(())
    }

    async fn collect_modules(&mut self) -> Result<()> {
        let registry = ModuleRegistry::load_default()?;
        
        // Get modules from profile
        let mut module_names = self.profile.modules.include.clone();
        module_names.extend(self.profile.modules.categories.iter().flat_map(|c| {
            let cat = match c.as_str() {
                "base" => ModuleCategory::Base,
                "busybox" => ModuleCategory::Busybox,
                "kmod" => ModuleCategory::Kmod,
                "udevd" => ModuleCategory::Udevd,
                "runit" => ModuleCategory::Runit,
                "network" => ModuleCategory::Network,
                "filesystem" => ModuleCategory::Filesystem,
                "crypto" => ModuleCategory::Crypto,
                _ => return Vec::new(),
            };
            registry.get_by_category(cat).into_iter().map(|m| m.name.clone()).collect()
        }));

        // Add extra binaries as pseudo-modules
        for bin in &self.profile.modules.extra_binaries {
            module_names.push(format!("binary:{}", bin));
        }

        // Remove excluded
        let exclude_set: HashSet<_> = self.profile.modules.exclude.iter().collect();
        module_names.retain(|m| !exclude_set.contains(m));

        // Resolve dependencies
        self.modules = registry.resolve_dependencies(&module_names)?;

        tracing::info!("Resolved modules: {:?}", self.modules);
        Ok(())
    }

    async fn resolve_kernel_modules(&mut self) -> Result<()> {
        let deps = ModulesDep::load(&self.kernel_version)?;

        // Get kernel modules from profile
        let mut kernel_modules = self.profile.kernel.builtin_modules.clone();
        
        // Add kernel modules from selected modules
        let registry = ModuleRegistry::load_default()?;
        for module_name in &self.modules {
            if let Some(module) = registry.get(module_name) {
                kernel_modules.extend(module.kernel_modules.clone());
            }
        }

        // Resolve dependencies
        self.kernel_modules = deps.resolve_dependencies(&kernel_modules)?;

        // Get required firmware
        let firmware = deps.get_firmware_for_modules(&self.kernel_modules);
        for fw in firmware {
            self.profile.firmware.include.push(fw);
        }

        tracing::info!("Resolved kernel modules: {:?}", self.kernel_modules);
        Ok(())
    }

    async fn collect_firmware(&mut self) -> Result<()> {
        let mut collector = FirmwareCollector::new();

        // Add extra firmware directories
        for dir in &self.profile.firmware.extra_dirs {
            collector.add_firmware_dir(dir);
        }

        // Add firmware packages
        for pkg in &self.profile.firmware.packages {
            if let Some(files) = crate::firmware::known_firmware::get_firmware_packages().get(pkg.as_str()) {
                for pattern in files {
                    collector.include_firmware(pattern);
                }
            }
        }

        // Add explicitly included firmware
        collector.include_firmware_list(&self.profile.firmware.include);

        // Collect
        self.firmware_files = collector.collect(&self.profile.firmware.include)?;

        // Copy to root
        collector.copy_to_initramfs(&self.firmware_files, &self.root_dir)?;

        tracing::info!("Collected {} firmware files", self.firmware_files.len());
        Ok(())
    }

    async fn collect_microcode(&mut self) -> Result<()> {
        if !self.profile.microcode.enabled {
            return Ok(());
        }

        let mut collector = MicrocodeCollector::new();

        // Set vendor
        if let Some(vendor_str) = &self.profile.microcode.vendor {
            match vendor_str.as_str() {
                "intel" => collector = collector.force_vendor(MicrocodeVendor::Intel),
                "amd" => collector = collector.force_vendor(MicrocodeVendor::Amd),
                "auto" => {
                    if let Some(vendor) = detect_cpu_vendor() {
                        collector = collector.force_vendor(vendor);
                    }
                }
                _ => {}
            }
        }

        // Add extra paths
        for path in &self.profile.microcode.extra_paths {
            if path.contains("intel") {
                collector.add_intel_path(path);
            } else if path.contains("amd") {
                collector.add_amd_path(path);
            }
        }

        self.microcode_files = collector.collect()?;

        // Copy to root
        collector.copy_to_initramfs(&self.microcode_files, &self.root_dir)?;

        tracing::info!("Collected {} microcode files", self.microcode_files.len());
        Ok(())
    }

    async fn copy_files(&mut self) -> Result<()> {
        let registry = ModuleRegistry::load_default()?;

        // Track what we've copied
        let mut copied_bins = HashSet::new();
        let mut copied_libs = HashSet::new();
        let mut copied_configs = HashSet::new();

        // Copy module files
        for module_name in &self.modules {
            if let Some(module) = registry.get(module_name) {
                // Copy binaries
                for bin in &module.binaries {
                    if copied_bins.insert(bin.clone()) {
                        self.copy_binary(bin)?;
                    }
                }

                // Copy libraries
                for lib in &module.libraries {
                    if copied_libs.insert(lib.clone()) {
                        self.copy_library(lib)?;
                    }
                }

                // Copy configs
                for config in &module.config_files {
                    if copied_configs.insert(config.clone()) {
                        self.copy_config(config)?;
                    }
                }
            }
        }

        // Copy extra binaries
        for bin in &self.profile.modules.extra_binaries {
            if copied_bins.insert(bin.clone()) {
                self.copy_binary(bin)?;
            }
        }

        // Copy extra libraries
        for lib in &self.profile.modules.extra_libraries {
            if copied_libs.insert(lib.clone()) {
                self.copy_library(lib)?;
            }
        }

        // Copy extra configs
        for config in &self.profile.modules.extra_configs {
            if copied_configs.insert(config.clone()) {
                self.copy_config(config)?;
            }
        }

        // Copy kernel modules
        self.copy_kernel_modules()?;

        Ok(())
    }

    fn copy_binary(&self, name: &str) -> Result<()> {
        // Search in PATH and common locations
        let paths = [
            format!("/usr/bin/{}", name),
            format!("/bin/{}", name),
            format!("/usr/sbin/{}", name),
            format!("/sbin/{}", name),
            format!("/usr/local/bin/{}", name),
            // Windows fixtures for testing
            format!("H:/rustos/fixtures/usr/bin/{}", name),
            format!("H:/rustos/fixtures/bin/{}", name),
            format!("H:/rustos/fixtures/usr/sbin/{}", name),
            format!("H:/rustos/fixtures/sbin/{}", name),
        ];

        for path in &paths {
            let src = Path::new(path);
            if src.exists() {
                let dest = self.root_dir.join("bin").join(name);
                fs::copy(src, &dest)
                    .with_context(|| format!("Failed to copy {} to {}", src.display(), dest.display()))?;
                
                // Make executable
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let mut perms = fs::metadata(&dest)?.permissions();
                    perms.set_mode(0o755);
                    fs::set_permissions(&dest, perms)?;
                }
                return Ok(());
            }
        }

        // Try which command
        if let Ok(output) = std::process::Command::new("which").arg(name).output() {
            let path_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !path_str.is_empty() {
                let src = Path::new(&path_str);
                let dest = self.root_dir.join("bin").join(name);
                fs::copy(src, &dest)?;
                return Ok(());
            }
        }

        tracing::warn!("Binary not found: {}", name);
        Ok(())
    }

    fn copy_library(&self, name: &str) -> Result<()> {
        let paths = [
            format!("/usr/lib/{}", name),
            format!("/lib/{}", name),
            format!("/usr/lib64/{}", name),
            format!("/lib64/{}", name),
            format!("/usr/local/lib/{}", name),
            // Windows fixtures for testing
            format!("H:/rustos/fixtures/usr/lib/{}", name),
            format!("H:/rustos/fixtures/lib/{}", name),
            format!("H:/rustos/fixtures/usr/lib64/{}", name),
            format!("H:/rustos/fixtures/lib64/{}", name),
        ];

        for path in &paths {
            let src = Path::new(path);
            if src.exists() {
                let dest = self.root_dir.join("lib").join(name);
                fs::copy(src, &dest)
                    .with_context(|| format!("Failed to copy {} to {}", src.display(), dest.display()))?;
                return Ok(());
            }
        }

        // Try ldconfig
        if let Ok(output) = std::process::Command::new("ldconfig").arg("-p").output() {
            let output_str = String::from_utf8_lossy(&output.stdout);
            for line in output_str.lines() {
                if line.contains(name) {
                    if let Some(path) = line.split("=>").nth(1) {
                        let path = path.trim();
                        if path != "not found" {
                            let src = Path::new(path);
                            let dest = self.root_dir.join("lib").join(name);
                            fs::copy(src, &dest)?;
                            return Ok(());
                        }
                    }
                }
            }
        }

        tracing::warn!("Library not found: {}", name);
        Ok(())
    }

    fn copy_config(&self, path: &str) -> Result<()> {
        // First try the absolute path as-is
        let src = Path::new(path);
        if !src.exists() {
            // Try fixture paths for Windows testing
            let fixture_path = Path::new("H:/rustos/fixtures").join(path.strip_prefix('/').unwrap_or(path));
            if fixture_path.exists() {
                let src = fixture_path;
                let dest = self.root_dir.join(path.strip_prefix('/').unwrap_or(path));
                
                if src.is_dir() {
                    self.copy_dir_recursive(&src, &dest)?;
                } else {
                    if let Some(parent) = dest.parent() {
                        fs::create_dir_all(parent)?;
                    }
                    fs::copy(&src, &dest)?;
                }
                return Ok(());
            }
            
            tracing::warn!("Config not found: {}", path);
            return Ok(());
        }

        let dest = self.root_dir.join(path.strip_prefix('/').unwrap_or(path));
        
        if src.is_dir() {
            self.copy_dir_recursive(src, &dest)?;
        } else {
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(src, &dest)?;
        }

        Ok(())
    }

    fn copy_dir_recursive(&self, src: &Path, dest: &Path) -> Result<()> {
        fs::create_dir_all(dest)?;
        for entry in WalkDir::new(src).into_iter().filter_map(|e| e.ok()) {
            let src_path = entry.path();
            let rel_path = src_path.strip_prefix(src).unwrap();
            let dest_path = dest.join(rel_path);

            if src_path.is_dir() {
                fs::create_dir_all(&dest_path)?;
            } else {
                fs::copy(src_path, &dest_path)?;
            }
        }
        Ok(())
    }

    fn copy_kernel_modules(&self) -> Result<()> {
        let deps = ModulesDep::load(&self.kernel_version)?;

        for module_name in &self.kernel_modules {
            if let Some(module) = deps.modules.get(module_name) {
                let src = &module.path;
                let dest = self.root_dir.join("lib/modules").join(&self.kernel_version).join(&module.path);
                
                if let Some(parent) = dest.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::copy(src, &dest)?;
            }
        }

        // Copy modules.dep and related files
        let module_dir = deps.modules.values().next()
            .map(|m| m.path.parent().unwrap().to_path_buf())
            .unwrap_or_else(|| PathBuf::from(format!("/lib/modules/{}", self.kernel_version)));

        for file in ["modules.dep", "modules.alias", "modules.builtin", "modules.firmware", "modules.order"] {
            let src = module_dir.join(file);
            if src.exists() {
                let dest = self.root_dir.join("lib/modules").join(&self.kernel_version).join(file);
                fs::copy(&src, &dest)?;
            }
        }

        Ok(())
    }

    async fn generate_init_script(&self) -> Result<()> {
        // Generate hook scripts
        let hook_gen = HookScriptGenerator::new(self.hook_manager.list_all_hooks().into_iter().cloned().collect());
        hook_gen.generate_hook_scripts(&self.root_dir)?;

        // Generate main init script
        let init_script = hook_gen.generate_init_script();
        let init_path = self.root_dir.join("init");
        fs::write(&init_path, init_script)?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&init_path)?.permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&init_path, perms)?;
        }

        Ok(())
    }

    async fn execute_hooks(&mut self, point: HookPoint) -> Result<()> {
        let context = HookContext::new(&self.root_dir, &self.kernel_version)
            .with_modules(self.kernel_modules.clone())
            .with_firmware(self.firmware_files.iter().map(|f| f.destination.to_string_lossy().to_string()).collect());

        self.hook_manager.execute_hooks(point, &context)
    }

    pub async fn create_cpio_archive(&self, output: &Path) -> Result<()> {
        // Create cpio archive using newc format (manual implementation)
        let mut archive_data = Vec::new();
        
        // Walk the root directory and add all files
        for entry in WalkDir::new(&self.root_dir).into_iter().filter_map(|e| e.ok()) {
            let path = entry.path();
            if path == self.root_dir {
                continue;
            }

            let relative = path.strip_prefix(&self.root_dir).unwrap();
            let relative_str = relative.to_string_lossy();
            
            if path.is_dir() {
                // Directories are created implicitly by files
                continue;
            }

            let data = fs::read(path)?;
            let metadata = fs::metadata(path)?;
            
            // Write cpio newc header
            Self::write_cpio_header(&mut archive_data, &relative_str, &data, &metadata)?;
            
            // Write file data
            archive_data.write_all(&data)?;
            
            // Pad to 4-byte boundary
            let padding = (4 - (data.len() % 4)) % 4;
            archive_data.write_all(&vec![0u8; padding])?;
        }

        // Write trailer (end of archive)
        Self::write_cpio_trailer(&mut archive_data)?;

        // Pad final archive to 512-byte boundary (traditional)
        let padding = (512 - (archive_data.len() % 512)) % 512;
        archive_data.write_all(&vec![0u8; padding])?;

        fs::write(output, archive_data)
            .with_context(|| format!("Failed to write cpio archive to {}", output.display()))?;

        Ok(())
    }

    fn write_cpio_header(
        archive: &mut Vec<u8>,
        name: &str,
        data: &[u8],
        metadata: &fs::Metadata,
    ) -> Result<()> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            
            let name_bytes = name.as_bytes();
            let name_len = name_bytes.len() + 1; // +1 for null terminator
            
            // newc header fields (all hex ASCII, 8 chars each except magic which is 6)
            let magic = "070701";
            let ino = 1u64;
            let mode = metadata.mode() as u64;
            let uid = metadata.uid();
            let gid = metadata.gid();
            let nlink = metadata.nlink() as u64;
            let mtime = metadata.mtime() as u64;
            let filesize = data.len() as u64;
            let devmajor = 0u64;
            let devminor = 0u64;
            let rdevmajor = 0u64;
            let rdevminor = 0u64;
            let namesize = name_len as u64;
            let check = 0u64;

            // Write header fields as 8-char hex strings
            archive.write_all(magic.as_bytes())?;
            Self::write_hex8(archive, ino)?;
            Self::write_hex8(archive, mode)?;
            Self::write_hex8(archive, uid)?;
            Self::write_hex8(archive, gid)?;
            Self::write_hex8(archive, nlink)?;
            Self::write_hex8(archive, mtime)?;
            Self::write_hex8(archive, filesize)?;
            Self::write_hex8(archive, devmajor)?;
            Self::write_hex8(archive, devminor)?;
            Self::write_hex8(archive, rdevmajor)?;
            Self::write_hex8(archive, rdevminor)?;
            Self::write_hex8(archive, namesize)?;
            Self::write_hex8(archive, check)?;

            // Write name + null terminator
            archive.write_all(name_bytes)?;
            archive.write_all(&[0])?;

            // Pad header to 4-byte boundary
            let header_padding = (4 - ((6 + 13 * 8 + name_len) % 4)) % 4;
            archive.write_all(&vec![0u8; header_padding])?;

            Ok(())
        }
        
        #[cfg(not(unix))]
        {
            let name_bytes = name.as_bytes();
            let name_len = name_bytes.len() + 1; // +1 for null terminator
            
            // newc header fields (all hex ASCII, 8 chars each except magic which is 6)
            let magic = "070701";
            let ino = 1u64;
            let mode = 0o100644u64; // Regular file, rw-r--r--
            let uid = 0u64;
            let gid = 0u64;
            let nlink = 1u64;
            let mtime = 0u64;
            let filesize = data.len() as u64;
            let devmajor = 0u64;
            let devminor = 0u64;
            let rdevmajor = 0u64;
            let rdevminor = 0u64;
            let namesize = name_len as u64;
            let check = 0u64;

            // Write header fields as 8-char hex strings
            archive.write_all(magic.as_bytes())?;
            Self::write_hex8(archive, ino)?;
            Self::write_hex8(archive, mode)?;
            Self::write_hex8(archive, uid)?;
            Self::write_hex8(archive, gid)?;
            Self::write_hex8(archive, nlink)?;
            Self::write_hex8(archive, mtime)?;
            Self::write_hex8(archive, filesize)?;
            Self::write_hex8(archive, devmajor)?;
            Self::write_hex8(archive, devminor)?;
            Self::write_hex8(archive, rdevmajor)?;
            Self::write_hex8(archive, rdevminor)?;
            Self::write_hex8(archive, namesize)?;
            Self::write_hex8(archive, check)?;

            // Write name + null terminator
            archive.write_all(name_bytes)?;
            archive.write_all(&[0])?;

            // Pad header to 4-byte boundary
            let header_padding = (4 - ((6 + 13 * 8 + name_len) % 4)) % 4;
            archive.write_all(&vec![0u8; header_padding])?;

            Ok(())
        }
    }

    fn write_cpio_trailer(archive: &mut Vec<u8>) -> Result<()> {
        // Trailer is a header with name "TRAILER!!!" and zero size
        let name = "TRAILER!!!";
        let name_bytes = name.as_bytes();
        let name_len = name_bytes.len() + 1;

        let magic = "070701";
        let ino = 0u64;
        let mode = 0u64;
        let uid = 0u64;
        let gid = 0u64;
        let nlink = 1u64;
        let mtime = 0u64;
        let filesize = 0u64;
        let devmajor = 0u64;
        let devminor = 0u64;
        let rdevmajor = 0u64;
        let rdevminor = 0u64;
        let namesize = name_len as u64;
        let check = 0u64;

        archive.write_all(magic.as_bytes())?;
        Self::write_hex8(archive, ino)?;
        Self::write_hex8(archive, mode)?;
        Self::write_hex8(archive, uid)?;
        Self::write_hex8(archive, gid)?;
        Self::write_hex8(archive, nlink)?;
        Self::write_hex8(archive, mtime)?;
        Self::write_hex8(archive, filesize)?;
        Self::write_hex8(archive, devmajor)?;
        Self::write_hex8(archive, devminor)?;
        Self::write_hex8(archive, rdevmajor)?;
        Self::write_hex8(archive, rdevminor)?;
        Self::write_hex8(archive, namesize)?;
        Self::write_hex8(archive, check)?;

        archive.write_all(name_bytes)?;
        archive.write_all(&[0])?;

        // Pad to 4-byte boundary
        let header_padding = (4 - ((6 + 13 * 8 + name_len) % 4)) % 4;
        archive.write_all(&vec![0u8; header_padding])?;

        Ok(())
    }

    fn write_hex8(archive: &mut Vec<u8>, value: u64) -> Result<()> {
        let hex = format!("{:08x}", value);
        archive.write_all(hex.as_bytes())?;
        Ok(())
    }

    async fn compress_output(&self, output: &Path) -> Result<()> {
        if self.compression == Algorithm::None {
            return Ok(());
        }

        let data = fs::read(output)?;
        let compressor = Compressor::new(self.compression);
        
        if let Some(level) = self.compression_level {
            let compressor = compressor.with_level(level);
            let compressed = compressor.compress(&data)?;
            fs::write(output, compressed)?;
        } else {
            let compressed = compressor.compress(&data)?;
            fs::write(output, compressed)?;
        }

        tracing::info!("Compressed with {:?}", self.compression);
        Ok(())
    }

    pub fn get_root_dir(&self) -> &Path {
        &self.root_dir
    }

    pub fn get_modules(&self) -> &[String] {
        &self.modules
    }

    pub fn get_kernel_modules(&self) -> &[String] {
        &self.kernel_modules
    }

    pub fn get_firmware_files(&self) -> &[FirmwareFile] {
        &self.firmware_files
    }

    pub fn get_microcode_files(&self) -> &[MicrocodeFile] {
        &self.microcode_files
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::templates;

    #[tokio::test]
    async fn test_builder_creation() {
        let profile = templates::minimal();
        let builder = InitramfsBuilder::new(&profile, "6.5.0-test").unwrap();
        assert_eq!(builder.kernel_version, "6.5.0-test");
    }

    #[tokio::test]
    async fn test_module_collection() {
        let profile = templates::minimal();
        let mut builder = InitramfsBuilder::new(&profile, "6.5.0-test").unwrap();
        builder.collect_modules().await.unwrap();
        assert!(builder.modules.contains(&"base".to_string()));
    }
}