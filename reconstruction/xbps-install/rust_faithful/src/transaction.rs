//! Transaction management for xbps-install
//!
//! This module handles transaction summary display, dry-run mode,
//! and transaction commit/rollback.

use crate::pkgdb::{TransactionSummary, TransactionItem, TransactionAction};
use crate::Handle;
use crate::deps::ResolvedDeps;
use crate::repodata::RepoData;
use crate::xbps::util::humanize_number;
use crate::error::Result;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::fs;

/// Transaction manager
pub struct Transaction {
    pub summary: TransactionSummary,
    pub dry_run: bool,
    pub confirmed: bool,
}

impl Transaction {
    pub fn new(dry_run: bool) -> Self {
        Self {
            summary: TransactionSummary::new(),
            dry_run,
            confirmed: false,
        }
    }
    
    /// Build transaction summary from resolved dependencies
    pub fn from_resolved(deps: &ResolvedDeps, repo_data: &RepoData) -> Self {
        let mut summary = TransactionSummary::new();
        
        // Add install items
        for pkgver in &deps.install {
            if let Some(pkg) = repo_data.packages.get(pkgver) {
                summary.install.push(TransactionItem {
                    pkgver: pkgver.clone(),
                    action: TransactionAction::Install,
                    old_version: None,
                    new_version: Some(pkgver.clone()),
                    download_size: pkg.size,
                    installed_size: pkg.installed_size,
                });
                summary.total_download_size += pkg.size;
                summary.total_installed_size += pkg.installed_size;
                summary.net_installed_size += pkg.installed_size as i64;
            }
        }
        
        // Add update items
        for (old_ver, new_ver) in &deps.update {
            if let Some(pkg) = repo_data.packages.get(new_ver) {
                summary.update.push(TransactionItem {
                    pkgver: new_ver.clone(),
                    action: TransactionAction::Update,
                    old_version: Some(old_ver.clone()),
                    new_version: Some(new_ver.clone()),
                    download_size: pkg.size,
                    installed_size: pkg.installed_size,
                });
                summary.total_download_size += pkg.size;
                summary.total_installed_size += pkg.installed_size;
                summary.net_installed_size += pkg.installed_size as i64;
            }
        }
        
        // Add remove items
        for pkgver in &deps.remove {
            if let Some(pkg) = repo_data.packages.get(pkgver) {
                summary.remove.push(TransactionItem {
                    pkgver: pkgver.clone(),
                    action: TransactionAction::Remove,
                    old_version: Some(pkgver.clone()),
                    new_version: None,
                    download_size: 0,
                    installed_size: pkg.installed_size,
                });
                summary.net_installed_size -= pkg.installed_size as i64;
            }
        }
        
        Self {
            summary,
            dry_run: false,
            confirmed: false,
        }
    }
    
    /// Print transaction summary
    pub fn print_summary(&self) {
        self.summary.print_summary();
        
        if self.dry_run {
            println!("\n*** DRY RUN - No changes will be made ***");
        }
    }
    
    /// Prompt for confirmation
    pub fn confirm(&mut self, assume_yes: bool) -> bool {
        if self.dry_run || assume_yes || self.summary.is_empty() {
            self.confirmed = true;
            return true;
        }
        
        print!("\nProceed with installation? [Y/n] ");
        io::stdout().flush().unwrap();
        
        let mut input = String::new();
        io::stdin().read_line(&mut input).unwrap();
        
        let input = input.trim().to_lowercase();
        self.confirmed = input.is_empty() || input == "y" || input == "yes";
        self.confirmed
    }
    
    /// Check if transaction is confirmed
    pub fn is_confirmed(&self) -> bool {
        self.confirmed || self.dry_run
    }
    
    /// Check if transaction is empty
    pub fn is_empty(&self) -> bool {
        self.summary.is_empty()
    }
    
    /// Get total packages
    pub fn total_packages(&self) -> usize {
        self.summary.total_packages()
    }
}

/// Transaction executor
pub struct TransactionExecutor<'a> {
    handle: &'a mut Handle,
    repo_data: &'a RepoData,
    transaction: Transaction,
}

