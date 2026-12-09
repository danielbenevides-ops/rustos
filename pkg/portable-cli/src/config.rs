//! CLI configuration management.

use std::path::PathBuf;
use portable_core::{PackageFormat, Architecture};
use portable_installer::{InstallerConfig, RepositoryConfig};
use serde::{Deserialize, Serialize};
use anyhow::Result;

/// CLI configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CliConfig {
    pub installer: InstallerConfig,
    pub repositories: Vec<RepositoryConfig>,
    pub defaults: DefaultConfig,
    pub aliases: HashMap<String, String>,
}

impl Default for CliConfig {
    fn default() -> Self {
        Self {
            installer: InstallerConfig::default(),
            repositories: vec![RepositoryConfig::default()],
            defaults: DefaultConfig::default(),
            aliases: HashMap::new(),
        }
    }
}

impl CliConfig {
    /// Load configuration from file
    pub async fn load(path: &PathBuf) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }

        let content = tokio::fs::read_to_string(path).await?;
        let config: Self = serde_json::from_str(&content)?;
        Ok(config)
    }

    /// Save configuration to file
    pub async fn save(&self, path: &PathBuf) -> Result<()> {
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }

        let content = serde_json::to_string_pretty(self)?;
        tokio::fs::write(path, content).await?;
        Ok(())
    }

    /// Get a configuration value
    pub fn get(&self, key: &str) -> Option<String> {
        match key {
            "installer.root" => Some(self.installer.root.display().to_string()),
            "installer.dest" => Some(self.installer.dest.display().to_string()),
            "installer.sandbox" => Some(self.installer.sandbox.to_string()),
            "installer.desktop_integration" => Some(self.installer.desktop_integration.to_string()),
            "installer.verify_signatures" => Some(self.installer.verify_signatures.to_string()),
            "installer.force" => Some(self.installer.force.to_string()),
            "defaults.format" => Some(format!("{:?}", self.defaults.format)),
            "defaults.architecture" => Some(self.defaults.architecture.to_string()),
            _ => None,
        }
    }

    /// Set a configuration value
    pub fn set(&mut self, key: &str, value: &str) -> Result<()> {
        match key {
            "installer.root" => self.installer.root = PathBuf::from(value),
            "installer.dest" => self.installer.dest = PathBuf::from(value),
            "installer.sandbox" => self.installer.sandbox = value.parse()?,
            "installer.desktop_integration" => self.installer.desktop_integration = value.parse()?,
            "installer.verify_signatures" => self.installer.verify_signatures = value.parse()?,
            "installer.force" => self.installer.force = value.parse()?,
            "defaults.format" => self.defaults.format = value.parse()?,
            "defaults.architecture" => self.defaults.architecture = value.parse()?,
            _ => return Err(anyhow::anyhow!("Unknown config key: {}", key)),
        }
        Ok(())
    }

    /// Add an alias
    pub fn add_alias(&mut self, name: String, command: String) {
        self.aliases.insert(name, command);
    }

    /// Get an alias
    pub fn get_alias(&self, name: &str) -> Option<&String> {
        self.aliases.get(name)
    }

    /// Remove an alias
    pub fn remove_alias(&mut self, name: &str) -> bool {
        self.aliases.remove(name).is_some()
    }

    /// List all aliases
    pub fn list_aliases(&self) -> Vec<(&String, &String)> {
        self.aliases.iter().collect()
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

/// Configuration file paths
pub struct ConfigPaths {
    pub user_config: PathBuf,
    pub system_config: PathBuf,
    pub cache_dir: PathBuf,
    pub data_dir: PathBuf,
}

impl ConfigPaths {
    pub fn new() -> Self {
        Self {
            user_config: dirs::config_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join("portable/config.json"),
            system_config: PathBuf::from("/etc/portable/config.json"),
            cache_dir: dirs::cache_dir()
                .unwrap_or_else(|| PathBuf::from("/tmp"))
                .join("portable"),
            data_dir: dirs::data_dir()
                .unwrap_or_else(|| PathBuf::from("/var/lib"))
                .join("portable"),
        }
    }

    /// Get the effective config path (user overrides system)
    pub fn effective_config(&self) -> PathBuf {
        if self.user_config.exists() {
            self.user_config.clone()
        } else if self.system_config.exists() {
            self.system_config.clone()
        } else {
            self.user_config.clone()
        }
    }
}

impl Default for ConfigPaths {
    fn default() -> Self {
        Self::new()
    }
}

/// Configuration validator
pub struct ConfigValidator;

impl ConfigValidator {
    /// Validate installer configuration
    pub fn validate_installer(config: &InstallerConfig) -> Result<()> {
        if !config.root.exists() {
            return Err(anyhow::anyhow!("Installation root does not exist: {}", config.root.display()));
        }

        if !config.root.is_dir() {
            return Err(anyhow::anyhow!("Installation root is not a directory: {}", config.root.display()));
        }

        Ok(())
    }

    /// Validate repository configuration
    pub fn validate_repo(config: &RepositoryConfig) -> Result<()> {
        if config.name.is_empty() {
            return Err(anyhow::anyhow!("Repository name cannot be empty"));
        }

        if config.url.is_empty() {
            return Err(anyhow::anyhow!("Repository URL cannot be empty"));
        }

        // Validate URL format
        if !config.url.starts_with("http://") && !config.url.starts_with("https://") && !config.url.starts_with("file://") {
            return Err(anyhow::anyhow!("Repository URL must start with http://, https://, or file://"));
        }

        Ok(())
    }

    /// Validate default configuration
    pub fn validate_defaults(config: &DefaultConfig) -> Result<()> {
        // Validate compression
        let valid_compressions = ["zstd", "gzip", "lz4", "xz", "bzip2", "none"];
        if !valid_compressions.contains(&config.compression.as_str()) {
            return Err(anyhow::anyhow!("Invalid compression: {}. Valid options: {}", config.compression, valid_compressions.join(", ")));
        }

        if config.compression_level > 22 {
            return Err(anyhow::anyhow!("Compression level too high (max 22)"));
        }

        Ok(())
    }

    /// Validate full configuration
    pub fn validate(config: &CliConfig) -> Result<()> {
        Self::validate_installer(&config.installer)?;
        for repo in &config.repositories {
            Self::validate_repo(repo)?;
        }
        Self::validate_defaults(&config.defaults)?;
        Ok(())
    }
}

use std::collections::HashMap;