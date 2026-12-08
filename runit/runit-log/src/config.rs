//! Log configuration

use crate::{LogRotationConfig, RotationInterval};
use std::path::PathBuf;
use serde::{Deserialize, Serialize};

/// Log configuration for a service
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogConfig {
    /// Log directory
    pub directory: PathBuf,
    /// Rotation configuration
    pub rotation: LogRotationConfig,
    /// Log prefix
    pub prefix: Option<String>,
    /// Log filter
    pub filter: Option<String>,
    /// Maximum log lines in memory
    pub max_lines: usize,
}

impl Default for LogConfig {
    fn default() -> Self {
        Self {
            directory: PathBuf::from("/var/log/runit"),
            rotation: LogRotationConfig::default(),
            prefix: None,
            filter: None,
            max_lines: 1000,
        }
    }
}