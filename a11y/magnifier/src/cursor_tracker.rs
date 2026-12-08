//! Cursor tracker for magnifier

use std::sync::Arc;
use tokio::sync::{RwLock, broadcast};
use a11y_core::Result;
use a11y_core::types::Point;
use crate::traits::CursorTracker;
use tracing::{debug, info};

/// Cursor tracker implementation
pub struct CursorTrackerImpl {
    current_position: Arc<RwLock<Option<Point>>>,
    subscribers: Arc<RwLock<Vec<Box<dyn Fn(Point) + Send + Sync>>>>,
    running: Arc<RwLock<bool>>,
    event_tx: broadcast::Sender<Point>,
}

impl CursorTrackerImpl {
    /// Create a new cursor tracker
    pub fn new() -> Self {
        let (event_tx, _) = broadcast::channel(100);
        Self {
            current_position: Arc::new(RwLock::new(None)),
            subscribers: Arc::new(RwLock::new(Vec::new())),
            running: Arc::new(RwLock::new(false)),
            event_tx,
        }
    }

    /// Update cursor position
    pub async fn update_position(&self, position: Point) {
        *self.current_position.write().await = Some(position);
        let _ = self.event_tx.send(position);
        self.notify_subscribers(position).await;
    }

    async fn notify_subscribers(&self, position: Point) {
        let subscribers = self.subscribers.read().await;
        for callback in subscribers.iter() {
            callback(position);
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

    async fn position(&self) -> Option<Point> {
        self.current_position.read().await.clone()
    }

    async fn subscribe(&self, callback: Box<dyn Fn(Point) + Send + Sync>) {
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
    use wayland_client::protocol::wl_pointer::WlPointer;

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
                    let position = Point { x: surface_x as f64, y: surface_y as f64 };
                    let tracker = self.tracker.clone();
                    tokio::spawn(async move {
                        tracker.update_position(position).await;
                    });
                }
                PointerEvent::Motion { surface_x, surface_y, .. } => {
                    let position = Point { x: surface_x as f64, y: surface_y as f64 };
                    let tracker = self.tracker.clone();
                    tokio::spawn(async move {
                        tracker.update_position(position).await;
                    });
                }
                PointerEvent::Leave { .. } => {
                    // Cursor left the surface
                }
                _ => {}
            }
        }
    }
}