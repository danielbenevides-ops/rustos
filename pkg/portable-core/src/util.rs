//! Utility types and functions.

use std::fmt;
use std::fs;
use std::io;
#[cfg(unix)]
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use crate::{Error, Result};
use serde::{Serialize, Deserialize};

/// Human-readable byte size
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ByteSize(pub u64);

impl ByteSize {
    pub fn new(bytes: u64) -> Self {
        Self(bytes)
    }

    pub fn bytes(&self) -> u64 {
        self.0
    }

    pub fn kib(&self) -> f64 {
        self.0 as f64 / 1024.0
    }

    pub fn mib(&self) -> f64 {
        self.0 as f64 / (1024.0 * 1024.0)
    }

    pub fn gib(&self) -> f64 {
        self.0 as f64 / (1024.0 * 1024.0 * 1024.0)
    }

    pub fn tib(&self) -> f64 {
        self.0 as f64 / (1024.0 * 1024.0 * 1024.0 * 1024.0)
    }
}

impl fmt::Display for ByteSize {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const UNITS: &[&str] = &["B", "KiB", "MiB", "GiB", "TiB", "PiB"];
        let mut size = self.0 as f64;
        let mut unit_idx = 0;
        
        while size >= 1024.0 && unit_idx < UNITS.len() - 1 {
            size /= 1024.0;
            unit_idx += 1;
        }
        
        if unit_idx == 0 {
            write!(f, "{} {}", self.0, UNITS[unit_idx])
        } else {
            write!(f, "{:.2} {}", size, UNITS[unit_idx])
        }
    }
}

impl From<u64> for ByteSize {
    fn from(bytes: u64) -> Self {
        Self::new(bytes)
    }
}

impl From<usize> for ByteSize {
    fn from(bytes: usize) -> Self {
        Self::new(bytes as u64)
    }
}

/// Progress reporter
pub trait ProgressReporter: Send + Sync {
    fn set_total(&self, total: u64);
    fn increment(&self, delta: u64);
    fn set_message(&self, message: String);
    fn finish(&self, success: bool);
}

/// Simple progress bar
pub struct ProgressBar {
    total: u64,
    current: u64,
    message: String,
    start_time: std::time::Instant,
}

impl ProgressBar {
    pub fn new(total: u64) -> Self {
        Self {
            total,
            current: 0,
            message: String::new(),
            start_time: std::time::Instant::now(),
        }
    }

    pub fn with_message(mut self, message: String) -> Self {
        self.message = message;
        self
    }
}

impl ProgressReporter for ProgressBar {
    fn set_total(&self, total: u64) {
        // Would need interior mutability for real implementation
    }

    fn increment(&self, delta: u64) {
        // Would need interior mutability
    }

    fn set_message(&self, message: String) {
        // Would need interior mutability
    }

    fn finish(&self, success: bool) {
        if success {
            println!("✓ {}", self.message);
        } else {
            println!("✗ {}", self.message);
        }
    }
}

/// Temporary directory that cleans up on drop
pub struct TempDir {
    path: PathBuf,
    keep: bool,
}

