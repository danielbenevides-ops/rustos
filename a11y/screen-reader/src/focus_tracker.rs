//! Focus tracker for screen reader

use std::sync::Arc;
use tokio::sync::{RwLock, broadcast};
use a11y_core::Result;
use crate::types::FocusEvent;
use crate::traits::FocusTracker;
use tracing::{debug, info};

/// Focus tracker implementation
pub struct FocusTrackerImpl {
    current_focus: Arc<RwLock<Option<FocusEvent>>>,
    subscribers: Arc<RwLock<Vec<Box<dyn Fn(FocusEvent) + Send + Sync>>>>,
    running: Arc<RwLock<bool>>,
    event_tx: broadcast::Sender<FocusEvent>,
}

impl FocusTrackerImpl {
    /// Create a new focus tracker
    pub fn new() -> Self {
        let (event_tx, _) = broadcast::channel(100);
        Self {
            current_focus: Arc::new(RwLock::new(None)),
            subscribers: Arc::new(RwLock::new(Vec::new())),
            running: Arc::new(RwLock::new(false)),
            event_tx,
        }
    }

    /// Update focus from AT-SPI event
    pub async fn update_focus(&self, event: FocusEvent) {
        *self.current_focus.write().await = Some(event.clone());
        let _ = self.event_tx.send(event.clone());
        self.notify_subscribers(event).await;
    }

    async fn notify_subscribers(&self, event: FocusEvent) {
        let subscribers = self.subscribers.read().await;
        for callback in subscribers.iter() {
            callback(event.clone());
        }
    }
}

#[async_trait::async_trait]
impl FocusTracker for FocusTrackerImpl {
    async fn start(&self) -> Result<()> {
        *self.running.write().await = true;
        info!("Focus tracker started");
        Ok(())
    }

    async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;
        info!("Focus tracker stopped");
        Ok(())
    }

    async fn current_focus(&self) -> Option<FocusEvent> {
        self.current_focus.read().await.clone()
    }

    async fn subscribe(&self, callback: Box<dyn Fn(FocusEvent) + Send + Sync>) {
        self.subscribers.write().await.push(callback);
    }
}

impl Default for FocusTrackerImpl {
    fn default() -> Self {
        Self::new()
    }
}

/// AT-SPI focus tracker (when AT-SPI is enabled)
#[cfg(feature = "atspi")]
pub mod atspi_focus {
    use super::*;
    use atspi::{Accessible, EventListener};
    use futures::StreamExt;

    /// AT-SPI focus tracker
    pub struct AtspiFocusTracker {
        tracker: Arc<FocusTrackerImpl>,
        listener: Option<EventListener>,
    }

    impl AtspiFocusTracker {
        /// Create a new AT-SPI focus tracker
        pub fn new(tracker: Arc<FocusTrackerImpl>) -> Self {
            Self {
                tracker,
                listener: None,
            }
        }

        /// Start listening for focus events
        pub async fn start(&mut self) -> Result<()> {
            let tracker = self.tracker.clone();
            
            let listener = atspi::event_listener()
                .event_type("focus:")
                .handler(move |event| {
                    let tracker = tracker.clone();
                    tokio::spawn(async move {
                        if let Ok(focus_event) = Self::convert_event(event).await {
                            tracker.update_focus(focus_event).await;
                        }
                    });
                })
                .build()
                .await?;

            listener.start().await?;
            self.listener = Some(listener);
            self.tracker.start().await?;
            Ok(())
        }

        /// Stop listening
        pub async fn stop(&mut self) -> Result<()> {
            if let Some(listener) = self.listener.take() {
                listener.stop().await?;
            }
            self.tracker.stop().await?;
            Ok(())
        }

        async fn convert_event(event: atspi::Event) -> Result<FocusEvent> {
            let accessible = event.source();
            let role = accessible.role().await?;
            let name = accessible.name().await.ok();
            let description = accessible.description().await.ok();
            let states = accessible.state_set().await?;
            let bounds = accessible.extents(atspi::CoordType::Screen).await.ok();
            let parent = accessible.parent().await;
            let window_title = parent.and_then(|p| p.name().await.ok());
            let application = accessible.application().await.and_then(|a| a.name().await.ok());

            Ok(FocusEvent {
                timestamp: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_millis() as u64,
                object_path: accessible.path().to_string(),
                role: role.into(),
                name,
                description,
                states: states.into_iter().map(|s| s.into()).collect(),
                relations: vec![],
                bounds: bounds.map(|b| b.into()),
                window_title,
                application,
            })
        }
    }
}