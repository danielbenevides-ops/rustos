//! Utility functions for runit

use std::path::{Path, PathBuf};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use chrono::{DateTime, Utc, Local};
use tracing::{debug, warn};
use crate::{Error, Result};

/// Check if running as root
pub fn is_root() -> bool {
    #[cfg(unix)]
    {
        unsafe { libc::getuid() == 0 }
    }
    #[cfg(not(unix))]
    {
        false
    }
}

/// Get current user name
pub fn current_user() -> Result<String> {
    #[cfg(unix)]
    {
        let uid = unsafe { libc::getuid() };
        if let Some(user) = nix::unistd::User::from_uid(nix::unistd::Uid::from_raw(uid))? {
            Ok(user.name)
        } else {
            Err(Error::Other("Unknown user".to_string()))
        }
    }
    #[cfg(not(unix))]
    {
        Ok("unknown".to_string())
    }
}

/// Get current group name
pub fn current_group() -> Result<String> {
    #[cfg(unix)]
    {
        let gid = unsafe { libc::getgid() };
        if let Some(group) = nix::unistd::Group::from_gid(nix::unistd::Gid::from_raw(gid))? {
            Ok(group.name)
        } else {
            Err(Error::Other("Unknown group".to_string()))
        }
    }
    #[cfg(not(unix))]
    {
        Ok("unknown".to_string())
    }
}

/// Resolve user to UID
pub fn resolve_user(user: &str) -> Result<u32> {
    #[cfg(unix)]
    {
        if let Ok(uid) = user.parse::<u32>() {
            return Ok(uid);
        }
        if let Some(u) = nix::unistd::User::from_name(user)? {
            Ok(u.uid.as_raw())
        } else {
            Err(Error::Other(format!("User not found: {}", user)))
        }
    }
    #[cfg(not(unix))]
    {
        Err(Error::Other("User resolution not supported".to_string()))
    }
}

/// Resolve group to GID
pub fn resolve_group(group: &str) -> Result<u32> {
    #[cfg(unix)]
    {
        if let Ok(gid) = group.parse::<u32>() {
            return Ok(gid);
        }
        if let Some(g) = nix::unistd::Group::from_name(group)? {
            Ok(g.gid.as_raw())
        } else {
            Err(Error::Other(format!("Group not found: {}", group)))
        }
    }
    #[cfg(not(unix))]
    {
        Err(Error::Other("Group resolution not supported".to_string()))
    }
}

/// Get supplementary groups for user
pub fn get_supplementary_groups(user: &str) -> Result<Vec<u32>> {
    #[cfg(unix)]
    {
        let uid = resolve_user(user)?;
        let groups = nix::unistd::getgroups()?;
        Ok(groups.iter().map(|g| g.as_raw()).collect())
    }
    #[cfg(not(unix))]
    {
        Ok(vec![])
    }
}

/// Daemonize the current process
pub fn daemonize() -> Result<()> {
    #[cfg(unix)]
    {
        // Fork and exit parent
        match unsafe { libc::fork() } {
            -1 => return Err(Error::Io(std::io::Error::last_os_error())),
            0 => {} // Child continues
            _ => std::process::exit(0), // Parent exits
        }

        // Create new session
        if unsafe { libc::setsid() } == -1 {
            return Err(Error::Io(std::io::Error::last_os_error()));
        }

        // Fork again to prevent acquiring controlling terminal
        match unsafe { libc::fork() } {
            -1 => return Err(Error::Io(std::io::Error::last_os_error())),
            0 => {} // Child continues
            _ => std::process::exit(0), // Parent exits
        }

        // Change to root directory
        std::env::set_current_dir("/")?;

        // Reset file mode creation mask
        unsafe { libc::umask(0) };

        // Close standard file descriptors
        for fd in 0..3 {
            unsafe { libc::close(fd) };
        }

        // Reopen stdin/stdout/stderr to /dev/null
        let devnull = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open("/dev/null")?;
        let devnull_fd = devnull.as_raw_fd();
        
        for fd in 0..3 {
            if devnull_fd != fd {
                unsafe { libc::dup2(devnull_fd, fd) };
            }
        }

        Ok(())
    }
    #[cfg(not(unix))]
    {
        Err(Error::Other("Daemonize not supported on this platform".to_string()))
    }
}

