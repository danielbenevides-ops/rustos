//! User linger management (enable user services to run without login)

use std::path::PathBuf;
use std::sync::Arc;
use tokio::fs;
use tokio::sync::RwLock;
use tracing::{debug, info, warn};
use runit_core::{Error, Result};
use nix::unistd::{Uid, User};

/// Linger configuration
#[derive(Debug, Clone)]
pub struct LingerConfig {
    /// Linger directory
    pub linger_dir: PathBuf,
    /// User service base directory
    pub user_base_dir: PathBuf,
}

impl Default for LingerConfig {
    fn default() -> Self {
        Self {
            linger_dir: PathBuf::from("/var/lib/runit/linger"),
            user_base_dir: PathBuf::from("/home"),
        }
    }
}

/// Linger manager
pub struct LingerManager {
    config: LingerConfig,
    lingering_users: Arc<RwLock<std::collections::HashSet<u32>>>,
}

impl LingerManager {
    /// Create a new linger manager
    pub fn new(config: LingerConfig) -> Self {
        Self {
            config,
            lingering_users: Arc::new(RwLock::new(std::collections::HashSet::new())),
        }
    }

    /// Load existing linger entries
    pub async fn load(&self) -> Result<()> {
        if !self.config.linger_dir.exists() {
            return Ok(());
        }

        let mut entries = fs::read_dir(&self.config.linger_dir).await?;
        let mut users = self.lingering_users.write().await;

        while let Some(entry) = entries.next_entry().await? {
            if entry.file_type().await?.is_file() {
                if let Some(name) = entry.file_name().to_str() {
                    if let Ok(uid) = name.parse::<u32>() {
                        users.insert(uid);
                    }
                }
            }
        }

        info!("Loaded {} lingering users", users.len());
        Ok(())
    }

    /// Enable lingering for a user
    pub async fn enable(&self, uid: u32) -> Result<()> {
        let user = User::from_uid(Uid::from_raw(uid))?
            .ok_or_else(|| Error::Other(format!("User {} not found", uid)))?;

        // Create linger file
        fs::create_dir_all(&self.config.linger_dir).await?;
        let linger_file = self.config.linger_dir.join(uid.to_string());
        fs::write(&linger_file, user.name).await?;

        // Add to set
        self.lingering_users.write().await.insert(uid);

        info!("Enabled lingering for user {} ({})", user.name, uid);
        Ok(())
    }

    /// Disable lingering for a user
    pub async fn disable(&self, uid: u32) -> Result<()> {
        let linger_file = self.config.linger_dir.join(uid.to_string());
        if linger_file.exists() {
            fs::remove_file(&linger_file).await?;
        }

        self.lingering_users.write().await.remove(&uid);

        info!("Disabled lingering for UID {}", uid);
        Ok(())
    }

    /// Check if lingering is enabled for a user
    pub async fn is_enabled(&self, uid: u32) -> bool {
        self.lingering_users.read().await.contains(&uid)
    }

    /// List all lingering users
    pub async fn list(&self) -> Vec<u32> {
        self.lingering_users.read().await.iter().cloned().collect()
    }

    /// Get linger status
    pub async fn status(&self, uid: u32) -> LingerStatus {
        let enabled = self.is_enabled(uid).await;
        let user = User::from_uid(Uid::from_raw(uid)).ok().flatten();
        
        LingerStatus {
            uid,
            username: user.map(|u| u.name),
            enabled,
            linger_file: self.config.linger_dir.join(uid.to_string()),
        }
    }
}

/// Linger status
#[derive(Debug, Clone)]
pub struct LingerStatus {
    pub uid: u32,
    pub username: Option<String>,
    pub enabled: bool,
    pub linger_file: PathBuf,
}

/// systemd-compatible loginctl interface
pub mod loginctl {
    use super::*;
    use std::process::Command;

    /// Enable linger via loginctl
    pub fn enable_linger(user: &str) -> Result<()> {
        let output = Command::new("loginctl")
            .args(["enable-linger", user])
            .output()
            .map_err(|e| Error::Other(format!("Failed to run loginctl: {}", e)))?;

        if !output.status.success() {
            return Err(Error::Other(format!(
                "loginctl failed: {}",
                String::from_utf8_lossy(&output.stderr)
            )));
        }

        Ok(())
    }

    /// Disable linger via loginctl
    pub fn disable_linger(user: &str) -> Result<()> {
        let output = Command::new("loginctl")
            .args(["disable-linger", user])
            .output()
            .map_err(|e| Error::Other(format!("Failed to run loginctl: {}", e)))?;

        if !output.status.success() {
            return Err(Error::Other(format!(
                "loginctl failed: {}",
                String::from_utf8_lossy(&output.stderr)
            )));
        }

        Ok(())
    }

    /// Check linger status via loginctl
    pub fn linger_status(user: &str) -> Result<bool> {
        let output = Command::new("loginctl")
            .args(["show-user", user, "--property=Linger"])
            .output()
            .map_err(|e| Error::Other(format!("Failed to run loginctl: {}", e)))?;

        let stdout = String::from_utf8_lossy(&output.stdout);
        Ok(stdout.contains("Linger=yes"))
    }

    /// List all users with linger enabled
    pub fn list_lingering() -> Result<Vec<String>> {
        let output = Command::new("loginctl")
            .args(["list-users", "--no-legend"])
            .output()
            .map_err(|e| Error::Other(format!("Failed to run loginctl: {}", e)))?;

        let stdout = String::from_utf8_lossy(&output.stdout);
        let users = stdout.lines()
            .filter_map(|line| {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 2 {
                    Some(parts[1].to_string())
                } else {
                    None
                }
            })
            .collect();

        Ok(users)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_linger_manager() {
        let dir = tempdir().unwrap();
        let config = LingerConfig {
            linger_dir: dir.path().join("linger"),
            user_base_dir: dir.path().join("home"),
        };
        
        let manager = LingerManager::new(config);
        
        // Would need actual users to test fully
        let users = manager.list().await;
        assert!(users.is_empty());
    }
}