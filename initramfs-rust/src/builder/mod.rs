//! Initramfs Builder
//!
//! Main builder that coordinates all components to create initramfs

use anyhow::{Context, Result};
use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use walkdir::WalkDir;

use crate::compression::{Algorithm, Compressor};
use crate::firmware::{FirmwareCollector, FirmwareFile};
use crate::hooks::{builtin, HookContext, HookManager, HookPoint, HookScriptGenerator};
use crate::kernel::ModulesDep;
use crate::microcode::{detect_cpu_vendor, MicrocodeCollector, MicrocodeFile, MicrocodeVendor};
use crate::module::{ModuleCategory, ModuleRegistry};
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
    /// Root filesystems used to resolve binaries, libraries, and configs.
    source_roots: Vec<PathBuf>,
    /// Explicit opt-out for fixture/archive tests; production builds fail closed.
    allow_missing_files: bool,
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
            source_roots: vec![PathBuf::from("/")],
            allow_missing_files: false,
        };

        // Set compression from profile
        builder.compression =
            Algorithm::from_extension(&profile.compression.algorithm).unwrap_or(Algorithm::Zstd);
        builder.compression_level = profile.compression.level;

        // Add built-in hooks
        builder.add_builtin_hooks()?;

        Ok(builder)
    }

    fn create_base_dirs(root: &Path) -> Result<()> {
        let dirs = [
            "bin",
            "sbin",
            "etc",
            "lib",
            "lib64",
            "usr/bin",
            "usr/sbin",
            "usr/lib",
            "usr/lib64",
            "proc",
            "sys",
            "dev",
            "run",
            "tmp",
            "var",
            "root",
            "etc/modprobe.d",
            "etc/modules-load.d",
            "etc/udev/rules.d",
            "lib/firmware",
            "lib/modules",
            "kernel/x86/microcode",
            "etc/initramfs/hooks/pre-mount",
            "etc/initramfs/hooks/mount",
            "etc/initramfs/hooks/cleanup",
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
        vec![crate::hooks::Hook::new("mdadm-assemble", HookPoint::PreMount, "mdadm")
            .with_args(vec!["--assemble".to_string(), "--scan".to_string()])
            .with_description("Assemble RAID arrays")
            .optional()]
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
        vec![crate::hooks::Hook::new("cryptsetup-luks", HookPoint::PreMount, "cryptsetup")
            .with_args(vec!["luksOpen".to_string()])
            .with_description("Open LUKS encrypted devices")
            .optional()]
    }

    fn get_overlay_hooks(&self) -> Vec<crate::hooks::Hook> {
        vec![crate::hooks::Hook::new("setup-overlay", HookPoint::Mount, "mount")
            .with_args(vec![
                "-t".to_string(),
                "overlay".to_string(),
                "overlay".to_string(),
                "/sysroot".to_string(),
            ])
            .with_description("Mount overlay filesystem")
            .optional()]
    }

    pub fn set_compression(&mut self, algorithm: Algorithm) {
        self.compression = algorithm;
    }

    pub fn set_compression_level(&mut self, level: i32) {
        self.compression_level = Some(level);
    }

    /// Replace the source roots used for host/rootfs file discovery.
    pub fn set_source_roots(&mut self, roots: Vec<PathBuf>) {
        self.source_roots = roots;
    }

    /// Allow missing files only for explicit fixture or archive-generation tests.
    pub fn set_allow_missing_files(&mut self, allow: bool) {
        self.allow_missing_files = allow;
    }

    fn missing_file(&self, kind: &str, name: &str) -> Result<()> {
        if self.allow_missing_files {
            tracing::warn!("{} not found: {}", kind, name);
            return Ok(());
        }

        let roots = self
            .source_roots
            .iter()
            .map(|root| root.display().to_string())
            .collect::<Vec<_>>()
            .join(", ");
        anyhow::bail!("Required {} not found: {} (source roots: {})", kind, name, roots)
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

        // 7. Execute pre-mount hooks (DISABLED - hooks run at boot time, not build time)
        // self.execute_hooks(HookPoint::PreMount).await?;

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
        let deps =
            ModulesDep::load_from_dirs(&self.kernel_version, &self.profile.kernel.module_dirs)?;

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
            if let Some(files) =
                crate::firmware::known_firmware::get_firmware_packages().get(pkg.as_str())
            {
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
        let relative = Path::new(name.strip_prefix('/').unwrap_or(name));
        let file_name =
            relative.file_name().ok_or_else(|| anyhow::anyhow!("Invalid binary path: {}", name))?;

        for root in &self.source_roots {
            let candidates = if relative.components().count() > 1 {
                vec![root.join(relative)]
            } else {
                ["usr/bin", "bin", "usr/sbin", "sbin", "usr/local/bin"]
                    .iter()
                    .map(|dir| root.join(dir).join(relative))
                    .collect()
            };

            for src in candidates {
                if !src.is_file() {
                    continue;
                }
                let dest = self.root_dir.join("bin").join(file_name);
                fs::copy(&src, &dest).with_context(|| {
                    format!("Failed to copy {} to {}", src.display(), dest.display())
                })?;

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

        self.missing_file("binary", name)
    }

    fn copy_library(&self, name: &str) -> Result<()> {
        let relative = Path::new(name.strip_prefix('/').unwrap_or(name));
        let file_name = relative
            .file_name()
            .ok_or_else(|| anyhow::anyhow!("Invalid library path: {}", name))?;

        for root in &self.source_roots {
            let candidates = if relative.components().count() > 1 {
                vec![root.join(relative)]
            } else {
                [
                    "usr/lib",
                    "lib",
                    "usr/lib64",
                    "lib64",
                    "usr/local/lib",
                    "usr/lib/x86_64-linux-gnu",
                    "lib/x86_64-linux-gnu",
                ]
                .iter()
                .map(|dir| root.join(dir).join(relative))
                .collect()
            };

            for src in candidates {
                if !src.is_file() {
                    continue;
                }
                // Keep the historical /lib layout, and also satisfy glibc
                // builds whose interpreter is /lib64/ld-linux-x86-64.so.2 and
                // whose default library search path is /usr/lib64. An initramfs
                // normally has no ld.so.cache, so /lib alone is not sufficient.
                for directory in ["lib", "lib64", "usr/lib64"] {
                    let dest = self.root_dir.join(directory).join(file_name);
                    fs::copy(&src, &dest).with_context(|| {
                        format!("Failed to copy {} to {}", src.display(), dest.display())
                    })?;
                }
                return Ok(());
            }
        }

        self.missing_file("library", name)
    }

    fn copy_config(&self, path: &str) -> Result<()> {
        let relative = Path::new(path.strip_prefix('/').unwrap_or(path));
        if relative.as_os_str().is_empty() {
            anyhow::bail!("Invalid empty config path");
        }

        for root in &self.source_roots {
            let src = root.join(relative);
            if !src.exists() {
                continue;
            }

            let dest = self.root_dir.join(relative);
            if src.is_dir() {
                self.copy_dir_recursive(&src, &dest)?;
            } else {
                if let Some(parent) = dest.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::copy(&src, &dest).with_context(|| {
                    format!("Failed to copy {} to {}", src.display(), dest.display())
                })?;
            }
            return Ok(());
        }

        self.missing_file("config", path)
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
        let deps =
            ModulesDep::load_from_dirs(&self.kernel_version, &self.profile.kernel.module_dirs)?;

        let module_dir = match ModulesDep::find_module_dir_in(
            &self.kernel_version,
            &self.profile.kernel.module_dirs,
        ) {
            Ok(dir) => dir,
            Err(_) => {
                if self.kernel_modules.is_empty() {
                    return Ok(());
                }
                return self.missing_file("kernel module directory", &self.kernel_version);
            }
        };

        for module_name in &self.kernel_modules {
            if deps.builtin_modules.contains(module_name) {
                continue;
            }

            match deps.modules.get(module_name) {
                Some(module) => {
                    let Some(src) = Self::resolve_module_file(&module_dir, &module.path) else {
                        return self.missing_file("kernel module", module_name);
                    };

                    let rel_path = src
                        .strip_prefix(&module_dir)
                        .map_err(|_| anyhow::anyhow!("Module path outside module directory"))?;
                    let dest =
                        self.root_dir.join("lib/modules").join(&self.kernel_version).join(rel_path);

                    if let Some(parent) = dest.parent() {
                        fs::create_dir_all(parent)?;
                    }
                    fs::copy(&src, &dest).with_context(|| {
                        format!("Failed to copy {} to {}", src.display(), dest.display())
                    })?;
                }
                None if self.profile.kernel.builtin_modules.contains(module_name) => {}
                None => return self.missing_file("kernel module", module_name),
            }
        }

        // Copy metadata only when loadable kernel modules were actually requested.
        if !self.kernel_modules.is_empty() {
            for file in [
                "modules.dep",
                "modules.alias",
                "modules.builtin",
                "modules.firmware",
                "modules.order",
            ] {
                let src = module_dir.join(file);
                if src.exists() {
                    let dest =
                        self.root_dir.join("lib/modules").join(&self.kernel_version).join(file);
                    if let Some(parent) = dest.parent() {
                        fs::create_dir_all(parent)?;
                    }
                    fs::copy(&src, &dest)?;
                }
            }
        }

        Ok(())
    }

    fn resolve_module_file(module_dir: &Path, relative: &Path) -> Option<PathBuf> {
        // modules.dep usually records uncompressed `.ko` paths; distribution
        // kernels often ship compressed `.ko.zst`, `.ko.xz`, or `.ko.gz`.
        let relative_str = relative.to_string_lossy();
        let base = relative_str.strip_suffix(".ko").unwrap_or(&relative_str);
        let mut candidates = vec![module_dir.join(relative)];
        for suffix in [".ko.zst", ".ko.xz", ".ko.gz", ".ko"] {
            candidates.push(module_dir.join(format!("{}{}", base, suffix)));
        }

        for src in candidates {
            if src.is_file() {
                return Some(src);
            }
        }

        None
    }

    async fn generate_init_script(&self) -> Result<()> {
        // Generate hook scripts
        let hook_gen = HookScriptGenerator::new(
            self.hook_manager.list_all_hooks().into_iter().cloned().collect(),
        );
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
            .with_firmware(
                self.firmware_files
                    .iter()
                    .map(|f| f.destination.to_string_lossy().to_string())
                    .collect(),
            );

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

        // Ensure parent directory exists
        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent).with_context(|| {
                format!("Failed to create parent directory {}", parent.display())
            })?;
        }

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
            let uid = metadata.uid() as u64;
            let gid = metadata.gid() as u64;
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

        // Ensure parent directory exists
        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent).with_context(|| {
                format!("Failed to create parent directory {}", parent.display())
            })?;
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

    #[test]
    fn test_required_files_fail_closed_without_explicit_opt_out() {
        let source = TempDir::new().unwrap();
        let mut profile = templates::minimal();
        profile.kernel.module_dirs = vec![source.path().to_string_lossy().into_owned()];
        let mut builder = InitramfsBuilder::new(&profile, "6.5.0-test").unwrap();
        builder.set_source_roots(vec![source.path().to_path_buf()]);
        builder.kernel_modules.push("missing".to_string());

        for (kind, error) in [
            ("binary", builder.copy_binary("missing-tool").unwrap_err()),
            ("library", builder.copy_library("libmissing.so").unwrap_err()),
            ("config", builder.copy_config("etc/missing.conf").unwrap_err()),
            ("kernel module directory", builder.copy_kernel_modules().unwrap_err()),
        ] {
            let message = error.to_string();
            assert!(
                message.contains(&format!("Required {kind} not found")),
                "unexpected error: {message}"
            );
        }

        builder.set_allow_missing_files(true);
        builder.copy_binary("missing-tool").unwrap();
        builder.copy_library("libmissing.so").unwrap();
        builder.copy_config("etc/missing.conf").unwrap();
        builder.copy_kernel_modules().unwrap();
    }

    #[test]
    fn test_binary_uses_configured_source_root() {
        let source = TempDir::new().unwrap();
        fs::create_dir_all(source.path().join("usr/bin")).unwrap();
        fs::write(source.path().join("usr/bin/test-tool"), b"fixture").unwrap();

        let profile = templates::minimal();
        let mut builder = InitramfsBuilder::new(&profile, "6.5.0-test").unwrap();
        builder.set_source_roots(vec![source.path().to_path_buf()]);
        builder.copy_binary("test-tool").unwrap();

        let copied = builder.root_dir.join("bin/test-tool");
        assert_eq!(fs::read(copied).unwrap(), b"fixture");
    }

    #[test]
    fn test_library_covers_glibc_loader_search_paths() {
        let source = TempDir::new().unwrap();
        fs::create_dir_all(source.path().join("usr/lib64")).unwrap();
        fs::write(source.path().join("usr/lib64/libfixture.so"), b"fixture").unwrap();

        let profile = templates::minimal();
        let mut builder = InitramfsBuilder::new(&profile, "6.5.0-test").unwrap();
        builder.set_source_roots(vec![source.path().to_path_buf()]);
        builder.copy_library("libfixture.so").unwrap();

        for directory in ["lib", "lib64", "usr/lib64"] {
            let copied = builder.root_dir.join(directory).join("libfixture.so");
            assert_eq!(fs::read(copied).unwrap(), b"fixture");
        }
    }

    #[tokio::test]
    async fn test_configured_modules_and_compressed_dependencies() {
        let source = TempDir::new().unwrap();
        let module_dir = source.path().join("6.5.0-test");
        let drivers = module_dir.join("kernel/drivers/demo");
        fs::create_dir_all(&drivers).unwrap();
        fs::write(
            module_dir.join("modules.dep"),
            "kernel/drivers/demo/demo.ko: kernel/drivers/demo/dep.ko\n\
             kernel/drivers/demo/dep.ko:\n",
        )
        .unwrap();
        fs::write(drivers.join("demo.ko.zst"), b"zstd fixture").unwrap();
        fs::write(drivers.join("dep.ko.xz"), b"xz fixture").unwrap();

        let mut profile = templates::minimal();
        profile.kernel.module_dirs = vec![source.path().to_string_lossy().into_owned()];
        profile.kernel.builtin_modules = vec!["demo".to_string()];
        let mut builder = InitramfsBuilder::new(&profile, "6.5.0-test").unwrap();
        builder.resolve_kernel_modules().await.unwrap();
        assert_eq!(builder.kernel_modules, ["dep", "demo"]);

        builder.copy_kernel_modules().unwrap();
        let copied_modules = builder.root_dir.join("lib/modules/6.5.0-test");
        assert_eq!(
            fs::read(copied_modules.join("kernel/drivers/demo/demo.ko.zst")).unwrap(),
            b"zstd fixture"
        );
        assert_eq!(
            fs::read(copied_modules.join("kernel/drivers/demo/dep.ko.xz")).unwrap(),
            b"xz fixture"
        );
        assert!(copied_modules.join("modules.dep").is_file());
    }
}