/// Write PID file
pub fn write_pid_file(path: &Path) -> Result<()> {
    let pid = std::process::id();
    let content = format!("{}\n", pid);
    fs::write(path, content)?;
    
    // Set permissions
    #[cfg(unix)]
    {
        let mut perms = fs::metadata(path)?.permissions();
        perms.set_mode(0o644);
        fs::set_permissions(path, perms)?;
    }
    Ok(())
}

/// Read PID file
pub fn read_pid_file(path: &Path) -> Result<Option<u32>> {
    if !path.exists() {
        return Ok(None);
    }
    let content = fs::read_to_string(path)?;
    let pid = content.trim().parse::<u32>()?;
    Ok(Some(pid))
}

/// Remove PID file
pub fn remove_pid_file(path: &Path) -> Result<()> {
    if path.exists() {
        fs::remove_file(path)?;
    }
    Ok(())
}

/// Check if process is running
pub fn is_process_running(pid: u32) -> bool {
    #[cfg(unix)]
    {
        // Send signal 0 to check existence
        unsafe { libc::kill(pid as i32, 0) == 0 }
    }
    #[cfg(not(unix))]
    {
        false
    }
}

/// Get process start time
pub fn process_start_time(pid: u32) -> Result<Option<DateTime<Utc>>> {
    #[cfg(unix)]
    {
        let stat_path = format!("/proc/{}/stat", pid);
        if let Ok(content) = fs::read_to_string(&stat_path) {
            let fields: Vec<&str> = content.split_whitespace().collect();
            if fields.len() > 21 {
                if let Ok(starttime) = fields[21].parse::<u64>() {
                    // Get system boot time
                    let uptime_content = fs::read_to_string("/proc/uptime")?;
                    let uptime_secs: f64 = uptime_content.split_whitespace().next()
                        .unwrap_or("0").parse().unwrap_or(0.0);
                    
                    let hertz = unsafe { libc::sysconf(libc::_SC_CLK_TCK) } as f64;
                    let start_time_secs = starttime as f64 / hertz;
                    let boot_time = SystemTime::now() - Duration::from_secs_f64(uptime_secs);
                    let process_start = boot_time + Duration::from_secs_f64(start_time_secs);
                    
                    let datetime: DateTime<Utc> = process_start.into();
                    return Ok(Some(datetime));
                }
            }
        }
        Ok(None)
    }
    #[cfg(not(unix))]
    {
        Ok(None)
    }
}

/// Get process memory usage
pub fn process_memory(pid: u32) -> Result<Option<u64>> {
    #[cfg(unix)]
    {
        let status_path = format!("/proc/{}/status", pid);
        if let Ok(content) = fs::read_to_string(&status_path) {
            for line in content.lines() {
                if line.starts_with("VmRSS:") {
                    let parts: Vec<&str> = line.split_whitespace().collect();
                    if parts.len() >= 2 {
                        if let Ok(kb) = parts[1].parse::<u64>() {
                            return Ok(Some(kb * 1024));
                        }
                    }
                }
            }
        }
        Ok(None)
    }
    #[cfg(not(unix))]
    {
        Ok(None)
    }
}

