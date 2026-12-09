//! Virtual keyboard implementation

use std::sync::Arc;
use tokio::sync::RwLock;
use a11y_core::Result;
use crate::types::{KeyboardState, KeyboardStatus, Rectangle, PanelPosition, VirtualKeyboardMessage, KeyEvent};
use crate::config::VirtualKeyboardConfig;
use crate::key_layout::KeyLayoutManager;
use crate::key_handler::KeyHandler;
use tracing::{debug, info};

/// Virtual keyboard
pub struct VirtualKeyboard {
    config: Arc<RwLock<VirtualKeyboardConfig>>,
    state: Arc<RwLock<KeyboardState>>,
    layout_manager: Arc<KeyLayoutManager>,
    key_handler: Arc<KeyHandler>,
    bounds: Arc<RwLock<Option<Rectangle>>>,
    input_rectangle: Arc<RwLock<Option<Rectangle>>>,
    panel_position: Arc<RwLock<PanelPosition>>,
    callbacks: Arc<RwLock<Vec<Box<dyn Fn(KeyboardState) + Send + Sync>>>>,
    running: Arc<RwLock<bool>>,
}

impl VirtualKeyboard {
    /// Create a new virtual keyboard
    pub fn new() -> Self {
        let layout_manager = Arc::new(KeyLayoutManager::new("us".to_string()));
        let key_handler = Arc::new(KeyHandler::new());
        
        Self {
            config: Arc::new(RwLock::new(VirtualKeyboardConfig::default())),
            state: Arc::new(RwLock::new(KeyboardState::Hidden)),
            layout_manager,
            key_handler,
            bounds: Arc::new(RwLock::new(None)),
            input_rectangle: Arc::new(RwLock::new(None)),
            panel_position: Arc::new(RwLock::new(PanelPosition::Bottom)),
            callbacks: Arc::new(RwLock::new(Vec::new())),
            running: Arc::new(RwLock::new(false)),
        }
    }

    /// Initialize virtual keyboard
    pub async fn initialize(&self, config: &VirtualKeyboardConfig) -> Result<()> {
        *self.config.write().await = config.clone();
        
        // Set default layout
        if let Err(e) = self.layout_manager.set_layout(&config.default_layout).await {
            tracing::warn!("Failed to set default layout: {}", e);
        }
        
        info!("Virtual keyboard initialized");
        Ok(())
    }

    /// Start virtual keyboard
    pub async fn start(&self) -> Result<()> {
        *self.running.write().await = true;
        
        // Start key handler
        self.key_handler.start().await?;
        
        // Set initial state
        if *self.config.read().await.enabled {
            *self.state.write().await = KeyboardState::Hidden;
        }
        
        info!("Virtual keyboard started");
        Ok(())
    }

    /// Stop virtual keyboard
    pub async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;
        
        self.key_handler.stop().await?;
        self.hide().await?;
        
