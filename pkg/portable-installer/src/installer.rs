//! Package installer implementation.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use portable_core::{Error, Result, Package, PackageMetadata, Manifest, ManifestEntry, FileMode, SandboxProfile, DesktopIntegration, InstallConfig as CoreInstallConfig, InstallProgress, InstallStage, InstallHook, HookStage, ProgressReporter};
use portable_core::installer::{Installer as CoreInstaller, ConsoleProgressReporter as CoreConsoleProgressReporter};
use tokio::fs;
use crate::{InstallResult, UninstallResult, InstallerConfig};

/// Installer
pub struct Installer {
    config: CoreInstallConfig,
    installer_config: InstallerConfig,
}

impl Installer {
    pub fn new(config: CoreInstallConfig) -> Self {
        Self {
            config,
            installer_config: InstallerConfig::default(),
        }
    }

    pub fn with_installer_config(mut self, config: InstallerConfig) -> Self {
        self.installer_config = config;
        self
    }

    /// Install a package
    pub async fn install(&self, package: &Package) -> Result<InstallResult> {
        let core_installer = CoreInstaller::new(self.config.clone());
        let result = core_installer.install(package).await?;
        
        // Run post-install hooks from installer config
        self.run_post_install_hooks(package).await?;
        
        // Register package in local database
        self.register_package(package).await?;
        
        Ok(InstallResult {
            package_name: package.metadata.name.clone(),
            version: package.metadata.version.to_string(),
            install_path: self.config.root.join(&self.config.dest).join(&package.metadata.name),
            success: true,
            message: "Installation successful".into(),
        })
    }

    /// Uninstall a package
    pub async fn uninstall(&self, package_name: &str) -> Result<UninstallResult> {
        let core_installer = CoreInstaller::new(self.config.clone());
        let result = core_installer.uninstall(package_name).await?;
        
        // Remove from local database
        self.unregister_package(package_name).await?;
        
        Ok(UninstallResult {
            package_name: package_name.to_string(),
            success: true,
            message: "Uninstallation successful".into(),
        })
    }

    /// Upgrade a package
    pub async fn upgrade(&self, old_package: &Package, new_package: &Package) -> Result<InstallResult> {
        let core_installer = CoreInstaller::new(self.config.clone());
        let result = core_installer.upgrade(old_package, new_package).await?;
        
        // Update package in local database
        self.register_package(new_package).await?;
        
        Ok(InstallResult {
            package_name: new_package.metadata.name.clone(),
            version: new_package.metadata.version.to_string(),
            install_path: self.config.root.join(&self.config.dest).join(&new_package.metadata.name),
            success: true,
            message: "Upgrade successful".into(),
        })
    }

    async fn run_post_install_hooks(&self, package: &Package) -> Result<()> {
        for hook in &self.installer_config.post_install_hooks {
            self.run_hook(hook, package).await?;
        }
        Ok(())
    }

    async fn run_hook(&self, hook: &crate::InstallHook, package: &Package) -> Result<()> {
        let mut cmd = tokio::process::Command::new(&hook.command);
        cmd.args(&hook.args);
        
        if let Some(dir) = &hook.working_dir {
            cmd.current_dir(dir);
        }
        
        for (k, v) in &hook.env {
            cmd.env(k, v);
        }
        
        // Set package-specific env vars
        cmd.env("PORTABLE_PACKAGE_NAME", &package.metadata.name);
        cmd.env("PORTABLE_PACKAGE_VERSION", package.metadata.version.to_string());
        cmd.env("PORTABLE_INSTALL_ROOT", &self.config.root);
        
        let output = tokio::time::timeout(
            std::time::Duration::from_secs(hook.timeout),
            cmd.output()
        ).await
        .map_err(|_| Error::Installation(format!("Hook '{}' timed out", hook.name)))?
        .map_err(|e| Error::Installation(format!("Hook '{}' failed to execute: {}", hook.name, e)))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            if hook.abort_on_failure {
                return Err(Error::Installation(format!("Hook '{}' failed: {}", hook.name, stderr)));
            } else {
                eprintln!("Warning: Hook '{}' failed (non-fatal): {}", hook.name, stderr);
            }
        }
        
