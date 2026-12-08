//! xbps-src integration for Buildah

use std::path::PathBuf;
use anyhow::Result;
use tracing::info;
use tokio::process::Command;

/// Build package using xbps-src
pub async fn build_package(xbps_src_dir: &PathBuf, template: &str) -> Result<PathBuf> {
    info!("Building package with xbps-src: {}", template);

    let hostdir = xbps_src_dir.join("hostdir");
    
    // Run xbps-src pkg
    let output = Command::new("./xbps-src")
        .args(["pkg", template])
        .current_dir(xbps_src_dir)
        .env("XBPS_HOSTDIR", &hostdir)
        .output()
        .await?;

    if !output.status.success() {
        return Err(anyhow::anyhow!(
            "xbps-src pkg failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }

    // Find the built package
    let binpkgs = hostdir.join("binpkgs");
    let entries = tokio::fs::read_dir(&binpkgs).await?;
    
    let mut pkg_path = None;
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with(&format!("{}-", template)) && name.ends_with(".xbps") {
            pkg_path = Some(entry.path());
            break;
        }
    }

    pkg_path.ok_or_else(|| anyhow::anyhow!("Package not found after build: {}", template))
}

/// Build package with dependencies
pub async fn build_package_with_deps(xbps_src_dir: &PathBuf, template: &str) -> Result<Vec<PathBuf>> {
    let mut packages = Vec::new();
    
    // Build the main package
    let main_pkg = build_package(xbps_src_dir, template).await?;
    packages.push(main_pkg);

    // Get dependencies
    let deps = get_package_dependencies(xbps_src_dir, template).await?;
    
    for dep in deps {
        let pkg = build_package(xbps_src_dir, &dep).await?;
        packages.push(pkg);
    }

    Ok(packages)
}

/// Get package dependencies from template
async fn get_package_dependencies(xbps_src_dir: &PathBuf, template: &str) -> Result<Vec<String>> {
    let template_dir = xbps_src_dir.join("srcpkgs").join(template);
    let template_file = template_dir.join("template");
    
    if !template_file.exists() {
        return Ok(vec![]);
    }

    let content = tokio::fs::read_to_string(&template_file).await?;
    let mut deps = Vec::new();

    for line in content.lines() {
        let line = line.trim();
        if line.starts_with("depends=") || line.starts_with("build_depends=") {
            let dep_str = line.split('=').nth(1).unwrap_or("").trim_matches('"');
            for dep in dep_str.split_whitespace() {
                // Remove version constraints
                let dep_name = dep.split(['>', '<', '=']).next().unwrap_or(dep);
                if !dep_name.is_empty() {
                    deps.push(dep_name.to_string());
                }
            }
        }
    }

    Ok(deps)
}

/// Install package into rootfs
pub async fn install_package_to_rootfs(xbps_src_dir: &PathBuf, pkg_path: &PathBuf, rootfs: &PathBuf) -> Result<()> {
    info!("Installing package to rootfs: {}", pkg_path.display());

    let hostdir = xbps_src_dir.join("hostdir");
    
    let output = Command::new("xbps-install")
        .args([
            "-r", rootfs.to_str().unwrap(),
            "-R", hostdir.join("binpkgs").to_str().unwrap(),
            pkg_path.to_str().unwrap(),
        ])
        .output()
        .await?;

    if !output.status.success() {
        return Err(anyhow::anyhow!(
            "xbps-install failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }

    Ok(())
}

/// Create local repository from built packages
pub async fn create_local_repo(xbps_src_dir: &PathBuf, output_dir: &PathBuf) -> Result<()> {
    let hostdir = xbps_src_dir.join("hostdir");
    let binpkgs = hostdir.join("binpkgs");
    
    tokio::fs::create_dir_all(output_dir).await?;
    
    // Copy all packages
    let mut entries = tokio::fs::read_dir(&binpkgs).await?;
    while let Some(entry) = entries.next_entry().await? {
        let src = entry.path();
        if src.extension().map_or(false, |ext| ext == "xbps") {
            let dst = output_dir.join(entry.file_name());
            tokio::fs::copy(&src, &dst).await?;
        }
    }

    // Create repository index
    let output = Command::new("xbps-rindex")
        .args(["-a", output_dir.to_str().unwrap(), "*.xbps"])
        .current_dir(output_dir)
        .output()
        .await?;

    if !output.status.success() {
        return Err(anyhow::anyhow!(
            "xbps-rindex failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_get_dependencies() {
        // Would test with a mock template
    }
}