impl<'a> TransactionExecutor<'a> {
    pub fn new(handle: &'a mut Handle, repo_data: &'a RepoData, transaction: Transaction) -> Self {
        Self {
            handle,
            repo_data,
            transaction,
        }
    }
    
    /// Execute the transaction
    pub fn execute(&mut self) -> Result<()> {
        if !self.transaction.is_confirmed() {
            return Err(crate::error::XbpsInstallError::TransactionPreparationFailed(
                "Transaction not confirmed".into()
            ));
        }
        
        if self.transaction.dry_run {
            println!("Dry run complete. No changes made.");
            return Ok(());
        }
        
        // Lock pkgdb
        let rv = self.handle.pkgdb_lock();
        if rv != 0 {
            return Err(crate::error::XbpsInstallError::LockFailed(
                crate::xbps::strerror(rv).into()
            ));
        }
        
        // Collect items to process to avoid borrow checker issues
        let install_items = self.transaction.summary.install.clone();
        let update_items = self.transaction.summary.update.clone();
        let remove_items = self.transaction.summary.remove.clone();
        
        // Process installs
        for item in install_items {
            self.process_install(&item)?;
        }
        
        // Process updates
        for item in update_items {
            self.process_update(&item)?;
        }
        
        // Process removes
        for item in remove_items {
            self.process_remove(&item)?;
        }
        
        // Commit pkgdb changes
        self.handle.transaction_commit()?;
        
        println!("Transaction completed successfully.");
        Ok(())
    }
    
    /// Process package installation
    fn process_install(&mut self, item: &TransactionItem) -> Result<()> {
        println!("Installing {}...", item.pkgver);
        
        // Download package
        let pkg_path = self.download_package(&item.pkgver)?;
        
        // Verify checksum
        self.verify_checksum(&pkg_path, &item.pkgver)?;
        
        // Unpack package
        crate::unpack::unpack_package(self.handle, &pkg_path, &item.pkgver)?;
        
        // Update pkgdb state (must be before pre-install script)
        self.handle.transaction_add(&item.pkgver, TransactionAction::Install)?;
        
        // Run pre-install script
        crate::scripts::run_script(self.handle, &item.pkgver, "pre-install", false)?;
        
        // Run post-install script
        crate::scripts::run_script(self.handle, &item.pkgver, "post-install", false)?;
        
        println!("  Installed {}", item.pkgver);
        Ok(())
    }
    
    /// Process package update
    fn process_update(&mut self, item: &TransactionItem) -> Result<()> {
        println!("Updating {} -> {}...", 
            item.old_version.as_deref().unwrap_or("?"),
            item.new_version.as_deref().unwrap_or("?"));
        
        // Download new package
        let pkg_path = self.download_package(&item.pkgver)?;
        
        // Verify checksum
        self.verify_checksum(&pkg_path, &item.pkgver)?;
        
        // Run pre-update script (pre-remove for old version)
        if let Some(old) = &item.old_version {
            crate::scripts::run_script(self.handle, old, "pre-remove", true)?;
        }
        
        // Unpack new package
        crate::unpack::unpack_package(self.handle, &pkg_path, &item.pkgver)?;
        
        // Run post-install script
        crate::scripts::run_script(self.handle, &item.pkgver, "post-install", true)?;
        
        // Update pkgdb state
        self.handle.transaction_add(&item.pkgver, TransactionAction::Update)?;
        
        // Mark old version for removal
        if let Some(old) = &item.old_version {
            self.handle.transaction_add(old, TransactionAction::Remove)?;
        }
        
        println!("  Updated to {}", item.pkgver);
        Ok(())
    }
    
    /// Process package removal
    fn process_remove(&mut self, item: &TransactionItem) -> Result<()> {
        println!("Removing {}...", item.pkgver);
        
        // Run pre-remove script
        crate::scripts::run_script(self.handle, &item.pkgver, "pre-remove", false)?;
        
        // Remove files
        crate::unpack::remove_package_files(self.handle, &item.pkgver)?;
        
        // Run post-remove script
        crate::scripts::run_script(self.handle, &item.pkgver, "post-remove", false)?;
        
        // Update pkgdb state
        self.handle.transaction_add(&item.pkgver, TransactionAction::Remove)?;
        
        println!("  Removed {}", item.pkgver);
        Ok(())
    }
    
