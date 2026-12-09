//! Sign dictionary for sign language

use std::sync::Arc;
use tokio::sync::RwLock;
use std::collections::HashMap;
use a11y_core::Result;
use crate::types::Sign;
use crate::config::DictionaryConfig;
use crate::traits::SignDictionary;
use tracing::{debug, info};

/// Sign dictionary implementation
pub struct SignDictionaryImpl {
    config: Arc<RwLock<DictionaryConfig>>,
    signs: Arc<RwLock<HashMap<String, Sign>>>,
    running: Arc<RwLock<bool>>,
}

impl SignDictionaryImpl {
    /// Create a new sign dictionary
    pub fn new() -> Self {
        let mut dict = Self {
            config: Arc::new(RwLock::new(DictionaryConfig::default())),
            signs: Arc::new(RwLock::new(HashMap::new())),
            running: Arc::new(RwLock::new(false)),
        };
        
        dict.load_builtin_signs();
        dict
    }

    /// Load built-in signs
    fn load_builtin_signs(&mut self) {
        // ASL alphabet
        self.signs.blocking_write().insert("A".to_string(), Sign {
            id: "A".to_string(),
            gloss: "A".to_string(),
            handshape: crate::types::Handshape::A,
            location: crate::types::Location::NeutralSpace,
            movement: crate::types::Movement::None,
            orientation: crate::types::Orientation::PalmForward,
            non_manual: vec![],
            duration: 500,
            transition: None,
        });
        
        // Add more signs...
        // This would be loaded from a file in reality
    }
}

#[async_trait::async_trait]
impl SignDictionary for SignDictionaryImpl {
    async fn initialize(&self, config: &DictionaryConfig) -> Result<()> {
        *self.config.write().await = config.clone();
        
        if config.auto_load {
            if let Some(path) = &config.path {
                self.load_from_file(path).await?;
            }
        }
        
        info!("Sign dictionary initialized");
        Ok(())
    }

    async fn start(&self) -> Result<()> {
        *self.running.write().await = true;
        info!("Sign dictionary started");
        Ok(())
    }

    async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;
        info!("Sign dictionary stopped");
        Ok(())
    }

    async fn lookup(&self, gloss: &str) -> Result<Option<Sign>> {
        Ok(self.signs.read().await.get(gloss).cloned())
    }

    async fn add_sign(&self, sign: Sign) -> Result<()> {
        self.signs.write().await.insert(sign.gloss.clone(), sign);
        Ok(())
    }

    async fn remove_sign(&self, gloss: &str) -> Result<()> {
        self.signs.write().await.remove(gloss);
        Ok(())
    }

    async fn all_signs(&self) -> Vec<Sign> {
        self.signs.read().await.values().cloned().collect()
    }

    async fn search(&self, query: &str) -> Vec<Sign> {
        let query_lower = query.to_lowercase();
        self.signs.read().await
            .values()
            .filter(|s| s.gloss.to_lowercase().contains(&query_lower))
            .cloned()
            .collect()
    }
}

impl SignDictionaryImpl {
    async fn load_from_file(&self, path: &str) -> Result<()> {
        // Load signs from file (JSON, XML, etc.)
        Ok(())
    }
}

impl Default for SignDictionaryImpl {
    fn default() -> Self {
        Self::new()
    }
}