//! Installer configuration.

use std::path::PathBuf;
use portable_core::{PackageFormat, Architecture};
use serde::{Deserialize, Serialize};

/// Installer configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallerConfig {
    /// Installation root directory
    pub root: PathBuf,
    /// Package destination subdirectory
    pub dest: PathBuf,
    /// Enable sandboxing
    pub sandbox: bool,
    /// Sandbox profile to use
    pub sandbox_profile: Option<String>,
    /// Enable desktop integration
    pub desktop_integration: bool,
    /// Verify signatures
    pub verify_signatures: bool,
    /// Check dependencies
    pub check_dependencies: bool,
    /// Backup modified files
    pub backup: bool,
    /// Force overwrite
    pub force: bool,
    /// Dry run
    pub dry_run: bool,
    /// Post-install hooks
    pub post_install_hooks: Vec<InstallHook>,
    /// Pre-install hooks
    pub pre_install_hooks: Vec<InstallHook>,
    /// Repository configuration path
    pub repo_config_path: PathBuf,
    /// Cache directory
    pub cache_dir: PathBuf,
    /// Download directory
    pub download_dir: PathBuf,
    /// Parallel downloads
    pub parallel_downloads: usize,
    /// Network timeout
    pub network_timeout: u64,
}

impl Default for InstallerConfig {
    fn default() -> Self {
        Self {
            root: dirs::home_dir().unwrap_or_else(|| PathBuf::from("/")).join(".local"),
            dest: PathBuf::from("opt"),
            sandbox: true,
            sandbox_profile: None,
            desktop_integration: true,
            verify_signatures: true,
            check_dependencies: true,
            backup: true,
            force: false,
            dry_run: false,
            post_install_hooks: Vec::new(),
            pre_install_hooks: Vec::new(),
            repo_config_path: dirs::home_dir().unwrap_or_else(|| PathBuf::from("/")).join(".config/portable/repositories.json"),
            cache_dir: dirs::cache_dir().unwrap_or_else(|| PathBuf::from("/tmp")).join("portable"),
            download_dir: dirs::cache_dir().unwrap_or_else(|| PathBuf::from("/tmp")).join("portable/downloads"),
            parallel_downloads: 4,
            network_timeout: 300,
        }
    }
}

impl InstallerConfig {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            ..Default::default()
        }
    }

    pub fn with_dest(mut self, dest: PathBuf) -> Self {
        self.dest = dest;
        self
    }

    pub fn with_sandbox(mut self, enabled: bool) -> Self {
        self.sandbox = enabled;
        self
    }

    pub fn with_desktop_integration(mut self, enabled: bool) -> Self {
        self.desktop_integration = enabled;
        self
    }

    pub fn with_verify_signatures(mut self, enabled: bool) -> Self {
        self.verify_signatures = enabled;
        self
    }

    pub fn with_force(mut self, force: bool) -> Self {
        self.force = force;
        self
    }

    pub fn with_dry_run(mut self, dry_run: bool) -> Self {
        self.dry_run = dry_run;
        self
    }

    pub fn add_post_install_hook(mut self, hook: InstallHook) -> Self {
        self.post_install_hooks.push(hook);
        self
    }

    pub fn add_pre_install_hook(mut self, hook: InstallHook) -> Self {
        self.pre_install_hooks.push(hook);
        self
    }

    pub fn to_core_config(&self) -> portable_core::InstallConfig {
        portable_core::InstallConfig {
            root: self.root.clone(),
            dest: self.dest.clone(),
            sandbox: self.sandbox,
            sandbox_profile: self.sandbox_profile.clone(),
            desktop_integration: self.desktop_integration,
            verify_signatures: self.verify_signatures,
            check_dependencies: self.check_dependencies,
            backup: self.backup,
            hooks: self.pre_install_hooks.iter().chain(self.post_install_hooks.iter()).cloned().collect(),
            progress: None,
            force: self.force,
            dry_run: self.dry_run,
        }
    }
}

/// Package source for installation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PackageSource {
    /// Local file
    File(PathBuf),
    /// Repository package
    Repository {
        name: String,
        version: Option<String>,
    },
    /// Direct URL
    Url(String),
}

/// Repository configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepositoryConfig {
    pub name: String,
    pub url: String,
    pub channel: String,
    pub priority: i32,
    pub enabled: bool,
    pub public_keys: Vec<String>,
}

impl Default for RepositoryConfig {
    fn default() -> Self {
        Self {
            name: "default".to_string(),
            url: "https://packages.portable.example.com".to_string(),
            channel: "stable".to_string(),
            priority: 0,
            enabled: true,
            public_keys: Vec::new(),
        }
    }
}

/// Global installer configuration file
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalConfig {
    pub installer: InstallerConfig,
    pub repositories: Vec<RepositoryConfig>,
    pub defaults: DefaultConfig,
}

impl Default for GlobalConfig {
    fn default() -> Self {
        Self {
            installer: InstallerConfig::default(),
            repositories: vec![RepositoryConfig::default()],
            defaults: DefaultConfig::default(),
        }
    }
}

/// Default configuration for new packages
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DefaultConfig {
    pub format: PackageFormat,
    pub architecture: Architecture,
    pub compression: String,
    pub compression_level: u32,
    pub sign: bool,
    pub sandbox_profile: Option<String>,
}

impl Default for DefaultConfig {
    fn default() -> Self {
        Self {
            format: PackageFormat::Portable,
            architecture: Architecture::host(),
            compression: "zstd".to_string(),
            compression_level: 3,
            sign: false,
            sandbox_profile: Some("standard".to_string()),
        }
    }
}

/// Load global configuration
pub fn load_global_config(path: &PathBuf) -> Result<GlobalConfig> {
    if !path.exists() {
        return Ok(GlobalConfig::default());
    }

    let content = std::fs::read_to_string(path)?;
    serde_json::from_str(&content)
        .map_err(|e| Error::Serialization(e.into()))
}

/// Save global configuration
pub fn save_global_config(config: &GlobalConfig, path: &PathBuf) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let content = serde_json::to_string_pretty(config)?;
    std::fs::write(path, content)?;
    Ok(())
}

use portable_core::{Error, Result};