//! Rollback and checkpoint system for the installer

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use anyhow::{Context, Result};
use tracing::{debug, info, warn, error};
use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::config::*;
use crate::error::*;

/// Rollback manager with checkpoint support
pub struct RollbackManager {
    dry_run: bool,
    checkpoint_dir: PathBuf,
    checkpoints: Arc<Mutex<Vec<Checkpoint>>>,
    current_checkpoint: Arc<Mutex<Option<usize>>>,
}

impl RollbackManager {
    pub fn new(dry_run: bool, checkpoint_dir: PathBuf) -> Self {
        std::fs::create_dir_all(&checkpoint_dir).ok();
        Self {
            dry_run,
            checkpoint_dir,
            checkpoints: Arc::new(Mutex::new(Vec::new())),
            current_checkpoint: Arc::new(Mutex::new(None)),
        }
    }

    /// Create a new checkpoint
    pub fn create_checkpoint(&self, name: &str, description: &str) -> Result<usize> {
        info!("Creating checkpoint: {} - {}", name, description);
        
        if self.dry_run {
            let idx = self.checkpoints.lock().unwrap().len();
            self.checkpoints.lock().unwrap().push(Checkpoint {
                id: Uuid::new_v4(),
                name: name.to_string(),
                description: description.to_string(),
                timestamp: Utc::now(),
                actions: Vec::new(),
                completed: true,
            });
            *self.current_checkpoint.lock().unwrap() = Some(idx);
            return Ok(idx);
        }

        let checkpoint = Checkpoint {
            id: Uuid::new_v4(),
            name: name.to_string(),
            description: description.to_string(),
            timestamp: Utc::now(),
            actions: Vec::new(),
            completed: false,
        };

        let mut checkpoints = self.checkpoints.lock().unwrap();
        let idx = checkpoints.len();
        checkpoints.push(checkpoint);
        *self.current_checkpoint.lock().unwrap() = Some(idx);

        // Persist checkpoint
        self.save_checkpoints()?;

        Ok(idx)
    }

    /// Record an action for rollback
    pub fn record_action(&self, action: RollbackAction) -> Result<()> {
        let mut checkpoints = self.checkpoints.lock().unwrap();
        if let Some(idx) = *self.current_checkpoint.lock().unwrap() {
            if let Some(cp) = checkpoints.get_mut(idx) {
                cp.actions.push(action);
                self.save_checkpoints()?;
            }
        }
        Ok(())
    }

    /// Mark current checkpoint as completed
    pub fn complete_checkpoint(&self) -> Result<()> {
        let mut checkpoints = self.checkpoints.lock().unwrap();
        if let Some(idx) = *self.current_checkpoint.lock().unwrap() {
            if let Some(cp) = checkpoints.get_mut(idx) {
                cp.completed = true;
                self.save_checkpoints()?;
            }
        }
        Ok(())
    }

    /// Rollback to a specific checkpoint
    pub fn rollback_to(&self, checkpoint_idx: usize) -> Result<()> {
        info!("Rolling back to checkpoint {}", checkpoint_idx);
        
        if self.dry_run {
            info!("DRY RUN: Would rollback to checkpoint {}", checkpoint_idx);
            return Ok(());
        }

        let checkpoints = self.checkpoints.lock().unwrap();
        let checkpoint = checkpoints.get(checkpoint_idx)
            .ok_or_else(|| InstallError::Rollback(RollbackError::NoCheckpoint))?;

        // Execute rollback actions in reverse order
        for action in checkpoint.actions.iter().rev() {
            if let Err(e) = self.execute_rollback(action) {
                error!("Rollback action failed: {}", e);
                return Err(InstallError::Rollback(RollbackError::Failed {
                    step: checkpoint.name.clone(),
                    reason: e.to_string(),
                }).into());
            }
        }

        Ok(())
    }

    /// Rollback to last checkpoint
    pub fn rollback_last(&self) -> Result<()> {
        let idx = self.current_checkpoint.lock().unwrap()
            .ok_or(InstallError::Rollback(RollbackError::NoCheckpoint))?;
        self.rollback_to(idx)
    }

    /// Rollback all checkpoints (full uninstall)
    pub fn rollback_all(&self) -> Result<()> {
        info!("Rolling back all checkpoints");
        
        if self.dry_run {
            return Ok(());
        }

        let checkpoints = self.checkpoints.lock().unwrap();
        for (idx, cp) in checkpoints.iter().enumerate().rev() {
            if cp.completed {
                for action in cp.actions.iter().rev() {
                    if let Err(e) = self.execute_rollback(action) {
                        warn!("Rollback action failed at checkpoint {}: {}", idx, e);
                    }
                }
            }
        }

        Ok(())
    }

