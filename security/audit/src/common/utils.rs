use std::path::Path;
use std::process::Command;
use sysinfo::System;

/// Read a file safely, returning None if not found or unreadable
pub fn read_file_safe(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

/// Read a file as bytes safely
pub fn read_file_bytes(path: &Path) -> Option<Vec<u8>> {
    std::fs::read(path).ok()
}

/// Execute a command and return stdout
pub fn run_command(cmd: &str, args: &[&str]) -> Option<String> {
    Command::new(cmd)
        .args(args)
        .output()
        .ok()
        .and_then(|output| {
            if output.status.success() {
                String::from_utf8(output.stdout).ok()
            } else {
                None
            }
        })
}

/// Execute a command and return (stdout, stderr, success)
pub fn run_command_full(cmd: &str, args: &[&str]) -> Option<(String, String, bool)> {
    Command::new(cmd)
        .args(args)
        .output()
        .ok()
        .map(|output| (
            String::from_utf8_lossy(&output.stdout).to_string(),
            String::from_utf8_lossy(&output.stderr).to_string(),
            output.status.success(),
        ))
}

/// Check if a command exists in PATH
pub fn command_exists(cmd: &str) -> bool {
    which::which(cmd).is_ok()
}

/// Get kernel version
pub fn get_kernel_version() -> String {
    run_command("uname", &["-r"])
        .unwrap_or_else(|| "unknown".to_string())
        .trim()
        .to_string()
}

/// Get kernel config if available
pub fn get_kernel_config() -> Option<std::collections::HashMap<String, String>> {
    let kernel_version = get_kernel_version();
    let paths = [
        "/proc/config.gz",
        &format!("/boot/config-{}", kernel_version),
        "/boot/config",
    ];

    for path in &paths {
        if let Some(content) = read_kernel_config(path) {
            return Some(content);
        }
    }
    None
}

/// Read kernel config from file (handles .gz)
fn read_kernel_config(path: &str) -> Option<std::collections::HashMap<String, String>> {
    let content = if path.ends_with(".gz") {
        use flate2::read::GzDecoder;
        use std::io::Read;
        let file = std::fs::File::open(path).ok()?;
        let mut decoder = GzDecoder::new(file);
        let mut content = String::new();
        decoder.read_to_string(&mut content).ok()?;
        content
    } else {
        std::fs::read_to_string(path).ok()?
    };

    let mut config = std::collections::HashMap::new();
    for line in content.lines() {
        let line = line.trim();
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            config.insert(key.trim().to_string(), value.trim().to_string());
        }
    }
    Some(config)
}

/// Get kernel command line
pub fn get_kernel_cmdline() -> Option<String> {
    read_file_safe(Path::new("/proc/cmdline"))
        .map(|s| s.trim().to_string())
}

/// Check if running as root/admin
#[cfg(target_os = "windows")]
pub fn is_root() -> bool {
    // On Windows, check for admin privileges using a simpler approach
    use std::process::Command;
    Command::new("net")
        .args(["session"])
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

#[cfg(target_os = "linux")]
pub fn is_root() -> bool {
    unsafe { libc::geteuid() == 0 }
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
pub fn is_root() -> bool {
    false
}

/// Get OS information
pub fn get_os_info() -> super::types::OsInfo {
    let mut sys = System::new_all();
    sys.refresh_all();

    let distro = System::distribution_id();
    let distribution = if distro.is_empty() { None } else { Some(distro) };
    
    super::types::OsInfo {
        name: System::name().unwrap_or_else(|| "unknown".to_string()),
        version: System::os_version().unwrap_or_else(|| "unknown".to_string()),
        arch: std::env::consts::ARCH.to_string(),
        distribution,
    }
}

/// Check if a kernel config option is enabled
pub fn is_kernel_config_enabled(config: &std::collections::HashMap<String, String>, key: &str) -> bool {
    config.get(key).map(|v| v == "y").unwrap_or(false)
}

/// Check if a kernel config option is set (y or m)
pub fn is_kernel_config_set(config: &std::collections::HashMap<String, String>, key: &str) -> bool {
    config.get(key).map(|v| v == "y" || v == "m").unwrap_or(false)
}

/// Parse version string into comparable parts
pub fn parse_version(version: &str) -> Vec<u32> {
    version
        .split('.')
        .filter_map(|part| {
            part.chars()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse()
                .ok()
        })
        .collect()
}

/// Compare version strings
pub fn version_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let a_parts = parse_version(a);
    let b_parts = parse_version(b);
    
    for (a_part, b_part) in a_parts.iter().zip(b_parts.iter()) {
        match a_part.cmp(b_part) {
            std::cmp::Ordering::Equal => continue,
            other => return other,
        }
    }
    a_parts.len().cmp(&b_parts.len())
}

/// Get CPU information
pub fn get_cpu_info() -> Vec<String> {
    let mut sys = System::new_all();
    sys.refresh_cpu();
    sys.cpus()
        .iter()
        .map(|cpu| cpu.brand().to_string())
        .collect()
}

/// Check if a file has a specific capability
#[cfg(target_os = "linux")]
pub fn file_has_capability(path: &Path, cap: &str) -> bool {
    use std::os::unix::fs::MetadataExt;
    if let Ok(metadata) = path.metadata() {
        // This is a simplified check - real implementation would use libcap
        false
    } else {
        false
    }
}

#[cfg(not(target_os = "linux"))]
pub fn file_has_capability(_path: &Path, _cap: &str) -> bool {
    false
}

/// Get mounted filesystems (Linux only)
#[cfg(target_os = "linux")]
pub fn get_mounts() -> Vec<MountInfo> {
    let content = read_file_safe(Path::new("/proc/mounts")).unwrap_or_default();
    content
        .lines()
        .filter_map(|line| {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 4 {
                Some(MountInfo {
                    device: parts[0].to_string(),
                    mount_point: parts[1].to_string(),
                    fs_type: parts[2].to_string(),
                    options: parts[3].to_string(),
                })
            } else {
                None
            }
        })
        .collect()
}

#[cfg(not(target_os = "linux"))]
pub fn get_mounts() -> Vec<MountInfo> {
    Vec::new()
}

#[derive(Debug, Clone)]
pub struct MountInfo {
    pub device: String,
    pub mount_point: String,
    pub fs_type: String,
    pub options: String,
}

/// Check if a path is mounted with an option
pub fn is_mounted_with_option(mount_point: &str, option: &str) -> bool {
    get_mounts()
        .iter()
        .find(|m| m.mount_point == mount_point)
        .map(|m| m.options.split(',').any(|o| o == option))
        .unwrap_or(false)
}

/// Format bytes as human readable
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

/// Calculate SHA256 hash of a file
pub fn sha256_file(path: &Path) -> Option<String> {
    use sha2::{Digest, Sha256};
    let mut file = std::fs::File::open(path).ok()?;
    let mut hasher = Sha256::new();
    std::io::copy(&mut file, &mut hasher).ok()?;
    Some(format!("{:x}", hasher.finalize()))
}