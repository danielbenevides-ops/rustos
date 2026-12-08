//! Kernel version detection and module directory handling

use std::{
    fs,
    path::{Path, PathBuf},
};
use walkdir::WalkDir;

use crate::{Error, Result};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct KernelVersion {
    pub version: String,
    pub release: String,
    pub version_full: String,
}

impl KernelVersion {
    pub fn new(version: String) -> Self {
        let parts: Vec<&str> = version.split('-').collect();
        let release = parts.get(1).unwrap_or(&"").to_string();
        Self {
            version: parts[0].to_string(),
            release,
            version_full: version,
        }
    }

    pub fn current() -> Result<Self> {
        // Try to get from uname
        let output = std::process::Command::new("uname")
            .arg("-r")
            .output()
            .map_err(|e| Error::KernelVersion(format!("Failed to run uname: {}", e)))?;

        let version = String::from_utf8(output.stdout)?.trim().to_string();
        Ok(Self::new(version))
    }

    pub fn from_path(path: &Path) -> Result<Self> {
        // Extract kernel version from path like /lib/modules/5.15.0/
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| Error::KernelVersion("Invalid module directory path".to_string()))?;
        Ok(Self::new(file_name.to_string()))
    }

    pub fn module_dir(&self, base: &Path) -> PathBuf {
        base.join(&self.version_full)
    }

    pub fn source_dir(&self, base: &Path) -> PathBuf {
        base.join(format!("build-{}", self.version_full))
    }
}

impl fmt::Display for KernelVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.version_full)
    }
}

#[derive(Debug, Clone)]
pub struct KernelInfo {
    pub version: KernelVersion,
    pub module_dir: PathBuf,
    pub source_dir: Option<PathBuf>,
    pub build_dir: Option<PathBuf>,
    pub config: Option<PathBuf>,
    pub system_map: Option<PathBuf>,
    pub vmlinuz: Option<PathBuf>,
    pub initrd: Option<PathBuf>,
}

impl KernelInfo {
    pub fn new(version: KernelVersion, module_dir: PathBuf) -> Self {
        Self {
            version,
            module_dir,
            source_dir: None,
            build_dir: None,
            config: None,
            system_map: None,
            vmlinuz: None,
            initrd: None,
        }
    }

    pub fn detect(kernel_dir: Option<&Path>) -> Result<Self> {
        let version = KernelVersion::current().unwrap_or_else(|_| {
            // Fallback: try to detect from kernel_dir path
            if let Some(kd) = kernel_dir {
                if let Ok(v) = KernelVersion::from_path(kd) {
                    return v;
                }
            }
            // Last resort: use a default
            KernelVersion::new("6.12.11_1".to_string())
        });
        
        // If kernel_dir is provided and it exists as a directory, check if it's already the module dir
        let module_dir = if let Some(kd) = kernel_dir {
            if kd.exists() && kd.is_dir() {
                // Check if this looks like a module directory (has modules.dep or similar)
                if kd.join("modules.dep").exists() || kd.join("modules.builtin").exists() {
                    kd.to_path_buf()
                } else {
                    // It's a base directory like /lib/modules, append version
                    version.module_dir(kd)
                }
            } else {
                version.module_dir(kd)
            }
        } else {
            version.module_dir(Path::new("/lib/modules"))
        };

        if !module_dir.exists() {
            return Err(Error::KernelVersion(format!(
                "Module directory not found: {}",
                module_dir.display()
            )));
        }

        let mut info = Self::new(version.clone(), module_dir.clone());

        // Look for source/build directories
        let source_dir = module_dir.join("build");
        if source_dir.exists() {
            info.source_dir = Some(source_dir);
        }

        let build_dir = module_dir.join("source");
        if build_dir.exists() {
            info.build_dir = Some(build_dir);
        }

        // Look for kernel config
        let config_paths = [
            module_dir.join("config"),
            module_dir.join("config.gz"),
            Path::new("/boot").join(format!("config-{}", version.version_full)).to_path_buf(),
            Path::new("/proc/config.gz").to_path_buf(),
        ];
        for p in &config_paths {
            if p.exists() {
                info.config = Some(p.clone());
                break;
            }
        }

        // Look for System.map
        let system_map_paths = [
            module_dir.join("System.map"),
            Path::new("/boot").join(format!("System.map-{}", version.version_full)).to_path_buf(),
        ];
        for p in &system_map_paths {
            if p.exists() {
                info.system_map = Some(p.clone());
                break;
            }
        }

        // Look for vmlinuz
        let vmlinuz_paths = [
            Path::new("/boot").join(format!("vmlinuz-{}", version.version_full)).to_path_buf(),
            Path::new("/boot").join(format!("kernel-{}", version.version_full)).to_path_buf(),
            module_dir.join("vmlinuz"),
        ];
        for p in &vmlinuz_paths {
            if p.exists() {
                info.vmlinuz = Some(p.clone());
                break;
            }
        }

        Ok(info)
    }

    pub fn list_available_kernels(module_base: &Path) -> Result<Vec<KernelVersion>> {
        let mut kernels = Vec::new();
        for entry in fs::read_dir(module_base)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_dir() {
                if let Ok(version) = KernelVersion::from_path(&path) {
                    kernels.push(version);
                }
            }
        }
        kernels.sort_by(|a, b| b.version_full.cmp(&a.version_full));
        Ok(kernels)
    }
}

use std::fmt;