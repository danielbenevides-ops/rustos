//! Utility functions for mkiso

use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use anyhow::Context;
use log::{debug, info, warn};
use sha2::{Digest, Sha256, Sha512};
use walkdir::WalkDir;

use crate::error::{MkisoError, Result};

/// Calculate SHA256 hash of a file
pub fn sha256_file(path: &Path) -> Result<String> {
    let mut file = fs::File::open(path)
        .with_context(|| format!("Failed to open file for SHA256: {}", path.display()))?;
    
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 8192];
    
    loop {
        let bytes_read = file.read(&mut buffer)
            .with_context(|| format!("Failed to read file for SHA256: {}", path.display()))?;
        
        if bytes_read == 0 {
            break;
        }
        
        hasher.update(&buffer[..bytes_read]);
    }
    
    Ok(hex::encode(hasher.finalize()))
}

/// Calculate SHA512 hash of a file
pub fn sha512_file(path: &Path) -> Result<String> {
    let mut file = fs::File::open(path)
        .with_context(|| format!("Failed to open file for SHA512: {}", path.display()))?;
    
    let mut hasher = Sha512::new();
    let mut buffer = [0u8; 8192];
    
    loop {
        let bytes_read = file.read(&mut buffer)
            .with_context(|| format!("Failed to read file for SHA512: {}", path.display()))?;
        
        if bytes_read == 0 {
            break;
        }
        
        hasher.update(&buffer[..bytes_read]);
    }
    
    Ok(hex::encode(hasher.finalize()))
}

/// Calculate both SHA256 and SHA512 hashes
pub fn calculate_checksums(path: &Path) -> Result<(String, String)> {
    let sha256 = sha256_file(path)?;
    let sha512 = sha512_file(path)?;
    Ok((sha256, sha512))
}

/// Write checksums file
pub fn write_checksums_file(output_dir: &Path, iso_name: &str, sha256: &str, sha512: &str) -> Result<()> {
    let sha256_file = output_dir.join(format!("{}.sha256", iso_name));
    let sha512_file = output_dir.join(format!("{}.sha512", iso_name));
    
    fs::write(&sha256_file, format!("{}  {}\n", sha256, iso_name))
        .with_context(|| format!("Failed to write SHA256SUMS: {}", sha256_file.display()))?;
    
    fs::write(&sha512_file, format!("{}  {}\n", sha512, iso_name))
        .with_context(|| format!("Failed to write SHA512SUMS: {}", sha512_file.display()))?;
    
    // Also write combined SUMS files
    let sha256sums = output_dir.join("SHA256SUMS");
    let sha512sums = output_dir.join("SHA512SUMS");
    
    fs::write(&sha256sums, format!("{}  {}\n", sha256, iso_name))
        .with_context(|| format!("Failed to write SHA256SUMS: {}", sha256sums.display()))?;
    
    fs::write(&sha512sums, format!("{}  {}\n", sha512, iso_name))
        .with_context(|| format!("Failed to write SHA512SUMS: {}", sha512sums.display()))?;
    
    Ok(())
}

/// GPG sign a file
pub fn gpg_sign_file(file_path: &Path, key_id: Option<&str>, passphrase: Option<&str>) -> Result<PathBuf> {
    let mut cmd = Command::new("gpg");
    cmd.arg("--batch").arg("--yes");
    cmd.arg("--detach-sign").arg("--armor");
    
    if let Some(key) = key_id {
        cmd.arg("--local-user").arg(key);
    }
    
    if let Some(pass) = passphrase {
        cmd.arg("--passphrase").arg(pass);
    }
    
    cmd.arg(file_path);
    
    info!("Signing {} with GPG", file_path.display());
    
    let output = cmd.output()
        .map_err(|e| MkisoError::GpgSigning(format!("Failed to execute gpg: {}", e)))?;
    
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(MkisoError::GpgSigning(format!("GPG sign failed: {}", stderr)));
    }
    
    let sig_path = file_path.with_extension(format!("{}.asc", file_path.extension().unwrap_or_default().to_string_lossy()));
    // GPG creates .asc file by default
    let sig_path = file_path.with_extension("asc");
    
    if !sig_path.exists() {
        return Err(MkisoError::GpgSigning("GPG signature file not created".to_string()));
    }
    
    Ok(sig_path)
}