        Ok(())
    }

    async fn register_package(&self, package: &Package) -> Result<()> {
        let db_path = self.config.root.join("var/lib/portable/installed");
        fs::create_dir_all(&db_path).await?;
        
        let pkg_file = db_path.join(format!("{}-{}.json", package.metadata.name, package.metadata.version));
        let info = InstalledPackageInfo {
            name: package.metadata.name.clone(),
            version: package.metadata.version.to_string(),
            architecture: package.metadata.architecture,
            format: package.metadata.format,
            install_path: self.config.root.join(&self.config.dest).join(&package.metadata.name),
            install_time: chrono::Utc::now(),
            size: package.size(),
        };
        
        let json = serde_json::to_vec_pretty(&info)?;
        fs::write(&pkg_file, json).await?;
        
        Ok(())
    }

    async fn unregister_package(&self, package_name: &str) -> Result<()> {
        let db_path = self.config.root.join("var/lib/portable/installed");
        
        if db_path.exists() {
            let mut entries = fs::read_dir(&db_path).await?;
            while let Some(entry) = entries.next_entry().await? {
                let path = entry.path();
                if path.file_name()
                    .and_then(|s| s.to_str())
                    .map(|s| s.starts_with(&format!("{}-", package_name)))
                    .unwrap_or(false) {
                    fs::remove_file(path).await?;
                }
            }
        }
        
        Ok(())
    }
}

/// Installed package info for database
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct InstalledPackageInfo {
    pub name: String,
    pub version: String,
    pub architecture: portable_core::Architecture,
    pub format: portable_core::PackageFormat,
    pub install_path: PathBuf,
    pub install_time: chrono::DateTime<chrono::Utc>,
    pub size: u64,
}

/// Package database
pub struct PackageDatabase {
    root: PathBuf,
}

impl PackageDatabase {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn path(&self) -> PathBuf {
        self.root.join("var/lib/portable/installed")
    }

    pub async fn add(&self, info: InstalledPackageInfo) -> Result<()> {
        let db_path = self.path();
        fs::create_dir_all(&db_path).await?;
        
        let pkg_file = db_path.join(format!("{}-{}.json", info.name, info.version));
        let json = serde_json::to_vec_pretty(&info)?;
        fs::write(&pkg_file, json).await?;
        
        Ok(())
    }

    pub async fn remove(&self, name: &str, version: &str) -> Result<bool> {
        let db_path = self.path();
        let pkg_file = db_path.join(format!("{}-{}.json", name, version));
        
        if pkg_file.exists() {
            fs::remove_file(&pkg_file).await?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub async fn get(&self, name: &str, version: &str) -> Result<Option<InstalledPackageInfo>> {
        let db_path = self.path();
        let pkg_file = db_path.join(format!("{}-{}.json", name, version));
        
        if pkg_file.exists() {
            let json = fs::read(&pkg_file).await?;
            let info = serde_json::from_slice(&json)?;
            Ok(Some(info))
        } else {
            Ok(None)
        }
    }

    pub async fn list(&self) -> Result<Vec<InstalledPackageInfo>> {
        let db_path = self.path();
        if !db_path.exists() {
            return Ok(Vec::new());
        }

        let mut packages = Vec::new();
        let mut entries = fs::read_dir(&db_path).await?;
        
        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("json") {
                let json = fs::read(&path).await?;
                if let Ok(info) = serde_json::from_slice::<InstalledPackageInfo>(&json) {
                    packages.push(info);
                }
            }
        }
        
        packages.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(packages)
    }

    pub async fn find(&self, name: &str) -> Result<Vec<InstalledPackageInfo>> {
        let all = self.list().await?;
        Ok(all.into_iter().filter(|p| p.name == name).collect())
    }
}