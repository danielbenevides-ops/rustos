//! Single binary installer, no root required.

pub mod installer;
pub mod config;
pub mod hooks;
pub mod progress;
pub mod transaction;
pub mod uninstall;

pub use installer::{Installer, InstallConfig, InstallResult, UninstallResult};
pub use config::{InstallerConfig, PackageSource, RepositoryConfig};
pub use hooks::{InstallHook, HookStage, HookContext};
pub use progress::{ProgressReporter, ConsoleProgressReporter, ProgressStage};
pub use transaction::{Transaction, TransactionManager, TransactionState};
pub use uninstall::{Uninstaller, UninstallConfig};

use portable_core::{Error, Result, Package, PackageMetadata, PackageFormat, Architecture};

/// Main installer entry point
pub struct PortableInstaller {
    config: InstallerConfig,
}

impl PortableInstaller {
    pub fn new(config: InstallerConfig) -> Self {
        Self { config }
    }

    /// Install a package from file
    pub async fn install_file(&self, package_path: &std::path::Path) -> Result<InstallResult> {
        let installer = crate::installer::Installer::new(self.config.install_config.clone());
        let package = self.load_package(package_path).await?;
        installer.install(&package).await
    }

    /// Install a package from repository
    pub async fn install_from_repo(&self, name: &str, version: Option<&str>) -> Result<InstallResult> {
        let repo_manager = portable_repo::RepositoryManager::new(self.config.repo_config_path.clone());
        repo_manager.load_config().await?;
        
        let package_ref = if let Some(ver) = version {
            repo_manager.find_package(name).into_iter()
                .find(|(_, p)| p.version == ver)
                .map(|(_, p)| p.clone())
        } else {
            repo_manager.get_best_package(name).map(|(_, p)| p.clone())
        };

        let package_ref = package_ref.ok_or_else(|| Error::NotFound(format!("Package not found: {}", name)))?;
        
        // Download package
        let package_data = self.download_package(&package_ref.url).await?;
        
        // Load package
        let package = self.load_package_data(&package_data, &package_ref).await?;
        
        // Install
        let installer = crate::installer::Installer::new(self.config.install_config.clone());
        installer.install(&package).await
    }

    /// Uninstall a package
    pub async fn uninstall(&self, name: &str) -> Result<UninstallResult> {
        let installer = crate::installer::Installer::new(self.config.install_config.clone());
        installer.uninstall(name).await
    }

    /// Update a package
    pub async fn update(&self, name: &str) -> Result<InstallResult> {
        // Find installed package
        // Check for updates in repositories
        // Download and install update
        todo!("Implement update")
    }

    /// List installed packages
    pub async fn list_installed(&self) -> Result<Vec<InstalledPackageInfo>> {
        todo!("Implement list_installed")
    }

    /// Verify package
    pub async fn verify(&self, package_path: &std::path::Path) -> Result<bool> {
        let package = self.load_package(package_path).await?;
        package.verify()
    }

    async fn load_package(&self, path: &std::path::Path) -> Result<Package> {
        let format = self.detect_format(path)?;
        match format {
            PackageFormat::AppImage => portable_appimage::AppImageFormat::load(&path.to_path_buf()).await,
            PackageFormat::Flatpak => portable_flatpak::FlatpakFormat::load(&path.to_path_buf()).await,
            PackageFormat::Snap => portable_snap::SnapFormat::load(&path.to_path_buf()).await,
            PackageFormat::Xbps => portable_xbps::XbpsFormat::load(&path.to_path_buf()).await,
            PackageFormat::Portable => self.load_portable_package(path).await,
        }
    }

    async fn load_package_data(&self, data: &[u8], package_ref: &portable_core::PackageRef) -> Result<Package> {
        let format = package_ref.format;
        match format {
            PackageFormat::AppImage => portable_appimage::AppImageFormat::load(&std::path::PathBuf::from("")).await, // Would need temp file
            PackageFormat::Flatpak => portable_flatpak::FlatpakFormat::load(&std::path::PathBuf::from("")).await,
            PackageFormat::Snap => portable_snap::SnapFormat::load(&std::path::PathBuf::from("")).await,
            PackageFormat::Xbps => portable_xbps::XbpsFormat::load(&std::path::PathBuf::from("")).await,
            PackageFormat::Portable => {
                // Portable format is self-describing
                let metadata = package_ref.to_metadata();
                let manifest = portable_core::Manifest::new();
                Ok(Package::new(metadata, manifest, data.to_vec()))
            }
        }
    }

    fn detect_format(&self, path: &std::path::Path) -> Result<PackageFormat> {
        if portable_appimage::AppImageFormat::is_appimage(&path.to_path_buf()) {
            Ok(PackageFormat::AppImage)
        } else if portable_flatpak::FlatpakFormat::is_flatpak(&path.to_path_buf()) {
            Ok(PackageFormat::Flatpak)
        } else if portable_snap::SnapFormat::is_snap(&path.to_path_buf()) {
            Ok(PackageFormat::Snap)
        } else if path.extension().and_then(|s| s.to_str()) == Some("xbps") {
            Ok(PackageFormat::Xbps)
        } else if path.extension().and_then(|s| s.to_str()) == Some("portable") {
            Ok(PackageFormat::Portable)
        } else {
            Err(Error::InvalidFormat("Unknown package format".into()))
        }
    }

    async fn download_package(&self, url: &str) -> Result<Vec<u8>> {
        let response = reqwest::get(url).await
            .map_err(|e| Error::Network(format!("Failed to download package: {}", e)))?;
        
        if !response.status().is_success() {
            return Err(Error::Network(format!("Download failed: {}", response.status())));
        }

        response.bytes().await
            .map_err(|e| Error::Network(format!("Failed to read package: {}", e)))
            .map(|b| b.to_vec())
    }

    async fn load_portable_package(&self, path: &std::path::Path) -> Result<Package> {
        let data = tokio::fs::read(path).await?;
        let portable = portable_delta::DeltaFormat::load_portable_package(&path.to_path_buf()).await?;
        Ok(portable)
    }
}

/// Installed package info
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct InstalledPackageInfo {
    pub name: String,
    pub version: String,
    pub architecture: Architecture,
    pub format: PackageFormat,
    pub install_path: std::path::PathBuf,
    pub install_time: chrono::DateTime<chrono::Utc>,
    pub size: u64,
}

/// Package source for installation
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub enum PackageSource {
    File(std::path::PathBuf),
    Repository { name: String, version: Option<String> },
    Url(String),
}

/// Create default installer
pub fn create_installer() -> Result<PortableInstaller> {
    let config = InstallerConfig::default();
    Ok(PortableInstaller::new(config))
}

/// Create installer with custom config
pub fn create_installer_with_config(config: InstallerConfig) -> PortableInstaller {
    PortableInstaller::new(config)
}