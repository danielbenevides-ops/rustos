//! AT-SPI client for screen reader

#[cfg(feature = "atspi")]
use atspi::{Accessible, EventListener, Connection};
#[cfg(feature = "atspi")]
use futures::StreamExt;
use std::sync::Arc;
use tokio::sync::RwLock;
use a11y_core::Result;
use crate::types::FocusEvent;
use crate::focus_tracker::FocusTracker;
use crate::cursor_tracker::CursorTracker;
use a11y_core::atspi_bridge::AtspiBridge;
use tracing::{debug, info, warn};

/// AT-SPI client for screen reader
#[cfg(feature = "atspi")]
pub struct AtspiClient {
    bridge: Arc<AtspiBridge>,
    focus_tracker: Arc<FocusTracker>,
    cursor_tracker: Arc<CursorTracker>,
    listener: Option<EventListener>,
    running: Arc<RwLock<bool>>,
    config: a11y_core::config::AtspiConfig,
}

#[cfg(feature = "atspi")]
impl AtspiClient {
    /// Create a new AT-SPI client
    pub async fn new(
        config: a11y_core::config::AtspiConfig,
        bridge: Arc<AtspiBridge>,
        focus_tracker: Arc<FocusTracker>,
        cursor_tracker: Arc<CursorTracker>,
    ) -> Result<Self> {
        Ok(Self {
            bridge,
            focus_tracker,
            cursor_tracker,
            listener: None,
            running: Arc::new(RwLock::new(false)),
            config,
        })
    }

    /// Start the AT-SPI client
    pub async fn start(&mut self) -> Result<()> {
        *self.running.write().await = true;
        
        // Set up event listener for focus events
        let focus_tracker = self.focus_tracker.clone();
        let bridge = self.bridge.clone();
        
        let listener = atspi::event_listener()
            .event_type("focus:")
            .handler(move |event| {
                let focus_tracker = focus_tracker.clone();
                let bridge = bridge.clone();
                tokio::spawn(async move {
                    if let Ok(focus_event) = Self::convert_focus_event(event, &bridge).await {
                        focus_tracker.update_focus(focus_event).await;
                    }
                });
            })
            .build()
            .await?;

        listener.start().await?;
        self.listener = Some(listener);
        
        info!("AT-SPI client started");
        Ok(())
    }

    /// Stop the AT-SPI client
    pub async fn stop(&mut self) -> Result<()> {
        *self.running.write().await = false;
        
        if let Some(listener) = self.listener.take() {
            listener.stop().await?;
        }
        
        info!("AT-SPI client stopped");
        Ok(())
    }

    /// Convert AT-SPI event to focus event
    async fn convert_focus_event(
        event: atspi::Event,
        bridge: &Arc<AtspiBridge>,
    ) -> Result<FocusEvent> {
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

    /// Get accessible object at path
    pub async fn get_accessible(&self, path: &str) -> Result<Option<Accessible>> {
        self.bridge.get_accessible(path).await
    }

    /// Get accessible object at screen coordinates
    pub async fn get_accessible_at_point(&self, x: i32, y: i32) -> Result<Option<Accessible>> {
        self.bridge.get_accessible_at_point(x, y).await
    }
}

/// Stub for when AT-SPI is not enabled
#[cfg(not(feature = "atspi"))]
pub struct AtspiClient;

#[cfg(not(feature = "atspi"))]
impl AtspiClient {
    pub async fn new(
        _config: a11y_core::config::AtspiConfig,
        _bridge: Arc<()>,
        _focus_tracker: Arc<FocusTracker>,
        _cursor_tracker: Arc<CursorTracker>,
    ) -> Result<Self> {
        Err(a11y_core::A11yError::FeatureDisabled("atspi".to_string()))
    }

    pub async fn start(&mut self) -> Result<()> { Ok(()) }
    pub async fn stop(&mut self) -> Result<()> { Ok(()) }
}