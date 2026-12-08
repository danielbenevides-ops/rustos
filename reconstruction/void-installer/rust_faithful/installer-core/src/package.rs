//! Package management for the installer (xbps)

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use anyhow::{Context, Result};
use tracing::{debug, info, warn};
use serde::{Deserialize, Serialize};

use crate::config::*;
use crate::error::*;

/// Package manager using xbps
pub struct PackageManager {
    dry_run: bool,
    root_dir: PathBuf,
    repo_dir: PathBuf,
    cachedir: PathBuf,
    architecture: String,
}

impl PackageManager {
    pub fn new(dry_run: bool, root_dir: PathBuf) -> Self {
        let architecture = Self::detect_architecture();
        Self {
            dry_run,
            root_dir: root_dir.clone(),
            repo_dir: root_dir.join("var/db/xbps/keys"),
            cachedir: root_dir.join("var/cache/xbps"),
            architecture,
        }
    }

    fn detect_architecture() -> String {
        std::env::consts::ARCH.to_string()
    }

    /// Initialize package database
    pub fn init_database(&self) -> Result<()> {
        info!("Initializing xbps database in {}", self.root_dir.display());
        
        if self.dry_run {
            return Ok(());
        }

        // Create required directories
        std::fs::create_dir_all(&self.repo_dir)?;
        std::fs::create_dir_all(&self.cachedir)?;
        std::fs::create_dir_all(self.root_dir.join("var/db/xbps"))?;

        // Initialize database
        self.run_xbps_install(&["-S", "-y", "-r", &self.root_dir.to_string_lossy()])?;

        Ok(())
    }

    /// Update package index
    pub fn update_index(&self) -> Result<()> {
        info!("Updating package index");
        
        if self.dry_run {
            return Ok(());
        }

        self.run_xbps_install(&["-S", "-u", "-r", &self.root_dir.to_string_lossy()])?;
        Ok(())
    }

    /// Install packages
    pub fn install_packages(&self, packages: &[String], options: &[String]) -> Result<Vec<String>> {
        info!("Installing {} packages", packages.len());
        
        if self.dry_run {
            info!("DRY RUN: Would install {}", packages.join(" "));
            return Ok(packages.to_vec());
        }

        let mut args = vec![
            "-S".to_string(),
            "-y".to_string(),
            "-r".to_string(),
            self.root_dir.to_string_lossy().to_string(),
        ];

        args.extend(options.iter().cloned());
        args.extend(packages.iter().cloned());

        self.run_xbps_install(&args)?;

        Ok(packages.to_vec())
    }

    /// Remove packages
    pub fn remove_packages(&self, packages: &[String], options: &[String]) -> Result<()> {
        info!("Removing {} packages", packages.len());
        
        if self.dry_run {
            return Ok(());
        }

        let mut args = vec![
            "-R".to_string(),
            "-y".to_string(),
            "-r".to_string(),
            self.root_dir.to_string_lossy().to_string(),
        ];

        args.extend(options.iter().cloned());
        args.extend(packages.iter().cloned());

        self.run_xbps_remove(&args)?;
        Ok(())
    }

    /// Query package info
    pub fn query_package(&self, package: &str) -> Result<PackageInfo> {
        let output = self.run_xbps_query(&["-p", package])?;
        
        let mut info = PackageInfo {
            name: package.to_string(),
            version: String::new(),
            description: String::new(),
            size: 0,
            installed_size: 0,
            dependencies: Vec::new(),
            provides: Vec::new(),
            conflicts: Vec::new(),
            repository: String::new(),
        };

        for line in output.stdout.lines() {
            if let Some((key, value)) = line.split_once(": ") {
                match key {
                    "pkgver" => info.version = value.to_string(),
                    "short_desc" => info.description = value.to_string(),
                    "installed_size" => info.installed_size = value.parse().unwrap_or(0),
                    "download_size" => info.size = value.parse().unwrap_or(0),
                    "depends" => info.dependencies = value.split(',').map(|s| s.trim().to_string()).collect(),
                    "provides" => info.provides = value.split(',').map(|s| s.trim().to_string()).collect(),
                    "conflicts" => info.conflicts = value.split(',').map(|s| s.trim().to_string()).collect(),
                    "repository" => info.repository = value.to_string(),
                    _ => {}
                }
            }
        }

        Ok(info)
    }

    /// List available packages matching pattern
    pub fn search_packages(&self, pattern: &str) -> Result<Vec<PackageInfo>> {
        let output = self.run_xbps_query(&["-Rs", pattern])?;
        
        let mut packages = Vec::new();
        let mut current: Option<PackageInfo> = None;

        for line in output.stdout.lines() {
            if line.starts_with("   ") {
                // Continuation of previous package
            } else if !line.is_empty() {
                if let Some(pkg) = current.take() {
                    packages.push(pkg);
                }
                let parts: Vec<&str> = line.splitn(2, ' ').collect();
                if parts.len() == 2 {
                    current = Some(PackageInfo {
                        name: parts[0].to_string(),
                        version: parts[1].to_string(),
                        ..Default::default()
                    });
                }
            }
        }
        if let Some(pkg) = current {
            packages.push(pkg);
        }

        Ok(packages)
    }

