//! File installation logic for initramfs

use std::{
    collections::{HashMap, HashSet},
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::Arc,
};
use walkdir::WalkDir;

use crate::{Config, Error, ModuleDatabase, Result};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum InstallSource {
    /// File from host system
    Host(PathBuf),
    /// File from kernel modules directory
    Module(PathBuf),
    /// Firmware file
    Firmware(PathBuf),
    /// Binary from host PATH or specified directories
    Binary(PathBuf),
    /// Generated content (init script, etc.)
    Generated(String, Vec<u8>),
    /// Symlink
    Symlink(PathBuf, PathBuf),
    /// Directory
    Directory(PathBuf),
}

#[derive(Debug, Clone)]
pub struct InstallItem {
    pub source: InstallSource,
    pub destination: PathBuf,
    pub mode: Option<u32>,
    pub uid: Option<u32>,
    pub gid: Option<u32>,
    pub optional: bool,
    pub strip: bool,
    pub follow_symlinks: bool,
}

impl InstallItem {
    pub fn new(source: InstallSource, destination: PathBuf) -> Self {
        Self {
            source,
            destination,
            mode: None,
            uid: None,
            gid: None,
            optional: false,
            strip: false,
            follow_symlinks: true,
        }
    }

    pub fn optional(mut self, optional: bool) -> Self {
        self.optional = optional;
        self
    }

    pub fn mode(mut self, mode: u32) -> Self {
        self.mode = Some(mode);
        self
    }

    pub fn strip(mut self, strip: bool) -> Self {
        self.strip = strip;
        self
    }