impl TempDir {
    pub fn new() -> Result<Self> {
        let path = std::env::temp_dir().join(format!("portable-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&path)?;
        Ok(Self { path, keep: false })
    }

    pub fn new_in(dir: &Path) -> Result<Self> {
        let path = dir.join(format!("portable-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&path)?;
        Ok(Self { path, keep: false })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn keep(mut self) -> PathBuf {
        self.keep = true;
        std::mem::take(&mut self.path)
    }

    pub fn close(self) -> Result<()> {
        if !self.keep {
            fs::remove_dir_all(&self.path)?;
        }
        Ok(())
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        if !self.keep {
            let _ = fs::remove_dir_all(&self.path);
        }
    }
}

/// Atomic write - write to temp file then rename
pub struct AtomicWrite {
    target: PathBuf,
    temp: PathBuf,
}

impl AtomicWrite {
    pub fn new(target: &Path) -> Result<Self> {
        let temp = target.with_extension("tmp");
        Ok(Self {
            target: target.to_path_buf(),
            temp,
        })
    }

    pub fn write(&self, data: &[u8]) -> Result<()> {
        fs::write(&self.temp, data)?;
        fs::rename(&self.temp, &self.target)?;
        Ok(())
    }

    pub fn write_string(&self, data: &str) -> Result<()> {
        fs::write(&self.temp, data)?;
        fs::rename(&self.temp, &self.target)?;
        Ok(())
    }

    pub async fn write_async(&self, data: &[u8]) -> Result<()> {
        tokio::fs::write(&self.temp, data).await?;
        tokio::fs::rename(&self.temp, &self.target).await?;
        Ok(())
    }
}

/// File lock for coordination
pub struct FileLock {
    file: fs::File,
    path: PathBuf,
}

impl FileLock {
    pub fn lock(path: &Path) -> Result<Self> {
        let file = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .open(path)?;
        
        // Try to lock
        #[cfg(unix)]
        {
            use fs2::FileExt;
            file.lock_exclusive()
                .map_err(|e| Error::Lock(format!("Failed to lock {}: {}", path.display(), e)))?;
        }
        
        Ok(Self {
            file,
            path: path.to_path_buf(),
        })
    }

    pub fn try_lock(path: &Path) -> Result<Option<Self>> {
        let file = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .open(path)?;
        
        #[cfg(unix)]
        {
            use fs2::FileExt;
            match file.try_lock_exclusive() {
                Ok(_) => return Ok(Some(Self { file, path: path.to_path_buf() })),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(None),
                Err(e) => return Err(Error::Lock(format!("Failed to lock {}: {}", path.display(), e))),
            }
        }
        
        Ok(Some(Self { file, path: path.to_path_buf() }))
    }

    pub fn unlock(&mut self) -> Result<()> {
        #[cfg(unix)]
        {
            use fs2::FileExt;
            self.file.unlock()
                .map_err(|e| Error::Lock(format!("Failed to unlock {}: {}", self.path.display(), e)))?;
        }
        Ok(())
    }
}

impl Drop for FileLock {
    fn drop(&mut self) {
        let _ = self.unlock();
    }
}

/// Get file modification time as Unix timestamp
pub fn file_mtime(path: &Path) -> Result<u64> {
    let metadata = fs::metadata(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Ok(metadata.mtime() as u64)
    }
    #[cfg(not(unix))]
    {
        use std::time::SystemTime;
        Ok(metadata.modified()
            .unwrap_or(SystemTime::UNIX_EPOCH)
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs())
    }
}

/// Get file size
pub fn file_size(path: &Path) -> Result<u64> {
    let metadata = fs::metadata(path)?;
    Ok(metadata.len())
}

/// Check if path is executable
pub fn is_executable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(metadata) = fs::metadata(path) {
            let mode = metadata.permissions().mode();
            return mode & 0o111 != 0;
        }
    }
    #[cfg(windows)]
    {
        // Check extension
        if let Some(ext) = path.extension() {
            return matches!(ext.to_str().unwrap_or("").to_lowercase().as_str(), "exe" | "bat" | "cmd" | "com");
        }
    }
    false
}

/// Make file executable
pub fn make_executable(path: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(path)?.permissions();
        perms.set_mode(perms.mode() | 0o111);
        fs::set_permissions(path, perms)?;
    }
    Ok(())
}

/// Copy directory recursively
pub fn copy_dir_all(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst)?;
    
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        
        if src_path.is_dir() {
            copy_dir_all(&src_path, &dst_path)?;
        } else {
            fs::copy(&src_path, &dst_path)?;
        }
    }
    
    Ok(())
}

/// Remove directory recursively with retries
pub fn remove_dir_all_retry(path: &Path, retries: u32, delay: Duration) -> Result<()> {
    let mut last_err = None;
    
    for _ in 0..retries {
        match fs::remove_dir_all(path) {
            Ok(_) => return Ok(()),
            Err(e) => {
                last_err = Some(e);
                std::thread::sleep(delay);
            }
        }
    }
    
    Err(Error::Io(last_err.unwrap()))
}

