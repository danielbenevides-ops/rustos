//! Sticky keys implementation

use std::sync::Arc;
use tokio::sync::RwLock;
use std::collections::HashMap;
use a11y_core::Result;
use crate::types::{KeyEvent, ModifierStatus, StickyKeysEvent};
use crate::config::StickyKeysFeatureConfig;
use crate::traits::{StickyKeys, KeyFilter};
use tracing::{debug, info};

/// Sticky keys implementation
pub struct StickyKeysImpl {
    config: Arc<RwLock<StickyKeysFeatureConfig>>,
    key_filter: Arc<dyn KeyFilter>,
    modifier_press_count: Arc<RwLock<HashMap<String, u32>>>,
    last_press_time: Arc<RwLock<HashMap<String, u64>>>,
    running: Arc<RwLock<bool>>,
    event_callbacks: Arc<RwLock<Vec<Box<dyn Fn(StickyKeysEvent) + Send + Sync>>>>,
}

impl StickyKeysImpl {
    /// Create new sticky keys
    pub fn new(key_filter: Arc<dyn KeyFilter>) -> Self {
        Self {
            config: Arc::new(RwLock::new(StickyKeysFeatureConfig::default())),
            key_filter,
            modifier_press_count: Arc::new(RwLock::new(HashMap::new())),
            last_press_time: Arc::new(RwLock::new(HashMap::new())),
            running: Arc::new(RwLock::new(false)),
            event_callbacks: Arc::new(RwLock::new(Vec::new())),
        }
    }

    /// Notify event
    async fn notify(&self, event: StickyKeysEvent) {
        let callbacks = self.event_callbacks.read().await;
        for callback in callbacks.iter() {
            callback(event.clone());
        }
    }

    /// Register event callback
    pub async fn on_event(&self, callback: Box<dyn Fn(StickyKeysEvent) + Send + Sync>) {
        self.event_callbacks.write().await.push(callback);
    }

    /// Check if key is a modifier
    fn is_modifier(&self, key: &str, modifiers: &[String]) -> bool {
        modifiers.iter().any(|m| m.eq_ignore_ascii_case(key))
    }
}

#[async_trait::async_trait]
impl StickyKeys for StickyKeysImpl {
    async fn initialize(&self, config: &StickyKeysFeatureConfig) -> Result<()> {
        *self.config.write().await = config.clone();
        
        // Track modifiers in key filter
        for modifier in &config.modifiers {
            self.key_filter.track_modifier(modifier).await?;
        }
        
        info!("Sticky keys initialized");
        Ok(())
    }

    async fn start(&self) -> Result<()> {
        *self.running.write().await = true;
        info!("Sticky keys started");
        Ok(())
    }

    async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;
        
        // Unlock all modifiers
        self.unlock_all().await?;
        
        info!("Sticky keys stopped");
        Ok(())
    }

    async fn process(&self, event: KeyEvent, filter: &dyn KeyFilter) -> Result<Option<KeyEvent>> {
        if !*self.running.read().await {
            return Ok(Some(event));
        }

        let config = self.config.read().await;
        let modifiers = config.modifiers.clone();
        drop(config);

        // Check if this is a modifier key
        if !self.is_modifier(&event.code, &modifiers) {
            return Ok(Some(event));
        }

        if event.pressed {
            // Key pressed
            let current_status = filter.modifier_status(&event.code).await;
            
            match current_status {
                ModifierStatus::Inactive => {
                    // First press - make sticky
                    filter.set_modifier_status(&event.code, ModifierStatus::Pressed).await?;
                    
                    // Track press count for double-press locking
                    let mut counts = self.modifier_press_count.write().await;
                    let count = counts.entry(event.code.clone()).or_insert(0);
                    *count += 1;
                    
                    let mut times = self.last_press_time.write().await;
                    times.insert(event.code.clone(), event.timestamp);
                    
                    // Check for double press to lock
                    if *count == 2 {
                        if let Some(last_time) = times.get(&event.code) {
                            if event.timestamp - last_time < 500 { // 500ms double press window
                                if config.lock_on_double_press {
                                    self.lock_modifier(&event.code).await?;
                                }
                                *count = 0; // Reset count
                            }
                        }
                    }
                    
                    self.notify(StickyKeysEvent::ModifierPressed { 
                        modifier: event.code.clone(), 
                        locked: false 
                    }).await;
                }
                ModifierStatus::Pressed => {
                    // Already pressed - release makes it inactive (or locked if double pressed)
                    // This is handled on release
                }
                ModifierStatus::Locked => {
                    // Already locked - unlock on press
                    self.unlock_modifier(&event.code).await?;
                }
            }
        } else {
            // Key released
            let current_status = filter.modifier_status(&event.code).await;
            
            if current_status == ModifierStatus::Pressed {
                // Released while sticky - keep as pressed (sticky)
                self.notify(StickyKeysEvent::ModifierReleased { 
                    modifier: event.code.clone() 
                }).await;
            }
        }

        Ok(Some(event))
    }

    async fn lock_modifier(&self, modifier: &str) -> Result<()> {
        self.key_filter.set_modifier_status(modifier, ModifierStatus::Locked).await?;
        self.notify(StickyKeysEvent::ModifierLocked { 
            modifier: modifier.to_string() 
        }).await;
        Ok(())
    }

    async fn unlock_modifier(&self, modifier: &str) -> Result<()> {
        self.key_filter.set_modifier_status(modifier, ModifierStatus::Inactive).await?;
        self.notify(StickyKeysEvent::ModifierUnlocked { 
            modifier: modifier.to_string() 
        }).await;
        Ok(())
    }

    async fn unlock_all(&self) -> Result<()> {
        let modifiers = self.config.read().await.modifiers.clone();
        for modifier in modifiers {
            let status = self.key_filter.modifier_status(&modifier).await;
            if status != ModifierStatus::Inactive {
                self.unlock_modifier(&modifier).await?;
            }
        }
        Ok(())
    }

    async fn modifier_status(&self, modifier: &str) -> ModifierStatus {
        self.key_filter.modifier_status(modifier).await
    }
}