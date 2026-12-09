//! Bounce keys implementation

use std::sync::Arc;
use tokio::sync::RwLock;
use std::collections::HashMap;
use a11y_core::Result;
use crate::types::{KeyEvent, BounceKeysEvent};
use crate::config::BounceKeysFeatureConfig;
use crate::traits::{BounceKeys, KeyFilter};
use tracing::{debug, info};

/// Bounce keys implementation
pub struct BounceKeysImpl {
    config: Arc<RwLock<BounceKeysFeatureConfig>>,
    key_filter: Arc<dyn KeyFilter>,
    last_press: Arc<RwLock<HashMap<String, u64>>>,
    running: Arc<RwLock<bool>>,
    event_callbacks: Arc<RwLock<Vec<Box<dyn Fn(BounceKeysEvent) + Send + Sync>>>>,
}

impl BounceKeysImpl {
    /// Create new bounce keys
    pub fn new(key_filter: Arc<dyn KeyFilter>) -> Self {
        Self {
            config: Arc::new(RwLock::new(BounceKeysFeatureConfig::default())),
            key_filter,
            last_press: Arc::new(RwLock::new(HashMap::new())),
            running: Arc::new(RwLock::new(false)),
            event_callbacks: Arc::new(RwLock::new(Vec::new())),
        }
    }

    /// Notify event
    async fn notify(&self, event: BounceKeysEvent) {
        let callbacks = self.event_callbacks.read().await;
        for callback in callbacks.iter() {
            callback(event.clone());
        }
    }

    /// Register event callback
    pub async fn on_event(&self, callback: Box<dyn Fn(BounceKeysEvent) + Send + Sync>) {
        self.event_callbacks.write().await.push(callback);
    }

    /// Check if key should be processed by bounce keys
    fn should_process(&self, event: &KeyEvent, keys: &[String]) -> bool {
        keys.iter().any(|k| k == "*" || k.eq_ignore_ascii_case(&event.code))
    }
}

#[async_trait::async_trait]
impl BounceKeys for BounceKeysImpl {
    async fn initialize(&self, config: &BounceKeysFeatureConfig) -> Result<()> {
        *self.config.write().await = config.clone();
        
        // Track keys
        if config.keys.contains(&"*".to_string()) {
            // Would track all keys
        } else {
            for key in &config.keys {
                self.key_filter.track_modifier(key).await?;
            }
        }
        
        info!("Bounce keys initialized");
        Ok(())
    }

    async fn start(&self) -> Result<()> {
        *self.running.write().await = true;
        info!("Bounce keys started");
        Ok(())
    }

    async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;
        self.last_press.write().await.clear();
        info!("Bounce keys stopped");
        Ok(())
    }

    async fn process(&self, event: KeyEvent, filter: &dyn KeyFilter) -> Result<Option<KeyEvent>> {
        if !*self.running.read().await {
            return Ok(Some(event));
        }

        let config = self.config.read().await;
        let should_process = self.should_process(&event, &config.keys);
        let delay = config.delay;
        let beep_on_bounce = config.beep_on_bounce;
        drop(config);

        if !should_process {
            return Ok(Some(event));
        }

        if event.pressed {
            let now = event.timestamp;
            let mut last_press = self.last_press.write().await;
            
            if let Some(&last_time) = last_press.get(&event.code) {
                if now - last_time < delay as u64 {
                    // Bounce detected!
                    self.notify(BounceKeysEvent::BounceDetected { key: event.clone() }).await;
                    
                    if beep_on_bounce {
                        // Beep
                    }
                    
                    // Don't pass through - this is a bounce
                    return Ok(None);
                }
            }
            
            // Update last press time
            last_press.insert(event.code.clone(), now);
        }

        Ok(Some(event))
    }

    async fn set_delay(&self, delay: u32) -> Result<()> {
        self.config.write().await.delay = delay;
        Ok(())
    }

    async fn delay(&self) -> u32 {
        self.config.read().await.delay
    }
}