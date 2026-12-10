//! xbps integration for rustos-mkiso

use std::env;
use std::path::Path;
use std::process::Command;

use crate::config::RepositoryConfig;
use crate::error::{MkisoError, Result};

/// Get the path to xbps binaries from environment or use default names
fn xbps_dgraph_path() -> String {
    let path = env::var("XBPS_DGRAPH_PATH").unwrap_or_else(|_| "xbps-dgraph".to_string());
    eprintln!("[DEBUG] xbps_dgraph_path = {}", path);
    path
}

fn xbps_install_path() -> String {
    let path = env::var("XBPS_INSTALL_PATH").unwrap_or_else(|_| "xbps-install".to_string());
    eprintln!("[DEBUG] xbps_install_path = {}", path);
    path
}

fn xbps_rindex_path() -> String {
    let path = env::var("XBPS_RINDEX_PATH").unwrap_or_else(|_| "xbps-rindex".to_string());
    eprintln!("[DEBUG] xbps_rindex_path = {}", path);
    path
}

/// Resolve package dependencies using xbps-dgraph
pub fn xbps_dgraph_resolve(
    packages: &[String],
    repositories: &[RepositoryConfig],
) -> Result<Vec<String>> {
    let mut cmd = Command::new(xbps_dgraph_path());

    // Add repository arguments
    for repo in repositories {
        if repo.enabled {
            cmd.arg("--repository").arg(&repo.url);
        }
    }

    // Add resolve subcommand
    cmd.arg("resolve");

    // Add packages
    cmd.args(packages);

    let output = cmd.output()?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(MkisoError::PackageResolution(format!(
            "xbps-dgraph failed: {}",
            stderr
        )));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let resolved: Vec<String> = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.trim().to_string())
        .collect();

    Ok(resolved)
}

/// Install packages using xbps-install
pub fn xbps_install(
    rootfs: &Path,
    packages: &[String],
    repositories: &[RepositoryConfig],
) -> Result<()> {
    let mut cmd = Command::new(xbps_install_path());

    // Add repository arguments
    for repo in repositories {
        if repo.enabled {
            cmd.arg("--repository").arg(&repo.url);
        }
    }

    // Add rootfs
    cmd.arg("-r").arg(rootfs);

    // Add packages
    cmd.args(packages);

    // Yes to all prompts
    cmd.arg("-y");

    let output = cmd.output()?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(MkisoError::PackageInstallation(format!(
            "xbps-install failed: {}",
            stderr
        )));
    }

    Ok(())
}

/// Create xbps repository index
pub fn xbps_rindex(repo_path: &Path, arch: &str) -> Result<()> {
    let mut cmd = Command::new(xbps_rindex_path());
    cmd.arg("add").arg("-A").arg(arch).arg(repo_path);

    let output = cmd.output()?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(MkisoError::PackageInstallation(format!(
            "xbps-rindex failed: {}",
            stderr
        )));
    }

    Ok(())
}
