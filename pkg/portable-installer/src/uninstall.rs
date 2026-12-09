//! Package uninstaller.

use std::collections::HashMap;
use std::path::PathBuf;
use portable_core::{Error, Result, Package, PackageMetadata, Manifest, ManifestEntry, FileMode};
use portable_core::installer::{UninstallResult as CoreUninstallResult};
use tokio::fs;
use crate::{InstallHook, HookStage, UninstallConfig, UninstallResult};

/// Uninstaller
pub struct Uninstaller {
    config: UninstallConfig,
    package_db: PackageDatabase,
}

impl Uninstaller {
    pub fn new(config: UninstallConfig) -> Self {
        let package_db = PackageDatabase::new(config.root.clone());
        Self { config, package_db }
    }

    /// Uninstall a package
    pub async fn uninstall(&self, package_name: &str) -> Result<UninstallResult> {
        // Find installed package
        let packages = self.package_db.find(package_name).await?;
        
        if packages.is_empty() {
            return Err(Error::NotFound(format!("Package not installed: {}", package_name)));
        }

        // Use the latest version
        let package_info = packages.last().unwrap();
        
        // Run pre-remove hooks
        self.run_hooks(HookStage::PreRemove, package_name).await?;
        
        // Remove files
        self.remove_files(&package_info).await?;
        
        // Remove sandbox profile
        self.remove_sandbox_profile(package_name).await?;
        
        // Remove desktop integration
        self.remove_desktop_integration(package_name).await?;
        
        // Run post-remove hooks
        self.run_hooks(HookStage::PostRemove, package_name).await?;
        
        // Remove from database
        self.package_db.remove(package_name, &package_info.version).await?;
        
        Ok(UninstallResult {
            package_name: package_name.to_string(),
            success: true,
            message: "Uninstallation successful".into(),
        })
    }

    /// Uninstall specific version
    pub async fn uninstall_version(&self, package_name: &str, version: &str) -> Result<UninstallResult> {
        let package_info = self.package_db.get(package_name, version).await?
            .ok_or_else(|| Error::NotFound(format!("Package not installed: {}-{}", package_name, version)))?;
        
        // Run pre-remove hooks
        self.run_hooks(HookStage::PreRemove, package_name).await?;
        
        // Remove files
        self.remove_files(&package_info).await?;
        
        // Remove sandbox profile
        self.remove_sandbox_profile(package_name).await?;
        
        // Remove desktop integration
        self.remove_desktop_integration(package_name).await?;
        
        // Run post-remove hooks
        self.run_hooks(HookStage::PostRemove, package_name).await?;
        
        // Remove from database
        self.package_db.remove(package_name, version).await?;
        
        Ok(UninstallResult {
            package_name: package_name.to_string(),
            success: true,
            message: "Uninstallation successful".into(),
        })
    }

    /// Remove package files
    async fn remove_files(&self, package_info: &crate::InstalledPackageInfo) -> Result<()> {
        let install_path = &package_info.install_path;
        
        if install_path.exists() {
            // Read manifest to know what files to remove
            let manifest_path = install_path.join("manifest.json");
            if manifest_path.exists() {
                let manifest_json = fs::read_to_string(&manifest_path).await?;
                let manifest: Manifest = serde_json::from_str(&manifest_json)?;
                
                // Remove files in reverse order (files first, then directories)
                for entry in manifest.all_entries().into_iter().rev() {
                    let file_path = install_path.join(entry.path());
                    if file_path.exists() {
                        match entry {
                            ManifestEntry::File(_) | ManifestEntry::Symlink(_) => {
                                fs::remove_file(&file_path).await?;
                            }
                            ManifestEntry::Directory(_) => {
                                fs::remove_dir(&file_path).await?;
                            }
                            _ => {}
                        }
                    }
                }
            } else {
                // No manifest, remove entire directory
                fs::remove_dir_all(install_path).await?;
            }
        }
        
        Ok(())
    }

    /// Remove sandbox profile
    async fn remove_sandbox_profile(&self, package_name: &str) -> Result<()> {
        let sandbox_dir = self.config.root.join("etc/portable/sandbox");
        let profile_path = sandbox_dir.join(format!("{}.toml", package_name));
        
        if profile_path.exists() {
            fs::remove_file(&profile_path).await?;
        }
        
        Ok(())
    }

    /// Remove desktop integration
    async fn remove_desktop_integration(&self, package_name: &str) -> Result<()> {
        // Remove desktop entry
        let desktop_path = if self.config.system {
            dirs::data_dir().ok_or_else(|| Error::DesktopIntegration("No data directory".into()))?
                .join("applications")
                .join(format!("{}.desktop", package_name))
        } else {
            dirs::home_dir().ok_or_else(|| Error::DesktopIntegration("No home directory".into()))?
                .join(".local/share/applications")
                .join(format!("{}.desktop", package_name))
        };
        
        if desktop_path.exists() {
            fs::remove_file(&desktop_path).await?;
        }

        // Remove MIME types
        let mime_base = if self.config.system {
            dirs::data_dir().ok_or_else(|| Error::DesktopIntegration("No data directory".into()))?
        } else {
            dirs::home_dir().ok_or_else(|| Error::DesktopIntegration("No home directory".into()))?.join(".local")
        };
        let mime_path = mime_base.join("share/mime/packages").join(format!("{}.xml", package_name));
        if mime_path.exists() {
            fs::remove_file(&mime_path).await?;
        }

        // Remove icons
        let icon_base = mime_base.join("share/icons/hicolor");
        let app_icon_dir = icon_base.parent().unwrap().join(package_name);
        if app_icon_dir.exists() {
            fs::remove_dir_all(&app_icon_dir).await?;
        }

        // Update databases
        if self.config.auto_update_databases {
            self.update_databases().await?;
        }
        
        Ok(())
    }

