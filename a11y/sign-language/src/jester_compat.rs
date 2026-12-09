//! Jester compatibility layer

use std::sync::Arc;
use tokio::sync::RwLock;
use std::path::PathBuf;
use a11y_core::Result;
use crate::config::JesterConfig;
use crate::sign_dictionary::SignDictionary;
use crate::types::Sign;
use tracing::{info, warn};

/// Jester compatibility layer
pub struct JesterCompat {
    config: Arc<RwLock<JesterConfig>>,
    dictionary: Arc<SignDictionaryImpl>,
    jester_config_dir: Option<PathBuf>,
}

impl JesterCompat {
    /// Create a new Jester compatibility layer
    pub async fn new(
        config: JesterConfig,
        dictionary: Arc<SignDictionaryImpl>,
    ) -> Result<Self> {
        let jester_config_dir = config.config_dir.clone()
            .or_else(|| dirs::config_dir().map(|p| p.join("jester")))
            .or_else(|| dirs::home_dir().map(|p| p.join(".config").join("jester")));

        Ok(Self {
            config: Arc::new(RwLock::new(config)),
            dictionary,
            jester_config_dir,
        })
    }

    /// Start the compatibility layer
    pub async fn start(&self) -> Result<()> {
        let config = self.config.read().await;
        
        if config.enabled {
            if let Some(dir) = &self.jester_config_dir {
                if dir.exists() {
                    info!("Found Jester config directory: {:?}", dir);
                    if config.migrate_settings {
                        self.migrate_settings(dir).await?;
                    }
                    if config.use_jester_signs {
                        self.import_signs(dir).await?;
                    }
                } else {
                    warn!("Jester config directory not found: {:?}", dir);
                }
            }
        }
        
        Ok(())
    }

    /// Stop the compatibility layer
    pub async fn stop(&self) -> Result<()> {
        Ok(())
    }

    /// Migrate settings from Jester
    async fn migrate_settings(&self, dir: &PathBuf) -> Result<()> {
        // Jester uses YAML/JSON config files
        let config_file = dir.join("config.yaml");
        if config_file.exists() {
            info!("Migrating settings from {:?}", config_file);
            // Parse and migrate settings
        }
        Ok(())
    }

    /// Import Jester signs
    async fn import_signs(&self, dir: &PathBuf) -> Result<()> {
        // Jester stores signs in a dictionary format
        let dict_file = dir.join("dictionary.json");
        if dict_file.exists() {
            info!("Importing signs from {:?}", dict_file);
            let content = std::fs::read_to_string(&dict_file)?;
            let signs: Vec<Sign> = serde_json::from_str(&content)?;
            
            for sign in signs {
                self.dictionary.add_sign(sign).await?;
            }
        }
        
        Ok(())
    }
}