/// Get process CPU usage
pub fn process_cpu(pid: u32) -> Result<Option<f64>> {
    #[cfg(unix)]
    {
        let stat_path = format!("/proc/{}/stat", pid);
        if let Ok(content) = fs::read_to_string(&stat_path) {
            let fields: Vec<&str> = content.split_whitespace().collect();
            if fields.len() > 16 {
                let utime: u64 = fields[13].parse().unwrap_or(0);
                let stime: u64 = fields[14].parse().unwrap_or(0);
                let total_time = utime + stime;
                
                let hertz = unsafe { libc::sysconf(libc::_SC_CLK_TCK) } as f64;
                let cpu_seconds = total_time as f64 / hertz;
                
                let uptime_content = fs::read_to_string("/proc/uptime")?;
                let uptime_secs: f64 = uptime_content.split_whitespace().next()
                    .unwrap_or("0").parse().unwrap_or(0.0);
                
                if uptime_secs > 0.0 {
                    let cpu_percent = (cpu_seconds / uptime_secs) * 100.0;
                    return Ok(Some(cpu_percent));
                }
            }
        }
        Ok(None)
    }
    #[cfg(not(unix))]
    {
        Ok(None)
    }
}

/// Get process file descriptors
pub fn process_fds(pid: u32) -> Result<Option<u32>> {
    #[cfg(unix)]
    {
        let fd_path = format!("/proc/{}/fd", pid);
        if let Ok(entries) = fs::read_dir(&fd_path) {
            let count = entries.count() as u32;
            return Ok(Some(count));
        }
        Ok(None)
    }
    #[cfg(not(unix))]
    {
        Ok(None)
    }
}

/// Format duration as human-readable string
pub fn format_duration(duration: Duration) -> String {
    let secs = duration.as_secs();
    if secs < 60 {
        format!("{}s", secs)
    } else if secs < 3600 {
        format!("{}m{}s", secs / 60, secs % 60)
    } else if secs < 86400 {
        format!("{}h{}m", secs / 3600, (secs % 3600) / 60)
    } else {
        format!("{}d{}h", secs / 86400, (secs % 86400) / 3600)
    }
}

/// Format bytes as human-readable string
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB", "PB"];
    let mut size = bytes as f64;
    let mut unit_idx = 0;
    
    while size >= 1024.0 && unit_idx < UNITS.len() - 1 {
        size /= 1024.0;
        unit_idx += 1;
    }
    
    if unit_idx == 0 {
        format!("{} {}", bytes, UNITS[unit_idx])
    } else {
        format!("{:.2} {}", size, UNITS[unit_idx])
    }
}

/// Parse human-readable duration
pub fn parse_duration(s: &str) -> Result<Duration> {
    let s = s.trim();
    if s.is_empty() {
        return Err(Error::Other("Empty duration".to_string()));
    }

    let (num_str, unit) = if s.ends_with('s') || s.ends_with('m') || s.ends_with('h') || s.ends_with('d') {
        let unit = s.chars().last().unwrap();
        let num = &s[..s.len()-1];
        (num, unit)
    } else {
        (s, 's')
    };

    let num: u64 = num_str.parse()
        .map_err(|_| Error::Other(format!("Invalid duration number: {}", num_str)))?;

    let duration = match unit {
        's' => Duration::from_secs(num),
        'm' => Duration::from_secs(num * 60),
        'h' => Duration::from_secs(num * 3600),
        'd' => Duration::from_secs(num * 86400),
        _ => return Err(Error::Other(format!("Invalid duration unit: {}", unit))),
    };

    Ok(duration)
}

/// Parse human-readable byte size
pub fn parse_bytes(s: &str) -> Result<u64> {
    let s = s.trim().to_uppercase();
    if s.is_empty() {
        return Err(Error::Other("Empty size".to_string()));
    }

    let (num_str, unit) = if s.ends_with("KB") || s.ends_with("MB") || s.ends_with("GB") || s.ends_with("TB") || s.ends_with("PB") {
        let unit = &s[s.len()-2..];
        let num = &s[..s.len()-2];
        (num, unit)
    } else if s.ends_with('B') || s.ends_with('K') || s.ends_with('M') || s.ends_with('G') || s.ends_with('T') || s.ends_with('P') {
        let unit = &s[s.len()-1..];
        let num = &s[..s.len()-1];
        (num, unit)
    } else {
        (s.as_str(), "B")
    };

    let num: f64 = num_str.parse()
        .map_err(|_| Error::Other(format!("Invalid size number: {}", num_str)))?;

    let multiplier = match unit {
        "B" => 1.0,
        "K" | "KB" => 1024.0,
        "M" | "MB" => 1024.0 * 1024.0,
        "G" | "GB" => 1024.0 * 1024.0 * 1024.0,
        "T" | "TB" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        "P" | "PB" => 1024.0 * 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => return Err(Error::Other(format!("Invalid size unit: {}", unit))),
    };

    Ok((num * multiplier) as u64)
}

