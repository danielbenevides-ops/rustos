//! Key filter implementation

use std::sync::Arc;
use tokio::sync::RwLock;
use std::collections::HashMap;
use a11y_core::Result;
use crate::types::{KeyEvent, ModifierStatus, ModifierState};
use crate::config::FilterConfig;
use crate::traits::KeyFilter;
use tracing::{debug, info};

/// Key filter implementation
pub struct KeyFilterImpl {
    config: Arc<RwLock<FilterConfig>>,
    modifier_states: Arc<RwLock<ModifierState>>,
    tracked_modifiers: Arc<RwLock<HashMap<String, bool>>>,
    running: Arc<RwLock<bool>>,
}

impl KeyFilterImpl {
    /// Create a new key filter
    pub fn new() -> Self {
        let mut filter = Self {
            config: Arc::new(RwLock::new(FilterConfig::default())),
            modifier_states: Arc::new(RwLock::new(ModifierState::default())),
            tracked_modifiers: Arc::new(RwLock::new(HashMap::new())),
            running: Arc::new(RwLock::new(false)),
        };
        
        // Track default modifiers
        let mut tracked = filter.tracked_modifiers.blocking_write();
        tracked.insert("Shift".to_string(), true);
        tracked.insert("Ctrl".to_string(), true);
        tracked.insert("Alt".to_string(), true);
        tracked.insert("Super".to_string(), true);
        tracked.insert("CapsLock".to_string(), true);
        tracked.insert("NumLock".to_string(), true);
        
        filter
    }

    /// Get modifier state
    pub async fn get_modifier_state(&self, modifier: &str) -> ModifierStatus {
        let states = self.modifier_states.read().await;
        match modifier {
            "Shift" => states.shift,
            "Ctrl" => states.ctrl,
            "Alt" => states.alt,
            "Super" => states.super_key,
            "CapsLock" => states.caps_lock,
            "NumLock" => states.num_lock,
            _ => *states.custom.get(modifier).unwrap_or(&ModifierStatus::Inactive),
        }
    }

    /// Set modifier state
    pub async fn set_modifier_state(&self, modifier: &str, status: ModifierStatus) {
        let mut states = self.modifier_states.write().await;
        match modifier {
            "Shift" => states.shift = status,
            "Ctrl" => states.ctrl = status,
            "Alt" => states.alt = status,
            "Super" => states.super_key = status,
            "CapsLock" => states.caps_lock = status,
            "NumLock" => states.num_lock = status,
            _ => { states.custom.insert(modifier.to_string(), status); }
        }
    }

    /// Check if modifier is tracked
    async fn is_tracked(&self, modifier: &str) -> bool {
        *self.tracked_modifiers.read().await.get(modifier).unwrap_or(&false)
    }
}

#[async_trait::async_trait]
impl KeyFilter for KeyFilterImpl {
    async fn initialize(&self, config: &FilterConfig) -> Result<()> {
        *self.config.write().await = config.clone();
        
        // Update tracked modifiers
        let mut tracked = self.tracked_modifiers.write().await;
        for key in &config.monitored_keys {
            tracked.insert(key.clone(), true);
        }
        for key in &config.ignored_keys {
            tracked.insert(key.clone(), false);
        }
        
        info!("Key filter initialized");
        Ok(())
    }

    async fn start(&self) -> Result<()> {
        *self.running.write().await = true;
        info!("Key filter started");
        Ok(())
    }

    async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;
        info!("Key filter stopped");
        Ok(())
    }

    async fn process(&self, event: KeyEvent) -> Result<Option<KeyEvent>> {
        if !*self.running.read().await {
            return Ok(Some(event));
        }

        // Check if key is ignored
        if self.config.read().await.ignored_keys.contains(&event.code) {
            return Ok(None);
        }

        // Check if key is monitored
        if !self.is_tracked(&event.code).await && !self.config.read().await.monitored_keys.contains(&"*".to_string()) {
            return Ok(Some(event));
        }

        Ok(Some(event))
    }

    async fn track_modifier(&self, modifier: &str) -> Result<()> {
        self.tracked_modifiers.write().await.insert(modifier.to_string(), true);
        Ok(())
    }

    async fn untrack_modifier(&self, modifier: &str) -> Result<()> {
        self.tracked_modifiers.write().await.insert(modifier.to_string(), false);
        Ok(())
    }

    async fn modifier_status(&self, modifier: &str) -> ModifierStatus {
        self.get_modifier_state(modifier).await
    }

    async fn set_modifier_status(&self, modifier: &str, status: ModifierStatus) -> Result<()> {
        self.set_modifier_state(modifier, status).await;
        Ok(())
    }
}

impl Default for KeyFilterImpl {
    fn default() -> Self {
        Self::new()
    }
}