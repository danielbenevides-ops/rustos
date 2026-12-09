//! Event monitor implementation

use std::sync::Arc;
use tokio::sync::RwLock;
use std::collections::VecDeque;
use a11y_core::Result;
use crate::types::AccessibilityEvent;
use crate::config::EventMonitorConfig;
use crate::traits::{EventMonitor, EventFilter};
use tracing::{debug, info};

/// Event monitor implementation
pub struct EventMonitorImpl {
    config: Arc<RwLock<EventMonitorConfig>>,
    events: Arc<RwLock<VecDeque<AccessibilityEvent>>>,
    filter: Arc<RwLock<EventFilter>>,
    running: Arc<RwLock<bool>>,
    event_callbacks: Arc<RwLock<Vec<Box<dyn Fn(AccessibilityEvent) + Send + Sync>>>>,
}

impl EventMonitorImpl {
    /// Create a new event monitor
    pub fn new() -> Self {
        Self {
            config: Arc::new(RwLock::new(EventMonitorConfig::default())),
            events: Arc::new(RwLock::new(VecDeque::new())),
            filter: Arc::new(RwLock::new(EventFilter::default())),
            running: Arc::new(RwLock::new(false)),
            event_callbacks: Arc::new(RwLock::new(Vec::new())),
        }
    }

    /// Add event
    pub async fn add_event(&self, event: AccessibilityEvent) {
        if !self.should_capture(&event).await {
            return;
        }

        let mut events = self.events.write().await;
        let config = self.config.read().await;
        
        events.push_back(event.clone());
        
        // Trim buffer if needed
        while events.len() > config.buffer_size {
            events.pop_front();
        }
        
        drop(config);
        drop(events);
        
        // Notify callbacks
        let callbacks = self.event_callbacks.read().await;
        for callback in callbacks.iter() {
            callback(event);
        }
    }

    /// Check if event should be captured
    async fn should_capture(&self, event: &AccessibilityEvent) -> bool {
        let filter = self.filter.read().await;
        
        // Check include types
        if !filter.include_types.is_empty() {
            if !filter.include_types.contains(&event.event_type) {
                return false;
            }
        }
        
        // Check exclude types
        if filter.exclude_types.contains(&event.event_type) {
            return false;
        }
        
        // Check app filter
        if let Some(app_filter) = &filter.app_filter {
            if event.application.as_ref() != Some(app_filter) {
                return false;
            }
        }
        
        // Check path filter
        if let Some(path_filter) = &filter.path_filter {
            if !event.object_path.contains(path_filter) {
                return false;
            }
        }
        
        true
    }
}

#[async_trait::async_trait]
impl EventMonitor for EventMonitorImpl {
    async fn initialize(&self, config: &EventMonitorConfig) -> Result<()> {
        *self.config.write().await = config.clone();
        info!("Event monitor initialized");
        Ok(())
    }

    async fn start(&self) -> Result<()> {
        *self.running.write().await = true;
        
        // Subscribe to AT-SPI events
        // This would connect to the AT-SPI event bus
        
        info!("Event monitor started");
        Ok(())
    }

    async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;
        info!("Event monitor stopped");
        Ok(())
    }

    async fn events(&self) -> Vec<AccessibilityEvent> {
        self.events.read().await.iter().cloned().collect()
    }

    async fn clear(&self) -> Result<()> {
        self.events.write().await.clear();
        Ok(())
    }

    async fn set_filter(&self, filter: EventFilter) -> Result<()> {
        *self.filter.write().await = filter;
        Ok(())
    }

    async fn on_event(&self, callback: Box<dyn Fn(AccessibilityEvent) + Send + Sync>) {
        self.event_callbacks.write().await.push(callback);
    }
}

impl Default for EventMonitorImpl {
    fn default() -> Self {
        Self::new()
    }
}