/// Ensure directory exists with permissions
pub fn ensure_dir(path: &Path, mode: u32) -> Result<()> {
    if !path.exists() {
        fs::create_dir_all(path)?;
    }
    #[cfg(unix)]
    {
        let mut perms = fs::metadata(path)?.permissions();
        perms.set_mode(mode);
        fs::set_permissions(path, perms)?;
    }
    Ok(())
}

/// Atomic write to file
pub fn atomic_write(path: &Path, content: &[u8]) -> Result<()> {
    let tmp_path = path.with_extension("tmp");
    fs::write(&tmp_path, content)?;
    fs::rename(&tmp_path, path)?;
    Ok(())
}

/// Read lines from file
pub fn read_lines(path: &Path) -> Result<Vec<String>> {
    let content = fs::read_to_string(path)?;
    Ok(content.lines().map(|s| s.to_string()).collect())
}

/// Find executable in PATH
pub fn find_executable(name: &str) -> Option<PathBuf> {
    if Path::new(name).is_absolute() {
        if Path::new(name).exists() {
            return Some(PathBuf::from(name));
        }
        return None;
    }

    std::env::var("PATH").ok()?.split(':').find_map(|dir| {
        let path = Path::new(dir).join(name);
        if path.exists() && is_executable(&path) {
            Some(path)
        } else {
            None
        }
    })
}

/// Check if file is executable
pub fn is_executable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        fs::metadata(path).map(|m| m.mode() & 0o111 != 0).unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        path.extension().map_or(false, |ext| {
            matches!(ext.to_str().unwrap_or(""), "exe" | "bat" | "cmd" | "com")
        })
    }
}

/// Get system uptime
pub fn system_uptime() -> Result<Duration> {
    #[cfg(unix)]
    {
        let content = fs::read_to_string("/proc/uptime")?;
        let secs: f64 = content.split_whitespace().next()
            .unwrap_or("0").parse().unwrap_or(0.0);
        Ok(Duration::from_secs_f64(secs))
    }
    #[cfg(not(unix))]
    {
        Ok(Duration::from_secs(0))
    }
}

/// Get boot time
pub fn boot_time() -> Result<DateTime<Utc>> {
    let uptime = system_uptime()?;
    let now = SystemTime::now();
    let boot = now - uptime;
    Ok(boot.into())
}

/// Check if running in container
pub fn in_container() -> bool {
    Path::new("/.dockerenv").exists() || 
    fs::read_to_string("/proc/1/cgroup").map(|c| c.contains("docker")).unwrap_or(false) ||
    fs::read_to_string("/proc/self/cgroup").map(|c| c.contains("docker")).unwrap_or(false)
}

/// Get container ID if running in container
pub fn container_id() -> Option<String> {
    fs::read_to_string("/proc/self/cgroup").ok()?.lines().find_map(|line| {
        if line.contains("docker") {
            line.split('/').last().map(|s| s.to_string())
        } else {
            None
        }
    })
}

/// Safe string to PathBuf conversion
pub fn safe_path(s: &str) -> Result<PathBuf> {
    if s.contains("..") || s.starts_with('/') {
        return Err(Error::Other("Unsafe path".to_string()));
    }
    Ok(PathBuf::from(s))
}

/// Generate random string
pub fn random_string(len: usize) -> String {
    use rand::Rng;
    const CHARSET: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    let mut rng = rand::thread_rng();
    (0..len).map(|_| CHARSET[rng.gen_range(0..CHARSET.len())] as char).collect()
}