    /// List installed packages
    pub fn list_installed(&self) -> Result<Vec<PackageInfo>> {
        let output = self.run_xbps_query(&["-l"])?;
        
        let mut packages = Vec::new();
        for line in output.stdout.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2 {
                packages.push(PackageInfo {
                    name: parts[0].to_string(),
                    version: parts[1].to_string(),
                    ..Default::default()
                });
            }
        }

        Ok(packages)
    }

    /// Verify package signatures
    pub fn verify_signatures(&self, packages: &[String]) -> Result<()> {
        info!("Verifying signatures for {} packages", packages.len());
        
        if self.dry_run {
            return Ok(());
        }

        for pkg in packages {
            let output = self.run_xbps_query(&["--verify", pkg])?;
            if !output.status.success() {
                return Err(InstallError::Package(PackageError::SignatureFailed {
                    package: pkg.clone(),
                }).into());
            }
        }

        Ok(())
    }

    /// Get package dependencies (resolve)
    pub fn resolve_dependencies(&self, packages: &[String]) -> Result<Vec<String>> {
        info!("Resolving dependencies for {} packages", packages.len());
        
        if self.dry_run {
            return Ok(packages.to_vec());
        }

        let mut args = vec!["-S".to_string(), "-n".to_string(), "-r".to_string(), self.root_dir.to_string_lossy().to_string()];
        args.extend(packages.iter().cloned());

        let output = self.run_xbps_install(&args)?;
        
        // Parse output for packages to be installed
        let mut resolved = Vec::new();
        for line in output.stdout.lines() {
            if line.contains("will be installed") || line.contains("to be installed") {
                // Extract package names
            }
        }

        Ok(resolved)
    }

    /// Install base system
    pub fn install_base_system(&self, config: &PackageConfig) -> Result<()> {
        info!("Installing base system with profile {:?}", config.profile);
        
        let base_packages = self.get_profile_packages(&config.profile);
        let mut all_packages = base_packages;
        all_packages.extend(config.packages.iter().cloned());

        // Remove excluded packages
        all_packages.retain(|p| !config.exclude.contains(p));

        // Add repositories
        for repo in &config.repositories {
            if repo.enabled {
                self.add_repository(repo)?;
            }
        }

        // Install packages
        self.install_packages(&all_packages, &config.xbps_options)?;

        Ok(())
    }

    fn get_profile_packages(&self, profile: &PackageProfile) -> Vec<String> {
        match profile {
            PackageProfile::Minimal => vec![
                "base-system".to_string(),
                "linux".to_string(),
            ],
            PackageProfile::Base => vec![
                "base-system".to_string(),
                "linux".to_string(),
                "dhcpcd".to_string(),
                "sudo".to_string(),
                "vim".to_string(),
                "curl".to_string(),
                "wget".to_string(),
                "git".to_string(),
            ],
            PackageProfile::Desktop => vec![
                "base-system".to_string(),
                "linux".to_string(),
                "dhcpcd".to_string(),
                "sudo".to_string(),
                "vim".to_string(),
                "xorg".to_string(),
                "xorg-fonts".to_string(),
                "xorg-video-drivers".to_string(),
                "xorg-input-drivers".to_string(),
                "mesa-dri".to_string(),
                "font-dejavu".to_string(),
                "font-noto".to_string(),
                "network-manager-applet".to_string(),
                "pulseaudio".to_string(),
                "alsa-utils".to_string(),
            ],
            PackageProfile::Server => vec![
                "base-system".to_string(),
                "linux".to_string(),
                "dhcpcd".to_string(),
                "sudo".to_string(),
                "vim".to_string(),
                "openssh".to_string(),
                "chrony".to_string(),
                "rsync".to_string(),
            ],
            PackageProfile::Development => vec![
                "base-system".to_string(),
                "linux".to_string(),
                "linux-headers".to_string(),
                "dhcpcd".to_string(),
                "sudo".to_string(),
                "vim".to_string(),
                "git".to_string(),
                "gcc".to_string(),
                "make".to_string(),
                "cmake".to_string(),
                "pkgconf".to_string(),
                "rust".to_string(),
                "cargo".to_string(),
                "go".to_string(),
                "python3".to_string(),
                "python3-pip".to_string(),
            ],
            PackageProfile::Custom => vec![],
        }
    }

    /// Add repository
    pub fn add_repository(&self, repo: &RepositoryConfig) -> Result<()> {
        info!("Adding repository {}: {}", repo.name, repo.url);
        
        if self.dry_run {
            return Ok(());
        }

        // Create repository configuration
        let repo_dir = self.root_dir.join("etc/xbps.d");
        std::fs::create_dir_all(&repo_dir)?;
        
        let repo_file = repo_dir.join(format!("{}.conf", repo.name));
        let mut content = String::new();
        content.push_str(&format!("repository={}\n", repo.url));
        if repo.signed {
            content.push_str("signed=yes\n");
        }
        if repo.priority != 0 {
            content.push_str(&format!("priority={}\n", repo.priority));
        }

        std::fs::write(&repo_file, content)?;

        // Copy keys if signed
        if repo.signed {
            // Would need to fetch and verify keys
        }

        Ok(())
    }

    /// Generate xbps configuration for target system
    pub fn generate_target_config(&self, config: &PackageConfig, target_root: &Path) -> Result<()> {
        info!("Generating xbps configuration for target system");
        
        if self.dry_run {
            return Ok(());
        }

        let xbps_d = target_root.join("etc/xbps.d");
        std::fs::create_dir_all(&xbps_d)?;

        for repo in &config.repositories {
            if repo.enabled {
                let repo_file = xbps_d.join(format!("{}.conf", repo.name));
                let mut content = String::new();
                content.push_str(&format!("repository={}\n", repo.url));
                if repo.signed {
                    content.push_str("signed=yes\n");
                }
                if repo.priority != 0 {
                    content.push_str(&format!("priority={}\n", repo.priority));
                }
                std::fs::write(&repo_file, content)?;
            }
        }

        // Copy keys
        let keys_src = Path::new("/var/db/xbps/keys");
        let keys_dst = target_root.join("var/db/xbps/keys");
        if keys_src.exists() {
            fs_extra::copy_items(keys_src, keys_dst, &fs_extra::dir::CopyOptions::new())?;
        }

        Ok(())
    }

    fn run_xbps_install(&self, args: &[String]) -> Result<CommandOutput> {
        let mut full_args = vec!["install".to_string()];
        full_args.extend(args.iter().cloned());
        self.run_xbps(&full_args)
    }

    fn run_xbps_remove(&self, args: &[String]) -> Result<CommandOutput> {
        let mut full_args = vec!["remove".to_string()];
        full_args.extend(args.iter().cloned());
        self.run_xbps(&full_args)
    }

    fn run_xbps_query(&self, args: &[String]) -> Result<CommandOutput> {
        let mut full_args = vec!["query".to_string()];
        full_args.extend(args.iter().cloned());
        self.run_xbps(&full_args)
    }

    fn run_xbps(&self, args: &[String]) -> Result<CommandOutput> {
        debug!("Running: xbps-{}", args.join(" "));
        
        if self.dry_run {
            info!("DRY RUN: xbps-{}", args.join(" "));
            return Ok(CommandOutput::default());
        }

        let cmd_name = format!("xbps-{}", args[0]);
        let cmd_args = &args[1..];

        let mut cmd = Command::new(&cmd_name);
        cmd.args(cmd_args);
        cmd.env("XBPS_ARCH", &self.architecture);
        
        let output = cmd.output()
            .with_context(|| format!("Failed to execute {}", cmd_name))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(InstallError::Package(PackageError::InstallationFailed {
                package: args.join(" "),
                reason: stderr.to_string(),
            }).into());
        }

        Ok(CommandOutput {
            stdout: String::from_utf8_lossy(&output.stdout).to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).to_string(),
            status: output.status.code().unwrap_or(0),
        })
    }
}