/// Verify GPG signature
pub fn gpg_verify_signature(file_path: &Path, sig_path: &Path) -> Result<bool> {
    let mut cmd = Command::new("gpg");
    cmd.arg("--batch").arg("--yes");
    cmd.arg("--verify").arg(sig_path).arg(file_path);
    
    let output = cmd.output()
        .map_err(|e| MkisoError::GpgSigning(format!("Failed to execute gpg verify: {}", e)))?;
    
    Ok(output.status.success())
}

/// Run a command with progress reporting
pub fn run_command_with_progress(
    program: &str,
    args: &[&str],
    description: &str,
    progress: Option<&indicatif::ProgressBar>,
) -> Result<std::process::Output> {
    info!("Running: {} {}", program, args.join(" "));
    
    let mut cmd = Command::new(program);
    cmd.args(args);
    
    if let Some(pb) = progress {
        pb.set_message(format!("Running: {}", description));
    }
    
    let output = cmd.output()
        .with_context(|| format!("Failed to execute {}", program))?;
    
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(MkisoError::Other(format!("{} failed: {}", program, stderr)));
    }
    
    Ok(output)
}

/// Copy directory recursively
pub fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<()> {
    if !src.exists() {
        return Err(MkisoError::Io(io::Error::new(
            io::ErrorKind::NotFound,
            format!("Source directory not found: {}", src.display()),
        )));
    }
    
    fs::create_dir_all(dst)
        .with_context(|| format!("Failed to create destination directory: {}", dst.display()))?;
    
    for entry in WalkDir::new(src) {
        let entry = entry?;
        let rel_path = entry.path().strip_prefix(src).unwrap();
        let dest_path = dst.join(rel_path);
        
        if entry.file_type().is_dir() {
            fs::create_dir_all(&dest_path)
                .with_context(|| format!("Failed to create directory: {}", dest_path.display()))?;
        } else {
            if let Some(parent) = dest_path.parent() {
                fs::create_dir_all(parent)
                    .with_context(|| format!("Failed to create parent directory: {}", parent.display()))?;
            }
            fs::copy(entry.path(), &dest_path)
                .with_context(|| format!("Failed to copy file: {} -> {}", entry.path().display(), dest_path.display()))?;
        }
    }
    
    Ok(())
}

/// Get disk space available
pub fn get_disk_space(path: &Path) -> Result<(u64, u64)> {
    // Returns (available_bytes, total_bytes)
    #[cfg(target_os = "linux")]
    {
        use libc::{statvfs, c_char};
        use std::ffi::CString;
        
        let c_path = CString::new(path.to_string_lossy().as_bytes()).unwrap();
        let mut stat: statvfs = unsafe { std::mem::zeroed() };
        
        let ret = unsafe { statvfs(c_path.as_ptr(), &mut stat) };
        if ret != 0 {
            return Err(MkisoError::Io(io::Error::last_os_error()));
        }
        
        let available = stat.f_bavail as u64 * stat.f_frsize as u64;
        let total = stat.f_blocks as u64 * stat.f_frsize as u64;
        
        Ok((available, total))
    }
    
    #[cfg(not(target_os = "linux"))]
    {
        // Fallback for non-Linux
        Ok((u64::MAX, u64::MAX))
    }
}

/// Check if we have enough disk space
pub fn check_disk_space(path: &Path, required_bytes: u64) -> Result<()> {
    let (available, _) = get_disk_space(path)?;
    
    if available < required_bytes {
        return Err(MkisoError::NotEnoughSpace(format!(
            "Not enough disk space: need {} bytes, have {} bytes",
            required_bytes, available
        )));
    }
    
    Ok(())
}

