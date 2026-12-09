//! Slow keys implementation

use std::sync::Arc;
use tokio::sync::RwLock;
use a11y_core::Result;
use crate::types::{KeyEvent, SlowKeysEvent};
use crate::config::SlowKeysFeatureConfig;
use crate::traits::{SlowKeys, KeyFilter};
use tracing::{debug, info};

/// Slow keys implementation
pub struct SlowKeysImpl {
    config: Arc<RwLock<SlowKeysFeatureConfig>>,
    key_filter: Arc<dyn KeyFilter>,
    pending_key: Arc<RwLock<Option<KeyEvent>>>,
    pending_timer: Arc<RwLock<Option<tokio::task::JoinHandle<()>>>>,
    running: Arc<RwLock<bool>>,
    event_callbacks: Arc<RwLock<Vec<Box<dyn Fn(SlowKeysEvent) + Send + Sync>>>>,
}

impl SlowKeysImpl {
    /// Create new slow keys
    pub fn new(key_filter: Arc<dyn KeyFilter>) -> Self {
        Self {
            config: Arc::new(RwLock::new(SlowKeysFeatureConfig::default())),
            key_filter,
            pending_key: Arc::new(RwLock::new(None)),
            pending_timer: Arc::new(RwLock::new(None)),
            running: Arc::new(RwLock::new(false)),
            event_callbacks: Arc::new(RwLock::new(Vec::new())),
        }
    }

    /// Notify event
    async fn notify(&self, event: SlowKeysEvent) {
        let callbacks = self.event_callbacks.read().await;
        for callback in callbacks.iter() {
            callback(event.clone());
        }
    }

    /// Register event callback
    pub async fn on_event(&self, callback: Box<dyn Fn(SlowKeysEvent) + Send + Sync>) {
        self.event_callbacks.write().await.push(callback);
    }

    /// Check if key should be processed by slow keys
    fn should_process(&self, event: &KeyEvent, keys: &[String]) -> bool {
        keys.iter().any(|k| k == "*" || k.eq_ignore_ascii_case(&event.code))
    }
}

#[async_trait::async_trait]
impl SlowKeys for SlowKeysImpl {
    async fn initialize(&self, config: &SlowKeysFeatureConfig) -> Result<()> {
        *self.config.write().await = config.clone();
        
        // Track all keys if "*" is in list
        if config.keys.contains(&"*".to_string()) {
            // Would track all keys
        } else {
            for key in &config.keys {
                self.key_filter.track_modifier(key).await?;
            }
        }
        
        info!("Slow keys initialized");
        Ok(())
    }

    async fn start(&self) -> Result<()> {
        *self.running.write().await = true;
        info!("Slow keys started");
        Ok(())
    }

    async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;
        
        // Cancel pending timer
        if let Some(timer) = self.pending_timer.write().await.take() {
            timer.abort();
        }
        
        // Clear pending key
        self.pending_key.write().await.take();
        
        info!("Slow keys stopped");
        Ok(())
    }

    async fn process(&self, event: KeyEvent, filter: &dyn KeyFilter) -> Result<Option<KeyEvent>> {
        if !*self.running.read().await {
            return Ok(Some(event));
        }

        let config = self.config.read().await;
        let should_process = self.should_process(&event, &config.keys);
        let delay = config.delay;
        let beep_on_press = config.beep_on_press;
        let beep_on_accept = config.beep_on_accept;
        let beep_on_reject = config.beep_on_reject;
        drop(config);

        if !should_process {
            return Ok(Some(event));
        }

        if event.pressed {
            // Key pressed - start timer
            self.notify(SlowKeysEvent::KeyPressed { key: event.clone() }).await;
            
            // Store as pending
            *self.pending_key.write().await = Some(event.clone());
            
            // Start acceptance timer
            let pending_key = self.pending_key.clone();
            let key_filter = self.key_filter.clone();
            let event_callbacks = self.event_callbacks.clone();
            let beep_accept = beep_on_accept;
            let beep_reject = beep_on_reject;
            
            let timer = tokio::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(delay as u64)).await;
                
                // Check if key is still pending
                if let Some(key) = pending_key.write().await.take() {
                    // Key accepted
                    key_filter.set_modifier_status(&key.code, crate::types::ModifierStatus::Inactive).await.ok();
                    
                    let mut accepted_event = key.clone();
                    accepted_event.pressed = true; // Generate press event
                    
                    // Notify acceptance
                    let callbacks = event_callbacks.read().await;
                    for callback in callbacks.iter() {
                        callback(SlowKeysEvent::KeyAccepted { key: accepted_event.clone() });
                    }
                    
                    if beep_accept {
                        // Beep
                    }
                }
            });
            
            *self.pending_timer.write().await = Some(timer);
            
            if beep_on_press {
                // Beep on press
            }
            
            // Don't pass through yet - wait for acceptance
            Ok(None)
        } else {
            // Key released
            let mut pending = self.pending_key.write().await;
            if let Some(pending_key) = pending.as_ref() {
                if pending_key.code == event.code {
                    // Key released before acceptance - reject
                    if let Some(timer) = self.pending_timer.write().await.take() {
                        timer.abort();
                    }
                    
                    pending.take();
                    
                    self.notify(SlowKeysEvent::KeyRejected { key: event.clone() }).await;
                    
                    let config = self.config.read().await;
                    if config.beep_on_reject {
                        // Beep
                    }
                    drop(config);
                    
                    // Don't pass through
                    return Ok(None);
                }
            }
            
            Ok(Some(event))
        }
    }

    async fn set_delay(&self, delay: u32) -> Result<()> {
        self.config.write().await.delay = delay;
        Ok(())
    }

    async fn delay(&self) -> u32 {
        self.config.read().await.delay
    }
}