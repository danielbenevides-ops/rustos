//! User service manager implementation

use crate::{UserServiceManager, UserServiceConfig};
use runit_core::{Error, Result};
use std::path::PathBuf;

impl UserServiceManager {
    /// Create manager for specific user
    pub fn for_user(username: &str, config: UserServiceConfig) -> Result<Self> {
        Self::from_username(username, config)
    }

    /// Get user's runtime directory
    pub fn runtime_dir(&self) -> PathBuf {
        self.config.runtime_dir.clone()
    }

    /// Get user's log directory
    pub fn log_dir(&self) -> PathBuf {
        self.config.log_dir.clone()
    }
}