    pub fn source_description(&self) -> String {
        match &self.source {
            InstallSource::Host(p) => format!("host:{}", p.display()),
            InstallSource::Module(p) => format!("module:{}", p.display()),
            InstallSource::Firmware(p) => format!("firmware:{}", p.display()),
            InstallSource::Binary(p) => format!("binary:{}", p.display()),
            InstallSource::Generated(name, _) => format!("generated:{}", name),
            InstallSource::Symlink(target, _) => format!("symlink:{}", target.display()),
            InstallSource::Directory(p) => format!("dir:{}", p.display()),
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct InstallPlan {
    pub items: Vec<InstallItem>,
    pub directories: HashSet<PathBuf>,
    pub seen: HashSet<PathBuf>,
    pub db: Option<Arc<ModuleDatabase>>,
}

impl InstallPlan {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, item: InstallItem) {
        self.directories.insert(item.destination.parent().unwrap_or(Path::new("/")).to_path_buf());
        self.items.push(item);
    }

    pub fn add_file(&mut self, src: PathBuf, dst: PathBuf, optional: bool) -> Result<()> {
        if !src.exists() {
            if optional {
                return Ok(());
            }
            return Err(Error::NotFound(format!("Source file not found: {}", src.display())));
        }
        self.add(InstallItem::new(InstallSource::Host(src), dst).optional(optional));
        Ok(())
    }

    pub fn add_binary(&mut self, name: &str, dst: PathBuf, binary_dirs: &[PathBuf], optional: bool) -> Result<()> {
        let path = self.find_binary(name, binary_dirs)?;
        self.add_file(path, dst, optional)
    }

    fn find_binary(&self, name: &str, binary_dirs: &[PathBuf]) -> Result<PathBuf> {
        // Check explicit directories first
        for dir in binary_dirs {
            let path = dir.join(name);
            if path.exists() {
                return Ok(path);
            }
        }

        // Check PATH
        if let Ok(path_var) = std::env::var("PATH") {
            for dir in path_var.split(':') {
                let path = Path::new(dir).join(name);
                if path.exists() {
                    return Ok(path);
                }
            }
        }

        // Common locations
        let common_dirs = [
            "/usr/bin",
            "/bin",
            "/usr/sbin",
            "/sbin",
            "/usr/local/bin",
            "/usr/local/sbin",
        ];
        for dir in &common_dirs {
            let path = Path::new(dir).join(name);
            if path.exists() {
                return Ok(path);
            }
        }

        Err(Error::NotFound(format!("Binary not found: {}", name)))
    }

    pub fn add_module(&mut self, module_name: &str, db: &ModuleDatabase, dst_base: &Path) -> Result<()> {
        let module = db.get_module(module_name)
            .ok_or_else(|| Error::NotFound(format!("Module not found: {}", module_name)))?;

        let dst = dst_base.join("lib/modules").join(&db.kernel_version.version_full)
            .join(module.path.strip_prefix(&db.module_dir)
                .unwrap_or_else(|_| module.path.as_path()));

        self.add(InstallItem::new(InstallSource::Module(module.path.clone()), dst));
        Ok(())
    }

    pub fn add_firmware(&mut self, firmware_name: &str, firmware_dirs: &[PathBuf], dst_base: &Path) -> Result<()> {
        for dir in firmware_dirs {
            let src = dir.join(firmware_name);
            if src.exists() {
                let dst = dst_base.join("lib/firmware").join(firmware_name);
                self.add(InstallItem::new(InstallSource::Firmware(src), dst));
                return Ok(());
            }
        }
        Err(Error::NotFound(format!("Firmware not found: {}", firmware_name)))
    }

    pub fn add_directory(&mut self, path: PathBuf) {
        self.directories.insert(path);
    }

    pub fn add_generated(&mut self, name: &str, content: Vec<u8>, dst_base: &Path) {
        let dst = dst_base.join(name);
        self.add(InstallItem::new(InstallSource::Generated(name.to_string(), content), dst));
    }

    pub fn add_symlink(&mut self, target: PathBuf, link: PathBuf, dst_base: &Path) {
        let dst = dst_base.join(&link);
        self.add(InstallItem::new(InstallSource::Symlink(target, link), dst));
    }

    pub fn finalize(&mut self) {
        // Add parent directories
        let mut all_dirs = HashSet::new();
        for item in &self.items {
            let mut current = item.destination.parent();
            while let Some(parent) = current {
                if parent != Path::new("/") {
                    all_dirs.insert(parent.to_path_buf());
                }
                current = parent.parent();
            }
        }
        self.directories.extend(all_dirs);

        // Sort items for deterministic output
        self.items.sort_by(|a, b| a.destination.cmp(&b.destination));
    }
}

pub struct Installer {
    pub config: Arc<Config>,
    pub plan: InstallPlan,
    pub db: Option<Arc<ModuleDatabase>>,
}

impl Installer {
    pub fn new(config: Config) -> Self {
        Self {
            config: Arc::new(config),
            plan: InstallPlan::new(),
            db: None,
        }
    }

    pub fn with_module_db(mut self, db: ModuleDatabase) -> Self {
        self.db = Some(Arc::new(db));
        self.plan.db = self.db.clone();
        self
    }

    pub fn plan(&self) -> &InstallPlan {
        &self.plan
    }

    pub fn plan_mut(&mut self) -> &mut InstallPlan {
        &mut self.plan
    }

    pub fn install_kernel_modules(&mut self, modules: &[String]) -> Result<()> {
        let db = self.db.as_ref().ok_or_else(|| Error::Module("No module database".to_string()))?;

        for module in modules {
            self.plan.add_module(module, db, Path::new(""))?;
        }
        Ok(())
    }

    pub fn install_firmware(&mut self, firmware: &[String]) -> Result<()> {
        for fw in firmware {
            self.plan.add_firmware(fw, &self.config.firmware_dirs, Path::new(""))?;
        }
        Ok(())
    }

    pub fn install_binaries(&mut self, binaries: &[String]) -> Result<()> {
        for bin in binaries {
            self.plan.add_binary(bin, Path::new("").join("bin").join(bin), &self.config.binary_dirs, false)?;
        }
        Ok(())
    }

    pub fn install_host_files(&mut self, files: &[(PathBuf, PathBuf)]) -> Result<()> {
        for (src, dst) in files {
            self.plan.add_file(src.clone(), dst.clone(), false)?;
        }
        Ok(())
    }

    pub fn execute(&self, root: &Path) -> Result<()> {
        // Create directories first
        for dir in &self.plan.directories {
            let full_path = root.join(dir.strip_prefix("/").unwrap_or(dir));
            fs::create_dir_all(&full_path)?;
        }

        // Install files
        for item in &self.plan.items {
            self.install_item(root, item)?;
        }

        Ok(())
    }

    fn install_item(&self, root: &Path, item: &InstallItem) -> Result<()> {
        let dst = root.join(item.destination.strip_prefix("/").unwrap_or(&item.destination));

        // Ensure parent directory exists
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)?;
        }

        match &item.source {
            InstallSource::Host(src) => {
                self.copy_file(src, &dst, item)?;
            }
            InstallSource::Module(src) => {
                self.copy_file(src, &dst, item)?;
            }
            InstallSource::Firmware(src) => {
                self.copy_file(src, &dst, item)?;
            }
            InstallSource::Binary(src) => {
                self.copy_file(src, &dst, item)?;
            }
            InstallSource::Generated(name, content) => {
                fs::write(&dst, content)?;
                self.set_permissions(&dst, item)?;
            }
            InstallSource::Symlink(target, _link) => {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::symlink;
                    symlink(target, &dst)?;
                }
                #[cfg(windows)]
                {
                    // On Windows, copy the file instead
                    self.copy_file(target, &dst, item)?;
                }
            }
            InstallSource::Directory(src) => {
                self.copy_dir(src, &dst)?;
            }
        }