    /// Download or locate a package file
    fn download_package(&self, pkgver: &str) -> Result<PathBuf> {
        let cachedir = PathBuf::from(&self.handle.cachedir);
        
        // Get package info from repo data to determine architecture
        let pkg_info = self.repo_data.packages.get(pkgver)
            .ok_or_else(|| crate::error::XbpsInstallError::PackageNotFound(
                format!("Package not in repository: {}", pkgver)
            ))?;
        
        let arch = &pkg_info.arch;
        let pkg_filename = format!("{}.{}.xbps", pkgver, arch);
        
        // First check cache
        let pkg_file = cachedir.join(&pkg_filename);
        if pkg_file.exists() {
            return Ok(pkg_file);
        }
        
        // For local repositories, copy from repository directory
        if !crate::xbps::repository_is_remote(&self.repo_data.uri) {
            let repo_path = if self.repo_data.uri.starts_with("file://") {
                &self.repo_data.uri[7..]
            } else {
                &self.repo_data.uri
            };
            
            // On Windows, file:// URIs may have a leading slash like /H:/path
            #[cfg(windows)]
            let repo_path = {
                let mut p = repo_path;
                if p.starts_with('/') && p.len() >= 3 && p.as_bytes()[2] == b':' {
                    p = &p[1..];
                }
                p
            };
            
            let repo_pkg_file = Path::new(repo_path).join(&pkg_filename);
            if repo_pkg_file.exists() {
                fs::create_dir_all(&cachedir)?;
                fs::copy(&repo_pkg_file, &pkg_file)?;
                return Ok(pkg_file);
            }
        }
        
        // For remote repositories, construct download URL
        // The URL pattern is: {repo_uri}/{pkg_filename}
        if crate::xbps::repository_is_remote(&self.repo_data.uri) {
            let url = format!("{}/{}", self.repo_data.uri.trim_end_matches('/'), pkg_filename);
            
            if self.handle.flags & crate::xbps::XBPS_FLAG_VERBOSE != 0 {
                eprintln!("Downloading: {}", url);
            }
            
            // TODO: Implement actual HTTP download
            // For now, return an error indicating download not implemented
            return Err(crate::error::XbpsInstallError::PackageNotFound(
                format!("Remote download not implemented: {}", pkg_filename)
            ));
        }
        
        Err(crate::error::XbpsInstallError::PackageNotFound(
            format!("Package file not found: {} (tried: {})", pkgver, pkg_filename)
        ))
    }
    
    /// Verify package checksum
    fn verify_checksum(&self, pkg_path: &PathBuf, pkgver: &str) -> Result<()> {
        if let Some(pkg) = self.repo_data.packages.get(pkgver) {
            let expected = &pkg.sha256;
            let actual = crate::xbps::file_sha256(pkg_path.to_str().unwrap())?;
            
            if expected != &actual {
                return Err(crate::error::XbpsInstallError::ChecksumMismatch {
                    path: pkg_path.clone(),
                    expected: expected.clone(),
                    actual,
                });
            }
        }
        Ok(())
    }
}

/// Dry-run transaction display
pub fn dry_run_summary(deps: &ResolvedDeps, repo_data: &RepoData) {
    let transaction = Transaction::from_resolved(deps, repo_data);
    transaction.print_summary();
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_transaction_summary() {
        let mut summary = TransactionSummary::new();
        assert!(summary.is_empty());
        assert_eq!(summary.total_packages(), 0);
        
        summary.install.push(TransactionItem {
            pkgver: "foo-1.0_1".into(),
            action: TransactionAction::Install,
            old_version: None,
            new_version: Some("foo-1.0_1".into()),
            download_size: 1024,
            installed_size: 4096,
        });
        
        assert!(!summary.is_empty());
        assert_eq!(summary.total_packages(), 1);
    }
}