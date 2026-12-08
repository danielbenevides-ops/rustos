//! Utility functions

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use crate::{Error, Result};

/// Check if a command exists in PATH
pub fn command_exists(cmd: &str) -> bool {
    Command::new("which")
        .arg(cmd)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Get the output of a command
pub fn command_output(cmd: &str, args: &[&str]) -> Result<String> {
    let output = Command::new(cmd)
        .args(args)
        .output()
        .map_err(|e| Error::Io(e))?;
    
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        Err(Error::Io(std::io::Error::new(
            std::io::ErrorKind::Other,
            format!("Command failed: {} {}", cmd, args.join(" ")),
        )))
    }
}

/// Find a binary in PATH or specified directories
pub fn find_binary(name: &str, extra_dirs: &[PathBuf]) -> Option<PathBuf> {
    // Check extra directories first
    for dir in extra_dirs {
        let path = dir.join(name);
        if path.exists() {
            return Some(path);
        }
    }

    // Check PATH
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in path_var.split(':') {
            let path = Path::new(dir).join(name);
            if path.exists() {
                return Some(path);
            }
        }
    }

    // Common locations
    let common_dirs = [
        "/usr/bin",
        "/bin",
        "/usr/sbin",
        "/sbin",
        "/usr/local/bin",
        "/usr/local/sbin",
    ];
    for dir in &common_dirs {
        let path = Path::new(dir).join(name);
        if path.exists() {
            return Some(path);
        }
    }

    None
}

/// Copy file with metadata preservation
pub fn copy_file_with_metadata(src: &Path, dst: &Path, preserve: bool) -> Result<()> {
    fs::copy(src, dst)?;

    if preserve {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let metadata = fs::metadata(src)?;
            let mut perms = fs::metadata(dst)?.permissions();
            perms.set_mode(metadata.mode());
            fs::set_permissions(dst, perms)?;
            
            // Try to preserve ownership (requires root)
            let _ = nix::unistd::chown(dst, nix::unistd::Uid::from_raw(metadata.uid()), nix::unistd::Gid::from_raw(metadata.gid()));
        }
    }

    Ok(())
}

/// Create directory parents if they don't exist
pub fn ensure_dir(path: &Path) -> Result<()> {
    if !path.exists() {
        fs::create_dir_all(path)?;
    }
    Ok(())
}

/// Read kernel command line
pub fn read_kernel_cmdline() -> Result<String> {
    let content = fs::read_to_string("/proc/cmdline")?;
    Ok(content.trim().to_string())
}

/// Parse kernel command line into key-value pairs
pub fn parse_kernel_cmdline(cmdline: &str) -> HashMap<String, Option<String>> {
    let mut params = HashMap::new();
    for param in cmdline.split_whitespace() {
        if let Some((key, value)) = param.split_once('=') {
            params.insert(key.to_string(), Some(value.to_string()));
        } else {
            params.insert(param.to_string(), None);
        }
    }
    params
}

/// Get kernel version from uname
pub fn get_kernel_version() -> Result<String> {
    command_output("uname", &["-r"])
}

/// Check if running as root
pub fn is_root() -> bool {
    #[cfg(unix)]
    {
        unsafe { libc::geteuid() == 0 }
    }
    #[cfg(windows)]
    {
        false
    }
}

/// Get current user ID
pub fn get_uid() -> u32 {
    #[cfg(unix)]
    {
        unsafe { libc::geteuid() }
    }
    #[cfg(windows)]
    {
        0
    }
}

/// Get current group ID
pub fn get_gid() -> u32 {
    #[cfg(unix)]
    {
        unsafe { libc::getegid() }
    }
    #[cfg(windows)]
    {
        0
    }
}

/// Format bytes as human readable string
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KiB", "MiB", "GiB", "TiB"];
    let mut size = bytes as f64;
    let mut unit = 0;
    
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    
    if unit == 0 {
        format!("{} {}", bytes, UNITS[unit])
    } else {
        format!("{:.1} {}", size, UNITS[unit])
    }
}

/// Calculate SHA256 hash of a file
pub fn sha256_file(path: &Path) -> Result<String> {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    let mut file = fs::File::open(path)?;
    io::copy(&mut file, &mut hasher)?;
    Ok(format!("{:x}", hasher.finalize()))
}

/// Calculate BLAKE3 hash of a file
pub fn blake3_file(path: &Path) -> Result<String> {
    use blake3::Hasher;
    let mut hasher = Hasher::new();
    let mut file = fs::File::open(path)?;
    io::copy(&mut file, &mut hasher)?;
    Ok(hasher.finalize().to_hex().to_string())
}

use std::collections::HashMap;
use std::io;