/// File lock for coordination
pub struct FileLock {
    path: PathBuf,
    file: Option<fs::File>,
}

impl FileLock {
    /// Create a new file lock
    pub fn new(path: PathBuf) -> Self {
        Self { path, file: None }
    }

    /// Acquire lock (blocking)
    pub fn lock(&mut self) -> Result<()> {
        let file = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .open(&self.path)?;
        
        #[cfg(unix)]
        {
            use std::os::unix::fs::FileExt;
            nix::fcntl::flock(file.as_raw_fd(), nix::fcntl::FlockArg::LockExclusive)?;
        }
        
        self.file = Some(file);
        Ok(())
    }

    /// Try to acquire lock (non-blocking)
    pub fn try_lock(&mut self) -> Result<bool> {
        let file = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .open(&self.path)?;
        
        #[cfg(unix)]
        {
            match nix::fcntl::flock(file.as_raw_fd(), nix::fcntl::FlockArg::LockExclusiveNonblock) {
                Ok(_) => {
                    self.file = Some(file);
                    Ok(true)
                }
                Err(nix::Error::EWOULDBLOCK) => Ok(false),
                Err(e) => Err(Error::from(e)),
            }
        }
        #[cfg(not(unix))]
        {
            self.file = Some(file);
            Ok(true)
        }
    }

    /// Release lock
    pub fn unlock(&mut self) -> Result<()> {
        if let Some(file) = self.file.take() {
            #[cfg(unix)]
            {
                nix::fcntl::flock(file.as_raw_fd(), nix::fcntl::FlockArg::Unlock)?;
            }
        }
        Ok(())
    }
}

impl Drop for FileLock {
    fn drop(&mut self) {
        let _ = self.unlock();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_format_duration() {
        assert_eq!(format_duration(Duration::from_secs(30)), "30s");
        assert_eq!(format_duration(Duration::from_secs(90)), "1m30s");
        assert_eq!(format_duration(Duration::from_secs(3661)), "1h1m");
        assert_eq!(format_duration(Duration::from_secs(90061)), "1d1h");
    }

    #[test]
    fn test_format_bytes() {
        assert_eq!(format_bytes(500), "500 B");
        assert_eq!(format_bytes(1024), "1.00 KB");
        assert_eq!(format_bytes(1024 * 1024), "1.00 MB");
        assert_eq!(format_bytes(1024 * 1024 * 1024), "1.00 GB");
    }

    #[test]
    fn test_parse_duration() {
        assert_eq!(parse_duration("30s").unwrap(), Duration::from_secs(30));
        assert_eq!(parse_duration("5m").unwrap(), Duration::from_secs(300));
        assert_eq!(parse_duration("2h").unwrap(), Duration::from_secs(7200));
        assert_eq!(parse_duration("1d").unwrap(), Duration::from_secs(86400));
        assert!(parse_duration("invalid").is_err());
    }

    #[test]
    fn test_parse_bytes() {
        assert_eq!(parse_bytes("500B").unwrap(), 500);
        assert_eq!(parse_bytes("1KB").unwrap(), 1024);
        assert_eq!(parse_bytes("1MB").unwrap(), 1024 * 1024);
        assert_eq!(parse_bytes("1GB").unwrap(), 1024 * 1024 * 1024);
        assert!(parse_bytes("invalid").is_err());
    }

    #[test]
    fn test_atomic_write() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("test.txt");
        
        atomic_write(&file, b"hello").unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"hello");
        
        atomic_write(&file, b"world").unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"world");
    }

    #[test]
    fn test_file_lock() {
        let dir = tempdir().unwrap();
        let lock_path = dir.path().join("lock");
        
        let mut lock1 = FileLock::new(lock_path.clone());
        lock1.lock().unwrap();
        
        let mut lock2 = FileLock::new(lock_path);
        assert!(!lock2.try_lock().unwrap());
        
        lock1.unlock().unwrap();
        assert!(lock2.try_lock().unwrap());
    }
}