        info!("Virtual keyboard stopped");
        Ok(())
    }

    /// Show keyboard
    pub async fn show(&self) -> Result<()> {
        let mut state = self.state.write().await;
        if *state != KeyboardState::Visible && *state != KeyboardState::Showing {
            *state = KeyboardState::Showing;
            self.notify_state_change(*state).await;
            
            // Animate show
            tokio::time::sleep(std::time::Duration::from_millis(150)).await;
            
            *state = KeyboardState::Visible;
            self.notify_state_change(*state).await;
            
            info!("Keyboard shown");
        }
        Ok(())
    }

    /// Hide keyboard
    pub async fn hide(&self) -> Result<()> {
        let mut state = self.state.write().await;
        if *state != KeyboardState::Hidden && *state != KeyboardState::Hiding {
            *state = KeyboardState::Hiding;
            self.notify_state_change(*state).await;
            
            // Animate hide
            tokio::time::sleep(std::time::Duration::from_millis(150)).await;
            
            *state = KeyboardState::Hidden;
            self.notify_state_change(*state).await;
            
            info!("Keyboard hidden");
        }
        Ok(())
    }

    /// Toggle keyboard visibility
    pub async fn toggle(&self) -> Result<bool> {
        let state = *self.state.read().await;
        match state {
            KeyboardState::Visible | KeyboardState::Showing => {
                self.hide().await?;
                Ok(false)
            }
            KeyboardState::Hidden | KeyboardState::Hiding => {
                self.show().await?;
                Ok(true)
            }
        }
    }

    /// Set layout
    pub async fn set_layout(&self, layout: &str) -> Result<()> {
        self.layout_manager.set_layout(layout).await?;
        info!("Layout changed to: {}", layout);
        Ok(())
    }

    /// Get current layout
    pub async fn current_layout(&self) -> String {
        self.layout_manager.current_layout().await.name
    }

    /// Get available layouts
    pub async fn available_layouts(&self) -> Vec<String> {
        self.layout_manager.available_layouts().await
    }

    /// Set bounds
    pub async fn set_bounds(&self, bounds: Rectangle) {
        *self.bounds.write().await = Some(bounds);
    }

    /// Get bounds
    pub async fn bounds(&self) -> Option<Rectangle> {
        *self.bounds.read().await
    }

    /// Set input rectangle (area to avoid)
    pub async fn set_input_rectangle(&self, rect: Rectangle) {
        *self.input_rectangle.write().await = Some(rect);
    }

    /// Get input rectangle
    pub async fn input_rectangle(&self) -> Option<Rectangle> {
        *self.input_rectangle.read().await
    }

    /// Set panel position
    pub async fn set_panel_position(&self, position: PanelPosition) {
        *self.panel_position.write().await = position;
    }

    /// Get panel position
    pub async fn panel_position(&self) -> PanelPosition {
        *self.panel_position.read().await
    }

    /// Get status
    pub async fn status(&self) -> KeyboardStatus {
        KeyboardStatus {
            state: *self.state.read().await,
            layout: self.current_layout().await,
            available_layouts: self.available_layouts().await,
            modifiers: self.key_handler.modifier_state().await.active(),
            bounds: self.bounds().await,
            input_rectangle: self.input_rectangle().await,
            panel_position: self.panel_position().await,
        }
    }

    /// Register state change callback
    pub async fn on_state_change(&self, callback: Box<dyn Fn(KeyboardState) + Send + Sync>) {
        self.callbacks.write().await.push(callback);
    }

    /// Notify state change
    async fn notify_state_change(&self, new_state: KeyboardState) {
        let callbacks = self.callbacks.read().await;
        for callback in callbacks.iter() {
            callback(new_state);
        }
    }

    /// Handle virtual keyboard protocol message
    pub async fn handle_message(&self, message: VirtualKeyboardMessage) -> Result<Option<VirtualKeyboardMessage>> {
        match message {
            VirtualKeyboardMessage::Show { layout } => {
                if let Some(layout) = layout {
                    self.set_layout(&layout).await?;
                }
                self.show().await?;
            }
            VirtualKeyboardMessage::Hide => {
                self.hide().await?;
            }
            VirtualKeyboardMessage::SetLayout { layout } => {
                self.set_layout(&layout).await?;
            }
            VirtualKeyboardMessage::SetInputRectangle { rectangle } => {
                self.set_input_rectangle(rectangle).await;
            }
            VirtualKeyboardMessage::SetPanelPosition { position } => {
                self.set_panel_position(position).await;
            }
            VirtualKeyboardMessage::GetStatus => {
                return Ok(Some(VirtualKeyboardMessage::Status(self.status().await)));
            }
            _ => {}
        }
        Ok(None)
    }

    /// Handle key press from UI
    pub async fn key_press(&self, key_event: KeyEvent) -> Result<()> {
        self.key_handler.handle_key_press(key_event).await
    }

    /// Handle key release from UI
    pub async fn key_release(&self, key_event: KeyEvent) -> Result<()> {
        self.key_handler.handle_key_release(key_event).await
    }

    /// Handle key repeat from UI
    pub async fn key_repeat(&self, key_event: KeyEvent) -> Result<()> {
        self.key_handler.handle_key_repeat(key_event).await
    }

    /// Get layout manager
    pub fn layout_manager(&self) -> Arc<KeyLayoutManager> {
        self.layout_manager.clone()
    }

    /// Get key handler
    pub fn key_handler(&self) -> Arc<KeyHandler> {
        self.key_handler.clone()
    }
}

impl Default for VirtualKeyboard {
    fn default() -> Self {
        Self::new()
    }
}