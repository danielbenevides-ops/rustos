//! Checkpoint/restore functionality using CRIU

use std::path::Path;
use std::process::Command;
use tracing::{debug, info, error};
use crate::RuntimeError;
use nix::unistd::Pid;

/// Checkpoint a running container using CRIU
pub async fn checkpoint_container(
    container: &crate::container::Container,
    image_dir: &Path,
) -> Result<(), RuntimeError> {
    let pid = container.pid.lock().await.ok_or_else(|| 
        RuntimeError::Process("Container PID not found".to_string())
    )?;
    
    // Ensure image directory exists
    std::fs::create_dir_all(image_dir)
        .map_err(|e| RuntimeError::Io(e))?;
    
    // Build CRIU command
    let mut cmd = Command::new("criu");
    cmd.args([
        "dump",
        "-t", &pid.to_string(),
        "-D", image_dir.to_str().unwrap(),
        "--shell-job",
        "--tcp-established",
        "--file-locks",
        "--leave-running", // Don't kill the process after checkpoint
        "-v4", // Verbose
    ]);
    
    // Add any additional options based on container config
    if container.rootless() {
        cmd.arg("--rootless");
    }
    
    debug!("Running checkpoint command: {:?}", cmd);
    
    let output = cmd.output()
        .map_err(|e| RuntimeError::Process(format!("Failed to run CRIU: {}", e)))?;
    
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        error!("CRIU checkpoint failed: {}", stderr);
        return Err(RuntimeError::Process(format!("CRIU checkpoint failed: {}", stderr)));
    }
    
    info!("Container {} checkpointed to {}", container.id(), image_dir.display());
    Ok(())
}

/// Restore a container from checkpoint
pub async fn restore_container(
    container_id: &str,
    image_dir: &Path,
    rootless: bool,
) -> Result<crate::container::Container, RuntimeError> {
    // Build CRIU restore command
    let mut cmd = Command::new("criu");
    cmd.args([
        "restore",
        "-D", image_dir.to_str().unwrap(),
        "--shell-job",
        "--tcp-established",
        "--file-locks",
        "-v4",
    ]);
    
    if rootless {
        cmd.arg("--rootless");
    }
    
    debug!("Running restore command: {:?}", cmd);
    
    let output = cmd.output()
        .map_err(|e| RuntimeError::Process(format!("Failed to run CRIU restore: {}", e)))?;
    
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        error!("CRIU restore failed: {}", stderr);
        return Err(RuntimeError::Process(format!("CRIU restore failed: {}", stderr)));
    }
    
    // The restored process will have a new PID
    // We need to find it - CRIU typically restores with same PID if available
    // For now, we'll need to track this differently
    
    info!("Container {} restored from {}", container_id, image_dir.display());
    
    // This is a placeholder - actual implementation would need to:
    // 1. Load the original spec
    // 2. Recreate namespace/cgroup setup
    // 3. Attach to the restored process
    
    Err(RuntimeError::Process("Restore not fully implemented".to_string()))
}

/// Check if CRIU is available
pub fn criu_available() -> bool {
    Command::new("criu")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Get CRIU version
pub fn criu_version() -> Option<String> {
    Command::new("criu")
        .arg("--version")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
}

/// Pre-dump for live migration (checkpoint without stopping)
pub async fn pre_dump(container: &crate::container::Container, image_dir: &Path) -> Result<(), RuntimeError> {
    let pid = container.pid.lock().await.ok_or_else(|| 
        RuntimeError::Process("Container PID not found".to_string())
    )?;
    
    std::fs::create_dir_all(image_dir)
        .map_err(|e| RuntimeError::Io(e))?;
    
    let mut cmd = Command::new("criu");
    cmd.args([
        "pre-dump",
        "-t", &pid.to_string(),
        "-D", image_dir.to_str().unwrap(),
        "--shell-job",
        "--tcp-established",
        "--file-locks",
        "-v4",
    ]);
    
    if container.rootless() {
        cmd.arg("--rootless");
    }
    
    let output = cmd.output()
        .map_err(|e| RuntimeError::Process(format!("Failed to run CRIU pre-dump: {}", e)))?;
    
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(RuntimeError::Process(format!("CRIU pre-dump failed: {}", stderr)));
    }
    
    info!("Container {} pre-dumped to {}", container.id(), image_dir.display());
    Ok(())
}

/// Checkpoint configuration
#[derive(Debug, Clone)]
pub struct CheckpointConfig {
    pub image_dir: PathBuf,
    pub work_dir: PathBuf,
    pub leave_running: bool,
    pub tcp_established: bool,
    pub shell_job: bool,
    pub file_locks: bool,
    pub rootless: bool,
    pub compress: bool,
    pub page_server: Option<String>,
}

impl Default for CheckpointConfig {
    fn default() -> Self {
        Self {
            image_dir: PathBuf::from("/var/lib/rustos-runc/checkpoints"),
            work_dir: PathBuf::from("/var/lib/rustos-runc/work"),
            leave_running: false,
            tcp_established: true,
            shell_job: true,
            file_locks: true,
            rootless: false,
            compress: false,
            page_server: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_criu_available() {
        // Just test it doesn't panic
        let _ = criu_available();
    }
    
    #[test]
    fn test_checkpoint_config_default() {
        let config = CheckpointConfig::default();
        assert!(config.tcp_established);
        assert!(config.shell_job);
        assert!(config.file_locks);
    }
}