    /// Execute a single rollback action
    fn execute_rollback(&self, action: &RollbackAction) -> Result<()> {
        match action {
            RollbackAction::Command { command, args, description } => {
                info!("Rolling back: {} - {}", description, command);
                let mut cmd = Command::new(command);
                cmd.args(args);
                let output = cmd.output()?;
                if !output.status.success() {
                    return Err(anyhow::anyhow!("Command failed: {}", String::from_utf8_lossy(&output.stderr)));
                }
            }
            RollbackAction::RemoveFile { path } => {
                info!("Removing file: {}", path.display());
                if path.exists() {
                    std::fs::remove_file(path)?;
                }
            }
            RollbackAction::RemoveDir { path } => {
                info!("Removing directory: {}", path.display());
                if path.exists() {
                    std::fs::remove_dir_all(path)?;
                }
            }
            RollbackAction::RestoreFile { path, backup_path } => {
                info!("Restoring file: {} from {}", path.display(), backup_path.display());
                if backup_path.exists() {
                    std::fs::copy(backup_path, path)?;
                }
            }
            RollbackAction::Unmount { path } => {
                info!("Unmounting: {}", path.display());
                let mut cmd = Command::new("umount");
                cmd.arg(path);
                let _ = cmd.output(); // Ignore errors
            }
            RollbackAction::CloseLuks { name } => {
                info!("Closing LUKS: {}", name);
                let mut cmd = Command::new("cryptsetup");
                cmd.args(["close", name]);
                let _ = cmd.output(); // Ignore errors
            }
            RollbackAction::RemovePartition { device, number } => {
                info!("Removing partition {} on {}", number, device);
                // Would need sfdisk/parted to remove
            }
            RollbackAction::Custom { script, args } => {
                info!("Running custom rollback script: {}", script);
                let mut cmd = Command::new(script);
                cmd.args(args);
                let output = cmd.output()?;
                if !output.status.success() {
                    return Err(anyhow::anyhow!("Custom rollback failed: {}", String::from_utf8_lossy(&output.stderr)));
                }
            }
        }
        Ok(())
    }

    /// Save checkpoints to disk
    fn save_checkpoints(&self) -> Result<()> {
        let checkpoints = self.checkpoints.lock().unwrap();
        let path = self.checkpoint_dir.join("checkpoints.json");
        let content = serde_json::to_string_pretty(&*checkpoints)?;
        std::fs::write(path, content)?;
        Ok(())
    }

    /// Load checkpoints from disk
    pub fn load_checkpoints(&self) -> Result<()> {
        let path = self.checkpoint_dir.join("checkpoints.json");
        if path.exists() {
            let content = std::fs::read_to_string(path)?;
            let checkpoints: Vec<Checkpoint> = serde_json::from_str(&content)?;
            *self.checkpoints.lock().unwrap() = checkpoints;
        }
        Ok(())
    }

    /// Get all checkpoints
    pub fn get_checkpoints(&self) -> Vec<Checkpoint> {
        self.checkpoints.lock().unwrap().clone()
    }

    /// Create backup of file before modification
    pub fn backup_file(&self, path: &Path) -> Result<PathBuf> {
        if !path.exists() {
            return Err(InstallError::PathNotFound { path: path.to_path_buf() }.into());
        }

        let backup_dir = self.checkpoint_dir.join("backups");
        std::fs::create_dir_all(&backup_dir)?;

        let timestamp = Utc::now().format("%Y%m%d_%H%M%S");
        let filename = path.file_name().unwrap().to_string_lossy();
        let backup_path = backup_dir.join(format!("{}_{}.bak", filename, timestamp));

        std::fs::copy(path, &backup_path)?;

        // Record restore action
        self.record_action(RollbackAction::RestoreFile {
            path: path.to_path_buf(),
            backup_path: backup_path.clone(),
        })?;

        Ok(backup_path)
    }

