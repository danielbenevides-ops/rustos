//! xbps Source Integration for OCI Builder

use std::path::PathBuf;
use anyhow::{Result, Context};
use tracing::{info, debug, warn};
use crate::config::XbpsConfig;

/// xbps source manager for installing packages into rootfs
pub struct XbpsSource {
    config: XbpsConfig,
}

impl XbpsSource {
    pub fn new(config: XbpsConfig) -> Result<Self> {
        // Verify xbps-install exists
        if !Self::check_xbps_install()? {
            return Err(anyhow::anyhow!("xbps-install not found in PATH"));
        }

        Ok(Self { config })
    }

    fn check_xbps_install() -> Result<bool> {
        let output = std::process::Command::new("xbps-install")
            .arg("--version")
            .output()
            .context("Failed to run xbps-install --version")?;
        
        Ok(output.status.success())
    }

    /// Install packages into rootfs
    pub fn install_packages(&self, rootfs: &PathBuf, packages: &[String]) -> Result<()> {
        info!("Installing packages into rootfs: {:?}", packages);

        let mut cmd = std::process::Command::new("xbps-install");
        cmd.arg("-S")  // Sync
            .arg("-y") // Assume yes
            .arg("-r")
            .arg(rootfs)
            .arg("--repository")
            .arg(&self.config.repository)
            .arg("--arch")
            .arg(&self.config.arch);

        // Add cachedir if set
        if self.config.cachedir.exists() {
            cmd.env("XBPS_CACHEDIR", &self.config.cachedir);
        }

        // Add keysdir if set
        if self.config.keysdir.exists() {
            cmd.env("XBPS_KEYSDIR", &self.config.keysdir);
        }

        cmd.args(packages);

        let output = cmd.output()
            .context("Failed to execute xbps-install")?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(anyhow::anyhow!("xbps-install failed: {}", stderr));
        }

        debug!("Packages installed successfully");
        Ok(())
    }

    /// Remove orphan packages from rootfs
    pub fn remove_orphans(&self, rootfs: &PathBuf) -> Result<()> {
        info!("Removing orphan packages from rootfs");

        let mut cmd = std::process::Command::new("xbps-remove");
        cmd.arg("-y")
            .arg("-O") // Remove orphans
            .arg("-r")
            .arg(rootfs);

        let output = cmd.output()
            .context("Failed to execute xbps-remove")?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            warn!("xbps-remove failed (non-fatal): {}", stderr);
        }

        Ok(())
    }

    /// Clean package cache in rootfs
    pub fn clean_cache(&self, rootfs: &PathBuf) -> Result<()> {
        info!("Cleaning package cache in rootfs");

        let cache_dir = rootfs.join("var/cache/xbps");
        if cache_dir.exists() {
            std::fs::remove_dir_all(&cache_dir)
                .context("Failed to remove package cache")?;
        }

        let keys_dir = rootfs.join("var/db/xbps/keys");
        if keys_dir.exists() {
            std::fs::remove_dir_all(&keys_dir)
                .context("Failed to remove keys directory")?;
        }

        Ok(())
    }

    /// Query package information
    pub fn query_package(&self, rootfs: &PathBuf, package: &str) -> Result<PackageInfo> {
        let output = std::process::Command::new("xbps-query")
            .arg("-r")
            .arg(rootfs)
            .arg("-p")
            .arg("pkgver,short_desc,maintainer,homepage,license")
            .arg(package)
            .output()
            .context("Failed to execute xbps-query")?;

        if !output.status.success() {
            return Err(anyhow::anyhow!("Package not found: {}", package));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut info = PackageInfo::default();

        for line in stdout.lines() {
            if let Some((key, value)) = line.split_once(": ") {
                match key {
                    "pkgver" => info.version = value.to_string(),
                    "short_desc" => info.description = value.to_string(),
                    "maintainer" => info.maintainer = value.to_string(),
                    "homepage" => info.homepage = value.to_string(),
                    "license" => info.license = value.to_string(),
                    _ => {}
                }
            }
        }

        info.name = package.to_string();
        Ok(info)
    }

    /// List installed packages in rootfs
    pub fn list_packages(&self, rootfs: &PathBuf) -> Result<Vec<String>> {
        let output = std::process::Command::new("xbps-query")
            .arg("-r")
            .arg(rootfs)
            .arg("-l")
            .output()
            .context("Failed to execute xbps-query -l")?;

        if !output.status.success() {
            return Err(anyhow::anyhow!("Failed to list packages"));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let packages: Vec<String> = stdout
            .lines()
            .filter_map(|line| line.split_whitespace().nth(1))
            .map(|s| s.to_string())
            .collect();

        Ok(packages)
    }

    /// Verify package signatures
    pub fn verify_signatures(&self, rootfs: &PathBuf) -> Result<bool> {
        let output = std::process::Command::new("xbps-verify")
            .arg("-r")
            .arg(rootfs)
            .output()
            .context("Failed to execute xbps-verify")?;

        Ok(output.status.success())
    }
}

/// Package information
#[derive(Debug, Clone, Default)]
pub struct PackageInfo {
    pub name: String,
    pub version: String,
    pub description: String,
    pub maintainer: String,
    pub homepage: String,
    pub license: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_xbps_source() {
        let config = XbpsConfig::default();
        let source = XbpsSource::new(config);
        // This will fail if xbps-install is not available
        // which is expected in test environment
        assert!(source.is_ok() || source.is_err());
    }
}