/// Find executable in PATH
pub fn find_executable(name: &str) -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths).find_map(|dir| {
            let path = dir.join(name);
            if path.is_file() && is_executable(&path) {
                Some(path)
            } else {
                None
            }
        })
    })
}

/// Get current timestamp
pub fn now_timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Format duration as human readable
pub fn format_duration(duration: Duration) -> String {
    let secs = duration.as_secs();
    if secs < 60 {
        format!("{}s", secs)
    } else if secs < 3600 {
        format!("{}m {}s", secs / 60, secs % 60)
    } else {
        format!("{}h {}m", secs / 3600, (secs % 3600) / 60)
    }
}

/// Sanitize filename
pub fn sanitize_filename(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect()
}

/// Expand tilde in path
pub fn expand_tilde(path: &Path) -> PathBuf {
    if let Some(path_str) = path.to_str() {
        if path_str.starts_with("~/") {
            if let Some(home) = dirs::home_dir() {
                return home.join(&path_str[2..]);
            }
        }
    }
    path.to_path_buf()
}

/// Get package install root
pub fn get_install_root(system: bool) -> Result<PathBuf> {
    if system {
        Ok(PathBuf::from("/"))
    } else {
        dirs::home_dir()
            .map(|h| h.join(".local"))
            .ok_or_else(|| Error::Internal("No home directory".into()))
    }
}

/// Get config directory
pub fn get_config_dir(system: bool) -> Result<PathBuf> {
    if system {
        Ok(PathBuf::from("/etc/portable"))
    } else {
        dirs::config_dir()
            .map(|c| c.join("portable"))
            .ok_or_else(|| Error::Internal("No config directory".into()))
    }
}

/// Get data directory
pub fn get_data_dir(system: bool) -> Result<PathBuf> {
    if system {
        Ok(PathBuf::from("/var/lib/portable"))
    } else {
        dirs::data_dir()
            .map(|d| d.join("portable"))
            .ok_or_else(|| Error::Internal("No data directory".into()))
    }
}

/// Get cache directory
pub fn get_cache_dir(system: bool) -> Result<PathBuf> {
    if system {
        Ok(PathBuf::from("/var/cache/portable"))
    } else {
        dirs::cache_dir()
            .map(|c| c.join("portable"))
            .ok_or_else(|| Error::Internal("No cache directory".into()))
    }
}

/// Run command with output capture
pub async fn run_command(cmd: &str, args: &[&str]) -> Result<(i32, String, String)> {
    let output = tokio::process::Command::new(cmd)
        .args(args)
        .output()
        .await
        .map_err(|e| Error::Internal(format!("Failed to run command: {}", e)))?;
    
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    let code = output.status.code().unwrap_or(-1);
    
    Ok((code, stdout, stderr))
}

/// Run command as root (using sudo/doas)
pub async fn run_command_root(cmd: &str, args: &[&str]) -> Result<(i32, String, String)> {
    let sudo = if which("doas").is_some() { "doas" } else { "sudo" };
    let mut full_args = vec![cmd];
    full_args.extend(args.iter().copied());
    
    run_command(sudo, &full_args).await
}

/// Check if command exists
pub fn which(cmd: &str) -> Option<PathBuf> {
    find_executable(cmd)
}

/// Compute directory size
pub fn dir_size(path: &Path) -> Result<u64> {
    let mut size = 0;
    for entry in walkdir::WalkDir::new(path) {
        let entry = entry?;
        let ft = entry.file_type();
        if ft.is_file() {
            size += entry.metadata()?.len();
        }
    }
    Ok(size)
}

/// Ensure directory exists with permissions
pub fn ensure_dir(path: &Path, mode: u32) -> Result<()> {
    if !path.exists() {
        fs::create_dir_all(path)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(path)?.permissions();
            perms.set_mode(mode);
            fs::set_permissions(path, perms)?;
        }
    }
    Ok(())
}