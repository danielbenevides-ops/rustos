//! Utility functions for rustos-mkiso

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use walkdir::WalkDir;

use crate::error::{MkisoError, Result};

/// Find executable in PATH
pub fn find_executable(name: &str) -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths).find_map(|dir| {
            let full = dir.join(name);
            if full.is_file() {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    if fs::metadata(&full).ok()?.permissions().mode() & 0o111 != 0 {
                        return Some(full);
                    }
                }
                #[cfg(windows)]
                {
                    if full.extension().map(|e| e == "exe").unwrap_or(false) {
                        return Some(full);
                    }
                }
            }
            None
        })
    })
}

/// Copy directory recursively
pub fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<()> {
    if !src.exists() {
        return Err(MkisoError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("Source not found: {}", src.display()),
        )));
    }

    fs::create_dir_all(dst)?;

    for entry in WalkDir::new(src) {
        let entry = entry?;
        let rel_path = entry.path().strip_prefix(src).unwrap();
        let dst_path = dst.join(rel_path);

        if entry.file_type().is_dir() {
            fs::create_dir_all(&dst_path)?;
        } else if entry.file_type().is_file() {
            fs::copy(entry.path(), &dst_path)?;
        } else if entry.file_type().is_symlink() {
            let target = fs::read_link(entry.path())?;
            #[cfg(unix)]
            {
                std::os::unix::fs::symlink(&target, &dst_path)?;
            }
            #[cfg(windows)]
            {
                std::os::windows::fs::symlink_file(&target, &dst_path)?;
            }
        }
    }

    Ok(())
}

/// Check available disk space
pub fn check_disk_space(path: &Path, required_bytes: u64) -> Result<()> {
    #[cfg(unix)]
    {
        let output = Command::new("df")
            .arg("--output=avail")
            .arg("--block-size=1")
            .arg(path)
            .output()?;

        let stdout = String::from_utf8_lossy(&output.stdout);
        let lines: Vec<&str> = stdout.lines().collect();

        if lines.len() >= 2 {
            if let Ok(available) = lines[1].trim().parse::<u64>() {
                if available < required_bytes {
                    return Err(MkisoError::Other(format!(
                        "Insufficient disk space: need {} bytes, have {} bytes",
                        required_bytes, available
                    )));
                }
            }
        }
        Ok(())
    }

    #[cfg(windows)]
    {
        // On Windows, use a simple check - if we can write to the path, assume enough space
        // For a more accurate check, we'd need to use GetDiskFreeSpaceExW from Windows API
        // For now, just check if we can write to the path
        let test_file = path.join(".disk_space_check");
        match fs::write(&test_file, b"test") {
            Ok(_) => {
                let _ = fs::remove_file(&test_file);
                Ok(())
            }
            Err(e) => Err(MkisoError::Other(format!("Disk space check failed: {}", e))),
        }
    }
}

/// Verify required tools are available
pub fn verify_tools() -> Result<()> {
    eprintln!("[DEBUG] verify_tools called");
    let mut stderr = std::io::stderr().lock();
    writeln!(stderr, "[DEBUG] verify_tools called").unwrap();
    stderr.flush().unwrap();

    // Check xbps tools using environment variables
    let xbps_dgraph = std::env::var("XBPS_DGRAPH_PATH").ok();
    let xbps_install = std::env::var("XBPS_INSTALL_PATH").ok();
    let xbps_rindex = std::env::var("XBPS_RINDEX_PATH").ok();

    eprintln!(
        "[DEBUG] XBPS_DGRAPH_PATH = {:?}",
        std::env::var("XBPS_DGRAPH_PATH")
    );
    eprintln!(
        "[DEBUG] XBPS_INSTALL_PATH = {:?}",
        std::env::var("XBPS_INSTALL_PATH")
    );
    eprintln!(
        "[DEBUG] XBPS_RINDEX_PATH = {:?}",
        std::env::var("XBPS_RINDEX_PATH")
    );
    stderr.flush().unwrap();

    // Required tools (must be present)
    let required_tools: [(&str, Option<String>); 3] = [
        ("xbps-dgraph", std::env::var("XBPS_DGRAPH_PATH").ok()),
        ("xbps-install", std::env::var("XBPS_INSTALL_PATH").ok()),
        ("xbps-rindex", std::env::var("XBPS_RINDEX_PATH").ok()),
    ];

    // Optional tools (warning only if not found)
    let optional_tools: [(&str, Option<String>); 6] = [
        ("grub-mkrescue", None),
        ("grub-mkimage", None),
        ("mksquashfs", None),
        ("xorriso", None),
        ("zstd", None),
        ("gpg", None),
    ];

    // Check required tools
    for (tool, env_path) in &required_tools {
        let found = if let Some(path) = env_path {
            let p = PathBuf::from(path);
            let exists = p.exists();
            eprintln!(
                "[DEBUG] Checking required tool {}: path={}, exists={}",
                tool, path, exists
            );
            exists
        } else {
            let found = find_executable(tool).is_some();
            eprintln!(
                "[DEBUG] Checking required tool {}: found in PATH={}",
                tool, found
            );
            found
        };

        if !found {
            eprintln!("[ERROR] Required tool {} not found!", tool);
            return Err(MkisoError::MissingTool(format!(
                "Required tool not found: {}",
                tool
            )));
        }
        eprintln!("[DEBUG] Required tool {} found", tool);
    }

    // Check optional tools (warning only)
    for (tool, env_path) in &optional_tools {
        let found = if let Some(path) = env_path {
            let p = PathBuf::from(path);
            let exists = p.exists();
            eprintln!(
                "[DEBUG] Checking optional tool {}: path={}, exists={}",
                tool, path, exists
            );
            exists
        } else {
            let found = find_executable(tool).is_some();
            eprintln!(
                "[DEBUG] Checking optional tool {}: found in PATH={}",
                tool, found
            );
            found
        };

        if !found {
            eprintln!(
                "[WARNING] Optional tool {} not found (some features may be unavailable)",
                tool
            );
        } else {
            eprintln!("[DEBUG] Optional tool {} found", tool);
        }
    }

    Ok(())
}

