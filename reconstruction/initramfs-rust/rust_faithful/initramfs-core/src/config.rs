//! Configuration parsing for initramfs generator

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};
use serde::{Deserialize, Serialize};

use crate::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CompressionAlgorithm {
    Gzip,
    Xz,
    Zstd,
    Lz4,
    Lzo,
    Lzma,
    Bzip2,
    Cat, // no compression
}

impl Default for CompressionAlgorithm {
    fn default() -> Self {
        CompressionAlgorithm::Gzip
    }
}

impl CompressionAlgorithm {
    pub fn extension(&self) -> &'static str {
        match self {
            CompressionAlgorithm::Gzip => "gz",
            CompressionAlgorithm::Xz => "xz",
            CompressionAlgorithm::Zstd => "zst",
            CompressionAlgorithm::Lz4 => "lz4",
            CompressionAlgorithm::Lzo => "lzo",
            CompressionAlgorithm::Lzma => "lzma",
            CompressionAlgorithm::Bzip2 => "bz2",
            CompressionAlgorithm::Cat => "cpio",
        }
    }

    pub fn from_str(s: &str) -> Result<Self> {
        match s.to_lowercase().as_str() {
            "gzip" | "gz" => Ok(CompressionAlgorithm::Gzip),
            "xz" => Ok(CompressionAlgorithm::Xz),
            "zstd" | "zst" => Ok(CompressionAlgorithm::Zstd),
            "lz4" => Ok(CompressionAlgorithm::Lz4),
            "lzo" => Ok(CompressionAlgorithm::Lzo),
            "lzma" => Ok(CompressionAlgorithm::Lzma),
            "bzip2" | "bz2" => Ok(CompressionAlgorithm::Bzip2),
            "cat" | "none" => Ok(CompressionAlgorithm::Cat),
            _ => Err(Error::Config(format!("Unknown compression algorithm: {}", s))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HostOnlyMode {
    HostOnly,
    NoHostOnly,
    Auto,
}

impl Default for HostOnlyMode {
    fn default() -> Self {
        HostOnlyMode::Auto
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub compression: CompressionAlgorithm,

    #[serde(default)]
    pub host_only: HostOnlyMode,

    #[serde(default)]
    pub kernel_cmdline: Option<String>,

    #[serde(default)]
    pub add_drivers: Vec<String>,

    #[serde(default)]
    pub force_drivers: Vec<String>,

    #[serde(default)]
    pub omit_drivers: Vec<String>,

    #[serde(default)]
    pub add_modules: Vec<String>,

    #[serde(default)]
    pub force_modules: Vec<String>,

    #[serde(default)]
    pub omit_modules: Vec<String>,

    #[serde(default)]
    pub install_items: Vec<String>,

    #[serde(default)]
    pub install_optional_items: Vec<String>,

    #[serde(default)]
    pub kernel_dir: Option<PathBuf>,

    #[serde(default)]
    pub module_dirs: Vec<PathBuf>,

    #[serde(default)]
    pub firmware_dirs: Vec<PathBuf>,

    #[serde(default)]
    pub binary_dirs: Vec<PathBuf>,

    #[serde(default)]
    pub output_dir: Option<PathBuf>,

    #[serde(default)]
    pub temp_dir: Option<PathBuf>,

    #[serde(default)]
    pub early_microcode: bool,

    #[serde(default)]
    pub microcode_early: bool,

    #[serde(default)]
    pub no_early_microcode: bool,

    #[serde(default)]
    pub no_compress: bool,

    #[serde(default)]
    pub compress_level: Option<i32>,

    #[serde(default)]
    pub verbose: bool,

    #[serde(default)]
    pub quiet: bool,

    #[serde(default)]
    pub debug: bool,

    #[serde(default)]
    pub dry_run: bool,

    #[serde(default)]
    pub show_modules: bool,

    #[serde(default)]
    pub list_modules: bool,

    #[serde(default)]
    pub kernel_only: bool,

    #[serde(default)]
    pub no_kernel: bool,

    #[serde(default)]
    pub stdlog: u8,

    #[serde(default)]
    pub syslog: u8,

    #[serde(default)]
    pub kmsg_log: u8,

    #[serde(default)]
    pub logfile: Option<PathBuf>,

    #[serde(default)]
    pub add_conf: Vec<PathBuf>,

    #[serde(default)]
    pub force_add: Vec<String>,

    #[serde(default)]
    pub omit: Vec<String>,

    #[serde(default)]
    pub add: Vec<String>,

    #[serde(default)]
    pub include: Vec<String>,

    #[serde(default)]
    pub exclude: Vec<String>,

    #[serde(default)]
    pub install_kernel: bool,

    #[serde(default)]
    pub no_install_kernel: bool,

    #[serde(default)]
    pub filesystems: Vec<String>,

    #[serde(default)]
    pub no_filesystems: bool,

    #[serde(default)]
    pub drivers: Vec<String>,

    #[serde(default)]
    pub no_drivers: bool,

    #[serde(default)]
    pub prefixes: Vec<String>,

    #[serde(default)]
    pub strip: bool,

    #[serde(default)]
    pub hardlink: bool,

    #[serde(default)]
    pub no_hardlink: bool,

    #[serde(default)]
    pub reproducibility: bool,

    #[serde(default)]
    pub no_reproducibility: bool,

    #[serde(default)]
    pub umask: Option<u32>,

    #[serde(default)]
    pub ro_mnt: Option<String>,

    #[serde(default)]
    pub rw_mnt: Option<String>,

    #[serde(default)]
    pub mount: Vec<String>,

    #[serde(default)]
    pub fstab: Option<PathBuf>,

    #[serde(default)]
    pub cmdline: Option<PathBuf>,

    #[serde(default)]
    pub kernel_cmdline_file: Option<PathBuf>,

    #[serde(flatten)]
    pub extra: HashMap<String, toml::Value>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            compression: CompressionAlgorithm::default(),
            host_only: HostOnlyMode::default(),
            kernel_cmdline: None,
            add_drivers: Vec::new(),
            force_drivers: Vec::new(),
            omit_drivers: Vec::new(),
            add_modules: Vec::new(),
            force_modules: Vec::new(),
            omit_modules: Vec::new(),
            install_items: Vec::new(),
            install_optional_items: Vec::new(),
            kernel_dir: None,
            module_dirs: Vec::new(),
            firmware_dirs: Vec::new(),
            binary_dirs: Vec::new(),
            output_dir: None,
            temp_dir: None,
            early_microcode: true,
            microcode_early: true,
            no_early_microcode: false,
            no_compress: false,
            compress_level: None,
            verbose: false,
            quiet: false,
            debug: false,
            dry_run: false,
            show_modules: false,
            list_modules: false,
            kernel_only: false,
            no_kernel: false,
            stdlog: 0,
            syslog: 0,
            kmsg_log: 0,
            logfile: None,
            add_conf: Vec::new(),
            force_add: Vec::new(),
            omit: Vec::new(),
            add: Vec::new(),
            include: Vec::new(),
            exclude: Vec::new(),
            install_kernel: true,
            no_install_kernel: false,
            filesystems: Vec::new(),
            no_filesystems: false,
            drivers: Vec::new(),
            no_drivers: false,
            prefixes: Vec::new(),
            strip: false,
            hardlink: true,
            no_hardlink: false,
            reproducibility: false,
            no_reproducibility: false,
            umask: None,
            ro_mnt: None,
            rw_mnt: None,
            mount: Vec::new(),
            fstab: None,
            cmdline: None,
            kernel_cmdline_file: None,
            extra: HashMap::new(),
        }
    }
}

impl Config {
    pub fn load_from_file(path: &Path) -> Result<Self> {
        let content = std::fs::read_to_string(path)?;
        let config: Config = toml::from_str(&content)?;
        Ok(config)
    }

    pub fn load_from_files(paths: &[PathBuf]) -> Result<Self> {
        let mut config = Config::default();
        for path in paths {
            if path.exists() {
                let file_config = Self::load_from_file(path)?;
                config.merge(file_config);
            }
        }
        Ok(config)
    }

    pub fn merge(&mut self, other: Config) {
        // For enums, use != Default::default()
        if other.compression != Default::default() {
            self.compression = other.compression;
        }
        if other.host_only != Default::default() {
            self.host_only = other.host_only;
        }
        
        // For Options
        if other.kernel_cmdline.is_some() {
            self.kernel_cmdline = other.kernel_cmdline;
        }
        if other.kernel_dir.is_some() {
            self.kernel_dir = other.kernel_dir;
        }
        if other.output_dir.is_some() {
            self.output_dir = other.output_dir;
        }
        if other.temp_dir.is_some() {
            self.temp_dir = other.temp_dir;
        }
        if other.compress_level.is_some() {
            self.compress_level = other.compress_level;
        }
        if other.logfile.is_some() {
            self.logfile = other.logfile;
        }
        if other.umask.is_some() {
            self.umask = other.umask;
        }
        if other.ro_mnt.is_some() {
            self.ro_mnt = other.ro_mnt;
        }
        if other.rw_mnt.is_some() {
            self.rw_mnt = other.rw_mnt;
        }
        if other.fstab.is_some() {
            self.fstab = other.fstab;
        }
        if other.cmdline.is_some() {
            self.cmdline = other.cmdline;
        }
        if other.kernel_cmdline_file.is_some() {
            self.kernel_cmdline_file = other.kernel_cmdline_file;
        }
        
        // For Vecs - merge if other is not empty
        if !other.add_drivers.is_empty() {
            self.add_drivers = other.add_drivers;
        }
        if !other.force_drivers.is_empty() {
            self.force_drivers = other.force_drivers;
        }
        if !other.omit_drivers.is_empty() {
            self.omit_drivers = other.omit_drivers;
        }
        if !other.add_modules.is_empty() {
            self.add_modules = other.add_modules;
        }
        if !other.force_modules.is_empty() {
            self.force_modules = other.force_modules;
        }
        if !other.omit_modules.is_empty() {
            self.omit_modules = other.omit_modules;
        }
        if !other.install_items.is_empty() {
            self.install_items = other.install_items;
        }
        if !other.install_optional_items.is_empty() {
            self.install_optional_items = other.install_optional_items;
        }
        if !other.module_dirs.is_empty() {
            self.module_dirs = other.module_dirs;
        }
        if !other.firmware_dirs.is_empty() {
            self.firmware_dirs = other.firmware_dirs;
        }
        if !other.binary_dirs.is_empty() {
            self.binary_dirs = other.binary_dirs;
        }
        if !other.add_conf.is_empty() {
            self.add_conf = other.add_conf;
        }
        if !other.force_add.is_empty() {
            self.force_add = other.force_add;
        }
        if !other.omit.is_empty() {
            self.omit = other.omit;
        }
        if !other.add.is_empty() {
            self.add = other.add;
        }
        if !other.include.is_empty() {
            self.include = other.include;
        }
        if !other.exclude.is_empty() {
            self.exclude = other.exclude;
        }
        if !other.filesystems.is_empty() {
            self.filesystems = other.filesystems;
        }
        if !other.drivers.is_empty() {
            self.drivers = other.drivers;
        }
        if !other.prefixes.is_empty() {
            self.prefixes = other.prefixes;
        }
        if !other.mount.is_empty() {
            self.mount = other.mount;
        }
        
        // For bools - use != Default::default()
        if other.early_microcode != Default::default() {
            self.early_microcode = other.early_microcode;
        }
        if other.microcode_early != Default::default() {
            self.microcode_early = other.microcode_early;
        }
        if other.no_early_microcode != Default::default() {
            self.no_early_microcode = other.no_early_microcode;
        }
        if other.no_compress != Default::default() {
            self.no_compress = other.no_compress;
        }
        if other.verbose != Default::default() {
            self.verbose = other.verbose;
        }
        if other.quiet != Default::default() {
            self.quiet = other.quiet;
        }
        if other.debug != Default::default() {
            self.debug = other.debug;
        }
        if other.dry_run != Default::default() {
            self.dry_run = other.dry_run;
        }
        if other.show_modules != Default::default() {
            self.show_modules = other.show_modules;
        }
        if other.list_modules != Default::default() {
            self.list_modules = other.list_modules;
        }
        if other.kernel_only != Default::default() {
            self.kernel_only = other.kernel_only;
        }
        if other.no_kernel != Default::default() {
            self.no_kernel = other.no_kernel;
        }
        if other.install_kernel != Default::default() {
            self.install_kernel = other.install_kernel;
        }
        if other.no_install_kernel != Default::default() {
            self.no_install_kernel = other.no_install_kernel;
        }
        if other.no_filesystems != Default::default() {
            self.no_filesystems = other.no_filesystems;
        }
        if other.no_drivers != Default::default() {
            self.no_drivers = other.no_drivers;
        }
        if other.strip != Default::default() {
            self.strip = other.strip;
        }
        if other.hardlink != Default::default() {
            self.hardlink = other.hardlink;
        }
        if other.no_hardlink != Default::default() {
            self.no_hardlink = other.no_hardlink;
        }
        if other.reproducibility != Default::default() {
            self.reproducibility = other.reproducibility;
        }
        if other.no_reproducibility != Default::default() {
            self.no_reproducibility = other.no_reproducibility;
        }
        
        // For u8 - use != Default::default()
        if other.stdlog != Default::default() {
            self.stdlog = other.stdlog;
        }
        if other.syslog != Default::default() {
            self.syslog = other.syslog;
        }
        if other.kmsg_log != Default::default() {
            self.kmsg_log = other.kmsg_log;
        }
        
        // For extra HashMap - merge
        self.extra.extend(other.extra);
    }
}