/// Create a temporary directory with a specific prefix
pub fn create_temp_dir(prefix: &str) -> Result<tempfile::TempDir> {
    tempfile::Builder::new()
        .prefix(prefix)
        .tempdir()
        .map_err(|e| MkisoError::Io(e))
}

/// Format bytes as human readable string
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB"];
    let mut size = bytes as f64;
    let mut unit_index = 0;
    
    while size >= 1024.0 && unit_index < UNITS.len() - 1 {
        size /= 1024.0;
        unit_index += 1;
    }
    
    if unit_index == 0 {
        format!("{} {}", bytes, UNITS[unit_index])
    } else {
        format!("{:.2} {}", size, UNITS[unit_index])
    }
}

/// Parse package specification (name, name-version, name-version-rev)
pub fn parse_package_spec(spec: &str) -> (String, Option<String>, Option<u32>) {
    // Format: name-version-revision or name-version or name
    let parts: Vec<&str> = spec.split('-').collect();
    
    if parts.len() >= 3 {
        // Try to parse last part as revision
        if let Ok(rev) = parts[parts.len() - 1].parse::<u32>() {
            let version = parts[parts.len() - 2].to_string();
            let name = parts[..parts.len() - 2].join("-");
            return (name, Some(version), Some(rev));
        }
    }
    
    if parts.len() >= 2 {
        let version = parts[parts.len() - 1].to_string();
        let name = parts[..parts.len() - 1].join("-");
        return (name, Some(version), None);
    }
    
    (spec.to_string(), None, None)
}

/// Get the system architecture
pub fn get_system_arch() -> String {
    std::env::consts::ARCH.to_string()
}

/// Check if running as root
pub fn is_root() -> bool {
    #[cfg(unix)]
    {
        unsafe { libc::getuid() == 0 }
    }
    #[cfg(windows)]
    {
        // On Windows, check for admin rights
        false // Simplified
    }
}

/// Ensure running as root
pub fn require_root() -> Result<()> {
    if !is_root() {
        return Err(MkisoError::PermissionDenied(
            "This operation requires root privileges".to_string()
        ));
    }
    Ok(())
}

/// Read a file to string
pub fn read_to_string(path: &Path) -> Result<String> {
    fs::read_to_string(path)
        .with_context(|| format!("Failed to read file: {}", path.display()))
}

/// Write string to file atomically
pub fn write_atomic(path: &Path, content: &str) -> Result<()> {
    use atomicwrites::{AtomicFile, AllowOverwrite};
    
    let af = AtomicFile::new(path, AllowOverwrite);
    af.write(|f| {
        f.write_all(content.as_bytes())
            .map_err(|e| MkisoError::Io(e))
    })?;
    
    Ok(())
}

/// Find executable in PATH
pub fn find_executable(name: &str) -> Option<PathBuf> {
    std::env::var("PATH").ok().and_then(|path| {
        std::env::split_paths(&path).find_map(|dir| {
            let full = dir.join(name);
            if full.is_file() {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    if let Ok(metadata) = full.metadata() {
                        let mode = metadata.permissions().mode();
                        if mode & 0o111 != 0 {
                            return Some(full);
                        }
                    }
                }
                #[cfg(windows)]
                {
                    if full.extension().map_or(false, |e| e == "exe") {
                        return Some(full);
                    }
                }
            }
            None
        })
    })
}

/// Validate architecture string
pub fn validate_arch(arch: &str) -> Result<()> {
    let valid_archs = ["x86_64", "x86_64-musl", "aarch64", "armv7", "armv6", "i686", "riscv64"];
    if !valid_archs.contains(&arch) {
        return Err(MkisoError::InvalidArchitecture(format!(
            "Invalid architecture: {}. Valid: {}",
            arch,
            valid_archs.join(", ")
        )));
    }
    Ok(())
}

/// Get current timestamp as ISO 8601 string
pub fn current_timestamp() -> String {
    chrono::Utc::now().to_rfc3339()
}

/// Get current timestamp as Unix epoch
pub fn current_timestamp_unix() -> i64 {
    chrono::Utc::now().timestamp()
}