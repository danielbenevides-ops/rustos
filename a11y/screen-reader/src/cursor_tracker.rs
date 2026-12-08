//! Cursor tracker for screen reader

use std::sync::Arc;
use tokio::sync::{RwLock, broadcast};
use a11y_core::Result;
use crate::types::{CursorEvent, CursorType, Point};
use crate::traits::CursorTracker;
use tracing::{debug, info};

/// Cursor tracker implementation
pub struct CursorTrackerImpl {
    current_cursor: Arc<RwLock<Option<CursorEvent>>>,
    subscribers: Arc<RwLock<Vec<Box<dyn Fn(CursorEvent) + Send + Sync>>>>,
    running: Arc<RwLock<bool>>,
    event_tx: broadcast::Sender<CursorEvent>,
}

impl CursorTrackerImpl {
    /// Create a new cursor tracker
    pub fn new() -> Self {
        let (event_tx, _) = broadcast::channel(100);
        Self {
            current_cursor: Arc::new(RwLock::new(None)),
            subscribers: Arc::new(RwLock::new(Vec::new())),
            running: Arc::new(RwLock::new(false)),
            event_tx,
        }
    }

    /// Update cursor position
    pub async fn update_cursor(&self, event: CursorEvent) {
        *self.current_cursor.write().await = Some(event.clone());
        let _ = self.event_tx.send(event.clone());
        self.notify_subscribers(event).await;
    }

    async fn notify_subscribers(&self, event: CursorEvent) {
        let subscribers = self.subscribers.read().await;
        for callback in subscribers.iter() {
            callback(event.clone());
        }
    }
}

#[async_trait::async_trait]
impl CursorTracker for CursorTrackerImpl {
    async fn start(&self) -> Result<()> {
        *self.running.write().await = true;
        info!("Cursor tracker started");
        Ok(())
    }

    async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;
        info!("Cursor tracker stopped");
        Ok(())
    }

    async fn current_position(&self) -> Option<CursorEvent> {
        self.current_cursor.read().await.clone()
    }

    async fn subscribe(&self, callback: Box<dyn Fn(CursorEvent) + Send + Sync>) {
        self.subscribers.write().await.push(callback);
    }
}

impl Default for CursorTrackerImpl {
    fn default() -> Self {
        Self::new()
    }
}

/// Wayland cursor tracker (when Wayland is enabled)
#[cfg(feature = "wayland")]
pub mod wayland_cursor {
    use super::*;
    use smithay_client_toolkit::seat::pointer::{PointerEvent, PointerHandler};
    use smithay_client_toolkit::seat::CursorShape;
    use wayland_client::protocol::wl_pointer::WlPointer;
    use wayland_client::Proxy;

    /// Wayland cursor tracker
    pub struct WaylandCursorTracker {
        tracker: Arc<CursorTrackerImpl>,
        pointer: Option<WlPointer>,
    }

    impl WaylandCursorTracker {
        /// Create a new Wayland cursor tracker
        pub fn new(tracker: Arc<CursorTrackerImpl>) -> Self {
            Self {
                tracker,
                pointer: None,
            }
        }

        /// Set the Wayland pointer
        pub fn set_pointer(&mut self, pointer: WlPointer) {
            self.pointer = Some(pointer);
        }

        /// Start tracking
        pub async fn start(&mut self) -> Result<()> {
            self.tracker.start().await?;
            Ok(())
        }

        /// Stop tracking
        pub async fn stop(&mut self) -> Result<()> {
            self.tracker.stop().await?;
            Ok(())
        }

        /// Handle pointer event
        pub fn handle_pointer_event(&self, event: PointerEvent) {
            match event {
                PointerEvent::Enter { surface_x, surface_y, .. } => {
                    let cursor_event = CursorEvent {
                        timestamp: current_timestamp(),
                        position: Point { x: surface_x as f64, y: surface_y as f64 },
                        cursor_type: CursorType::Default,
                        visible: true,
                        object_path: None,
                    };
                    let tracker = self.tracker.clone();
                    tokio::spawn(async move {
                        tracker.update_cursor(cursor_event).await;
                    });
                }
                PointerEvent::Motion { surface_x, surface_y, .. } => {
                    let cursor_event = CursorEvent {
                        timestamp: current_timestamp(),
                        position: Point { x: surface_x as f64, y: surface_y as f64 },
                        cursor_type: CursorType::Default,
                        visible: true,
                        object_path: None,
                    };
                    let tracker = self.tracker.clone();
                    tokio::spawn(async move {
                        tracker.update_cursor(cursor_event).await;
                    });
                }
                PointerEvent::Leave { .. } => {
                    let cursor_event = CursorEvent {
                        timestamp: current_timestamp(),
                        position: Point { x: 0.0, y: 0.0 },
                        cursor_type: CursorType::Default,
                        visible: false,
                        object_path: None,
                    };
                    let tracker = self.tracker.clone();
                    tokio::spawn(async move {
                        tracker.update_cursor(cursor_event).await;
                    });
                }
                _ => {}
            }
        }
    }

    fn current_timestamp() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64
    }
}