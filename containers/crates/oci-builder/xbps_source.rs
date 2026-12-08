//! xbps package source for OCI builder

use std::path::{Path, PathBuf};
use anyhow::Result;
use tracing::{info, debug};
use tokio::process::Command;

/// Package information
#[derive(Debug, Clone)]
pub struct Package {
    pub name: String,
    pub version: String,
    pub arch: String,
    pub path: PathBuf,
    pub dependencies: Vec<String>,
    pub files: Vec<PackageFile>,
}

/// Package file entry
#[derive(Debug, Clone)]
pub struct PackageFile {
    pub path: PathBuf,
    pub mode: u32,
    pub uid: u32,
    pub gid: u32,
    pub size: u64,
    pub mtime: i64,
    pub link_target: Option<PathBuf>,
}

/// Fetch packages from xbps repository
pub async fn fetch_packages(repo_path: &Path, package_names: &[String]) -> Result<Vec<Package>> {
    let mut packages = Vec::new();

    for name in package_names {
        info!("Fetching package: {}", name);
        
        // Query xbps for package info
        let output = Command::new("xbps-query")
            .args(["-R", repo_path.to_str().unwrap(), "-p", name])
            .output()
            .await?;

        if !output.status.success() {
            return Err(anyhow::anyhow!("Failed to query package {}: {}", name, String::from_utf8_lossy(&output.stderr)));
        }

        let pkg_path = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if pkg_path.is_empty() {
            return Err(anyhow::anyhow!("Package not found: {}", name));
        }

        // Get package details
        let pkg = get_package_details(repo_path, &pkg_path).await?;
        packages.push(pkg);
    }

    // Resolve dependencies
    let resolved = resolve_dependencies(repo_path, packages).await?;
    
    Ok(resolved)
}

/// Get detailed package information
async fn get_package_details(repo_path: &Path, pkg_file: &str) -> Result<Package> {
    let full_path = repo_path.join(pkg_file);
    
    // Extract package metadata using xbps-query
    let output = Command::new("xbps-query")
        .args(["-R", repo_path.to_str().unwrap(), "-f", pkg_file])
        .output()
        .await?;

    // Parse package metadata
    // Simplified - would parse actual xbps output
    Ok(Package {
        name: pkg_file.split('-').next().unwrap_or("unknown").to_string(),
        version: "1.0".to_string(),
        arch: "x86_64".to_string(),
        path: full_path,
        dependencies: vec![],
        files: vec![],
    })
}

/// Resolve package dependencies
async fn resolve_dependencies(repo_path: &Path, mut packages: Vec<Package>) -> Result<Vec<Package>> {
    // Would implement full dependency resolution
    // For now, return as-is
    Ok(packages)
}

/// Extract packages to rootfs
pub async fn extract_packages(packages: &[Package], rootfs: &Path) -> Result<()> {
    tokio::fs::create_dir_all(rootfs).await?;

    for pkg in packages {
        info!("Extracting package: {}", pkg.name);
        
        // Use xbps-extract or similar to extract package
        let output = Command::new("xbps-extract")
            .args(["-d", rootfs.to_str().unwrap(), pkg.path.to_str().unwrap()])
            .output()
            .await?;

        if !output.status.success() {
            return Err(anyhow::anyhow!("Failed to extract package {}: {}", pkg.name, String::from_utf8_lossy(&output.stderr)));
        }
    }

    Ok(())
}

/// Create minimal rootfs from base packages
pub async fn create_base_rootfs(repo_path: &Path, rootfs: &Path, base_packages: &[String]) -> Result<()> {
    let packages = fetch_packages(repo_path, base_packages).await?;
    extract_packages(&packages, rootfs).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_fetch_packages() {
        // Would test with a mock repo
    }
}