/// Format bytes as human-readable string
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB"];
    let mut size = bytes as f64;
    let mut unit_idx = 0;

    while size >= 1024.0 && unit_idx < UNITS.len() - 1 {
        size /= 1024.0;
        unit_idx += 1;
    }

    format!("{:.1} {}", size, UNITS[unit_idx])
}

/// Calculate SHA256 and SHA512 checksums
pub fn calculate_checksums(path: &Path) -> Result<(String, String)> {
    use sha2::{Digest, Sha256, Sha512};

    let mut file = fs::File::open(path)?;
    let mut sha256 = Sha256::new();
    let mut sha512 = Sha512::new();

    let mut buffer = vec![0u8; 8192];
    loop {
        let n = std::io::Read::read(&mut file, &mut buffer)?;
        if n == 0 {
            break;
        }
        sha256.update(&buffer[..n]);
        sha512.update(&buffer[..n]);
    }

    let sha256_hex = hex::encode(sha256.finalize());
    let sha512_hex = hex::encode(sha512.finalize());

    Ok((sha256_hex, sha512_hex))
}

/// Write checksums file
pub fn write_checksums_file(
    output_dir: &Path,
    iso_name: &str,
    sha256: &str,
    sha512: &str,
) -> Result<()> {
    let content = format!("{}  {}\n{}  {}\n", sha256, iso_name, sha512, iso_name);
    fs::write(output_dir.join("SHA256SUMS"), &content)?;
    fs::write(
        output_dir.join("SHA512SUMS"),
        content.replace("SHA256", "SHA512"),
    )?;
    Ok(())
}

/// Sign file with GPG
pub fn gpg_sign_file(path: &Path, key_id: Option<&str>, passphrase: Option<&str>) -> Result<()> {
    let mut cmd = Command::new("gpg");
    cmd.arg("--detach-sign");
    cmd.arg("--armor");

    if let Some(key) = key_id {
        cmd.arg("--local-user").arg(key);
    }

    if let Some(pass) = passphrase {
        cmd.arg("--passphrase").arg(pass);
        cmd.arg("--batch").arg("--yes");
    }

    cmd.arg(path);

    let output = cmd.output()?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(MkisoError::GpgSigning(format!("gpg failed: {}", stderr)));
    }

    Ok(())
}

/// Initialize build environment
pub fn initialize_build(ctx: &mut crate::rootfs::BuildContext) -> Result<()> {
    let config = &ctx.config;
    let profile = &ctx.profile;

    // Create temp directory
    fs::create_dir_all(&ctx.temp_dir)?;
    ctx.temp_dir = fs::canonicalize(&ctx.temp_dir)?;

    // Create rootfs directory
    let rootfs_name = format!("rootfs-{}", std::process::id());
    ctx.rootfs_dir = ctx.temp_dir.join(&rootfs_name);
    fs::create_dir_all(&ctx.rootfs_dir)?;
    ctx.rootfs_dir = fs::canonicalize(&ctx.rootfs_dir)?;

    // Create ISO directory
    let iso_name = format!("iso-{}", std::process::id());
    ctx.iso_dir = ctx.temp_dir.join(&iso_name);
    fs::create_dir_all(&ctx.iso_dir)?;
    ctx.iso_dir = fs::canonicalize(&ctx.iso_dir)?;

    // Create output directory
    fs::create_dir_all(&ctx.output_dir)?;
    ctx.output_dir = fs::canonicalize(&ctx.output_dir)?;

    // Verify required tools
    verify_tools()?;

    // Check disk space (need at least 4GB, but less for test-minimal)
    let required_space = if profile.name == "test-minimal" {
        512 * 1024 * 1024 // 512MB for test-minimal
    } else {
        4 * 1024 * 1024 * 1024 // 4GB for other profiles
    };
    check_disk_space(&ctx.temp_dir, required_space)?;

    log::info!("Build environment initialized:");
    log::info!("  temp_dir: {}", ctx.temp_dir.display());
    log::info!("  rootfs_dir: {}", ctx.rootfs_dir.display());
    log::info!("  iso_dir: {}", ctx.iso_dir.display());
    log::info!("  output_dir: {}", ctx.output_dir.display());

    Ok(())
}

/// Get kernel version from rootfs
pub fn get_kernel_version(rootfs: &Path) -> Result<String> {
    let modules_dir = rootfs.join("lib/modules");
    if let Ok(entries) = fs::read_dir(&modules_dir) {
        for entry in entries.flatten() {
            if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                return Ok(entry.file_name().to_string_lossy().to_string());
            }
        }
    }
    Err(MkisoError::Other(
        "No kernel version found in rootfs".to_string(),
    ))
}