/// Package information
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PackageInfo {
    pub name: String,
    pub version: String,
    pub description: String,
    pub size: u64,
    pub installed_size: u64,
    pub dependencies: Vec<String>,
    pub provides: Vec<String>,
    pub conflicts: Vec<String>,
    pub repository: String,
}

/// Package transaction for atomic operations
pub struct PackageTransaction {
    packages: Vec<String>,
    operations: Vec<TransactionOp>,
}

#[derive(Debug, Clone)]
enum TransactionOp {
    Install(String),
    Remove(String),
    Upgrade(String),
}

impl PackageTransaction {
    pub fn new() -> Self {
        Self {
            packages: Vec::new(),
            operations: Vec::new(),
        }
    }

    pub fn install(mut self, pkg: String) -> Self {
        self.operations.push(TransactionOp::Install(pkg));
        self
    }

    pub fn remove(mut self, pkg: String) -> Self {
        self.operations.push(TransactionOp::Remove(pkg));
        self
    }

    pub fn upgrade(mut self, pkg: String) -> Self {
        self.operations.push(TransactionOp::Upgrade(pkg));
        self
    }

    pub fn execute(&self, pm: &PackageManager) -> Result<()> {
        // Would execute all operations atomically
        for op in &self.operations {
            match op {
                TransactionOp::Install(pkg) => pm.install_packages(&[pkg.clone()], &[])?,
                TransactionOp::Remove(pkg) => pm.remove_packages(&[pkg.clone()], &[])?,
                TransactionOp::Upgrade(pkg) => pm.install_packages(&[pkg.clone()], &["-u".to_string()])?,
            }
        }
        Ok(())
    }
}

/// Command output
#[derive(Debug, Default)]
pub struct CommandOutput {
    pub stdout: String,
    pub stderr: String,
    pub status: i32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_profile_packages() {
        let pm = PackageManager::new(true, PathBuf::from("/tmp"));
        let base = pm.get_profile_packages(&PackageProfile::Base);
        assert!(base.contains(&"base-system".to_string()));
        assert!(base.contains(&"linux".to_string()));
    }
}