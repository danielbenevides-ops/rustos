//! User services for runit

pub mod manager;
pub mod session;
pub mod linger;

pub use manager::{UserServiceManager, UserManagerConfig};
pub use session::{UserSession, SessionConfig};
pub use linger::{LingerManager, LingerConfig};

use runit_core::{Error, Result, Service};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;

/// User service manager
pub struct UserManager {
    config: UserManagerConfig,
    managers: Arc<RwLock<std::collections::HashMap<u32, Arc<UserServiceManager>>>>,
}

impl UserManager {
    /// Create a new user manager
    pub fn new(config: UserManagerConfig) -> Self {
        Self {
            config,
            managers: Arc::new(RwLock::new(std::collections::HashMap::new())),
        }
    }

    /// Get or create user service manager
    pub async fn get_manager(&self, uid: u32) -> Result<Arc<UserServiceManager>> {
        let mut managers = self.managers.write().await;
        
        if let Some(mgr) = managers.get(&uid) {
            return Ok(mgr.clone());
        }

        let mgr = Arc::new(UserServiceManager::new(uid, self.config.clone()).await?);
        managers.insert(uid, mgr.clone());
        
        Ok(mgr)
    }

    /// Remove user manager
    pub async fn remove_manager(&self, uid: u32) -> Result<()> {
        let mut managers = self.managers.write().await;
        if let Some(mgr) = managers.remove(&uid) {
            mgr.stop().await?;
        }
        Ok(())
    }

    /// Start user session
    pub async fn start_session(&self, uid: u32) -> Result<()> {
        let mgr = self.get_manager(uid).await?;
        mgr.start().await
    }

    /// Stop user session
    pub async fn stop_session(&self, uid: u32) -> Result<()> {
        let mgr = self.get_manager(uid).await?;
        mgr.stop().await
    }

    /// Enable lingering for user
    pub async fn enable_linger(&self, uid: u32) -> Result<()> {
        let linger = crate::linger::LingerManager::new(self.config.clone());
        linger.enable(uid).await
    }

    /// Disable lingering for user
    pub async fn disable_linger(&self, uid: u32) -> Result<()> {
        let linger = crate::linger::LingerManager::new(self.config.clone());
        linger.disable(uid).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_user_manager() {
        let dir = tempdir().unwrap();
        let config = UserManagerConfig {
            base_dir: dir.path().to_path_buf(),
            ..Default::default()
        };
        
        let manager = UserManager::new(config);
        
        // Would need actual user to test fully
    }
}