    /// Run hooks for stage
    async fn run_hooks(&self, stage: HookStage, package_name: &str) -> Result<()> {
        for hook in &self.config.hooks {
            if hook.stage == stage {
                self.run_hook(hook, package_name).await?;
            }
        }
        Ok(())
    }

    async fn run_hook(&self, hook: &InstallHook, package_name: &str) -> Result<()> {
        let mut cmd = tokio::process::Command::new(&hook.command);
        cmd.args(&hook.args);
        
        if let Some(dir) = &hook.working_dir {
            cmd.current_dir(dir);
        }
        
        for (k, v) in &hook.env {
            cmd.env(k, v);
        }
        
        cmd.env("PORTABLE_PACKAGE_NAME", package_name);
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

    async fn update_databases(&self) -> Result<()> {
        // Update desktop database
        let cmd = "update-desktop-database";
        let dir = if self.config.system {
            dirs::data_dir().ok_or_else(|| Error::DesktopIntegration("No data directory".into()))?.join("applications")
        } else {
            dirs::home_dir().ok_or_else(|| Error::DesktopIntegration("No home directory".into()))?.join(".local/share/applications")
        };
        std::process::Command::new(cmd).arg(&dir).status()
            .map_err(|e| Error::DesktopIntegration(format!("Failed to update desktop database: {}", e)))?;

        // Update MIME database
        let cmd = "update-mime-database";
        let dir = if self.config.system {
            dirs::data_dir().ok_or_else(|| Error::DesktopIntegration("No data directory".into()))?.join("mime")
        } else {
            dirs::home_dir().ok_or_else(|| Error::DesktopIntegration("No home directory".into()))?.join(".local/share/mime")
        };
        std::process::Command::new(cmd).arg(&dir).status()
            .map_err(|e| Error::DesktopIntegration(format!("Failed to update MIME database: {}", e)))?;

        // Update icon cache
        let cmd = "gtk-update-icon-cache";
        let dir = if self.config.system {
            dirs::data_dir().ok_or_else(|| Error::DesktopIntegration("No data directory".into()))?.join("icons/hicolor")
        } else {
            dirs::home_dir().ok_or_else(|| Error::DesktopIntegration("No home directory".into()))?.join(".local/share/icons/hicolor")
        };
        std::process::Command::new(cmd).args(["-f", "-t"]).arg(&dir).status()
            .map_err(|e| Error::DesktopIntegration(format!("Failed to update icon cache: {}", e)))?;

        Ok(())
    }
}

/// Package database for uninstaller
pub struct PackageDatabase {
    root: PathBuf,
}

impl PackageDatabase {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    fn path(&self) -> PathBuf {
        self.root.join("var/lib/portable/installed")
    }

    pub async fn get(&self, name: &str, version: &str) -> Result<Option<crate::InstalledPackageInfo>> {
        let pkg_file = self.path().join(format!("{}-{}.json", name, version));
        
        if pkg_file.exists() {
            let json = fs::read(&pkg_file).await?;
            let info = serde_json::from_slice(&json)?;
            Ok(Some(info))
        } else {
            Ok(None)
        }
    }

    pub async fn remove(&self, name: &str, version: &str) -> Result<bool> {
        let pkg_file = self.path().join(format!("{}-{}.json", name, version));
        
        if pkg_file.exists() {
            fs::remove_file(&pkg_file).await?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub async fn find(&self, name: &str) -> Result<Vec<crate::InstalledPackageInfo>> {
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
                if let Ok(info) = serde_json::from_slice::<crate::InstalledPackageInfo>(&json) {
                    if info.name == name {
                        packages.push(info);
                    }
                }
            }
        }
        
        packages.sort_by(|a, b| a.version.cmp(&b.version));
        Ok(packages)
    }
}

/// Uninstall configuration
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct UninstallConfig {
    pub root: PathBuf,
    pub system: bool,
    pub hooks: Vec<InstallHook>,
    pub auto_update_databases: bool,
    pub remove_config: bool,
    pub remove_data: bool,
}

impl Default for UninstallConfig {
    fn default() -> Self {
        Self {
            root: dirs::home_dir().unwrap_or_else(|| PathBuf::from("/")).join(".local"),
            system: false,
            hooks: Vec::new(),
            auto_update_databases: true,
            remove_config: true,
            remove_data: false,
        }
    }
}