    /// Create backup of directory
    pub fn backup_dir(&self, path: &Path) -> Result<PathBuf> {
        if !path.exists() {
            return Err(InstallError::PathNotFound { path: path.to_path_buf() }.into());
        }

        let backup_dir = self.checkpoint_dir.join("backups");
        std::fs::create_dir_all(&backup_dir)?;

        let timestamp = Utc::now().format("%Y%m%d_%H%M%S");
        let dirname = path.file_name().unwrap().to_string_lossy();
        let backup_path = backup_dir.join(format!("{}_{}.tar.gz", dirname, timestamp));

        // Use tar to create backup
        let mut cmd = Command::new("tar");
        cmd.args(["-czf", &backup_path.to_string_lossy(), "-C", &path.parent().unwrap().to_string_lossy(), &path.file_name().unwrap().to_string_lossy()]);
        let output = cmd.output()?;
        
        if !output.status.success() {
            return Err(anyhow::anyhow!("Backup failed: {}", String::from_utf8_lossy(&output.stderr)));
        }

        self.record_action(RollbackAction::Custom {
            script: "tar".to_string(),
            args: vec!["-xzf".to_string(), backup_path.to_string_lossy().to_string(), "-C".to_string(), path.parent().unwrap().to_string_lossy().to_string()],
        })?;

        Ok(backup_path)
    }
}

/// Checkpoint in the installation process
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Checkpoint {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub timestamp: DateTime<Utc>,
    pub actions: Vec<RollbackAction>,
    pub completed: bool,
}

/// Rollback action
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RollbackAction {
    Command {
        command: String,
        args: Vec<String>,
        description: String,
    },
    RemoveFile {
        path: PathBuf,
    },
    RemoveDir {
        path: PathBuf,
    },
    RestoreFile {
        path: PathBuf,
        backup_path: PathBuf,
    },
    Unmount {
        path: PathBuf,
    },
    CloseLuks {
        name: String,
    },
    RemovePartition {
        device: String,
        number: u32,
    },
    Custom {
        script: String,
        args: Vec<String>,
    },
}

/// Installation state for recovery
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallationState {
    pub checkpoints: Vec<Checkpoint>,
    pub current_step: String,
    pub completed_steps: Vec<String>,
    pub failed_step: Option<String>,
    pub config: InstallConfig,
    pub start_time: DateTime<Utc>,
    pub last_update: DateTime<Utc>,
}

impl InstallationState {
    pub fn new(config: InstallConfig) -> Self {
        let now = Utc::now();
        Self {
            checkpoints: Vec::new(),
            current_step: "init".to_string(),
            completed_steps: Vec::new(),
            failed_step: None,
            config,
            start_time: now,
            last_update: now,
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let content = serde_json::to_string_pretty(self)?;
        std::fs::write(path, content)?;
        Ok(())
    }

    pub fn load(path: &Path) -> Result<Self> {
        let content = std::fs::read_to_string(path)?;
        let state = serde_json::from_str(&content)?;
        Ok(state)
    }
}

/// Dry-run manager
pub struct DryRunManager {
    actions: Vec<DryRunAction>,
    enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DryRunAction {
    pub step: String,
    pub action: String,
    pub description: String,
    pub would_execute: String,
}

impl DryRunManager {
    pub fn new(enabled: bool) -> Self {
        Self {
            actions: Vec::new(),
            enabled,
        }
    }

    pub fn record(&mut self, step: &str, action: &str, description: &str, would_execute: &str) {
        if self.enabled {
            self.actions.push(DryRunAction {
                step: step.to_string(),
                action: action.to_string(),
                description: description.to_string(),
                would_execute: would_execute.to_string(),
            });
        }
    }

    pub fn get_actions(&self) -> &[DryRunAction] {
        &self.actions
    }

    pub fn print_summary(&self) {
        if !self.enabled || self.actions.is_empty() {
            println!("No dry-run actions recorded");
            return;
        }

        println!("\n=== DRY RUN SUMMARY ===");
        println!("Total actions: {}\n", self.actions.len());
        
        for action in &self.actions {
            println!("[{}] {}: {}", action.step, action.action, action.description);
            println!("  Would execute: {}", action.would_execute);
        }
        println!("========================\n");
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let content = serde_json::to_string_pretty(&self.actions)?;
        std::fs::write(path, content)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_checkpoint_creation() {
        let rm = RollbackManager::new(true, PathBuf::from("/tmp/checkpoints"));
        let idx = rm.create_checkpoint("test", "Test checkpoint").unwrap();
        assert_eq!(idx, 0);
        
        let checkpoints = rm.get_checkpoints();
        assert_eq!(checkpoints.len(), 1);
        assert_eq!(checkpoints[0].name, "test");
    }

    #[test]
    fn test_dry_run() {
        let mut drm = DryRunManager::new(true);
        drm.record("partition", "wipe", "Wipe disk", "dd if=/dev/zero of=/dev/sda");
        drm.record("filesystem", "create", "Create ext4", "mkfs.ext4 /dev/sda1");
        
        assert_eq!(drm.get_actions().len(), 2);
    }
}