        Ok(())
    }

    fn copy_file(&self, src: &Path, dst: &Path, item: &InstallItem) -> Result<()> {
        if item.follow_symlinks {
            fs::copy(src, dst)?;
        } else {
            let metadata = fs::symlink_metadata(src)?;
            if metadata.file_type().is_symlink() {
                let target = fs::read_link(src)?;
                #[cfg(unix)]
                {
                    use std::os::unix::fs::symlink;
                    symlink(target, dst)?;
                }
                #[cfg(windows)]
                {
                    fs::copy(src, dst)?;
                }
            } else {
                fs::copy(src, dst)?;
            }
        }

        self.set_permissions(dst, item)?;

        // Strip binary if requested
        if item.strip && self.is_elf(dst)? {
            self.strip_binary(dst)?;
        }

        Ok(())
    }

    fn copy_dir(&self, src: &Path, dst: &Path) -> Result<()> {
        fs::create_dir_all(dst)?;
        for entry in fs::read_dir(src)? {
            let entry = entry?;
            let src_path = entry.path();
            let dst_path = dst.join(entry.file_name());
            if src_path.is_dir() {
                self.copy_dir(&src_path, &dst_path)?;
            } else {
                fs::copy(&src_path, &dst_path)?;
            }
        }
        Ok(())
    }

    fn set_permissions(&self, path: &Path, item: &InstallItem) -> Result<()> {
        if let Some(mode) = item.mode {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mut perms = fs::metadata(path)?.permissions();
                perms.set_mode(mode);
                fs::set_permissions(path, perms)?;
            }
        }
        Ok(())
    }

    fn is_elf(&self, path: &Path) -> Result<bool> {
        let mut file = fs::File::open(path)?;
        let mut magic = [0u8; 4];
        file.read_exact(&mut magic)?;
        Ok(magic == [0x7f, b'E', b'L', b'F'])
    }

    fn strip_binary(&self, path: &Path) -> Result<()> {
        let status = std::process::Command::new("strip")
            .arg(path)
            .status()?;
        if !status.success() {
            tracing::warn!("strip failed for {}", path.display());
        }
        Ok(())
    }
}