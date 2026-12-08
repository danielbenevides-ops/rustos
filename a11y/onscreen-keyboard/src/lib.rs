//! On-Screen Keyboard Service for RustOS
//!
//! Provides virtual keyboard using squeekboard and maliit

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{debug, info, warn};

use a11y_core::{A11yError, Result};
use a11y_core::config::{OnscreenKeyboardConfig, KeyboardLayout, KeyboardTheme, KeyboardSize, KeyboardPosition};
use a11y_core::events::{EventBus, A11yEvent};
use a11y_core::registry::SharedServiceRegistry;
use a11y_core::traits::{A11yService, OnscreenKeyboard, ServiceHealth};
use a11y_core::wayland::KeyboardMode;

/// On-screen keyboard service implementation
pub struct OnscreenKeyboardService {
    config: OnscreenKeyboardConfig,
    registry: Arc<SharedServiceRegistry>,
    event_bus: Arc<EventBus>,
    running: Arc<RwLock<bool>>,
    wayland_manager: Option<Arc<a11y_core::wayland::WaylandManager>>,
    keyboard_surface_id: Arc<RwLock<Option<String>>>,
    visible: Arc<RwLock<bool>>,
    current_layout: Arc<RwLock<String>>,
    current_theme: Arc<RwLock<KeyboardTheme>>,
}

impl OnscreenKeyboardService {
    /// Create a new on-screen keyboard service
    pub async fn new(
        config: serde_json::Value,
        registry: Arc<SharedServiceRegistry>,
        event_bus: Arc<EventBus>,
    ) -> Result<Self> {
        let kb_config: OnscreenKeyboardConfig = serde_json::from_value(config)?;

        // Get Wayland manager from registry
        let wayland_manager = registry.get("wayland-manager").await;

        Ok(Self {
            config: kb_config,
            registry,
            event_bus,
            running: Arc::new(RwLock::new(false)),
            wayland_manager,
            keyboard_surface_id: Arc::new(RwLock::new(None)),
            visible: Arc::new(RwLock::new(false)),
            current_layout: Arc::new(RwLock::new(kb_config.layout.name.clone())),
            current_theme: Arc::new(RwLock::new(kb_config.theme.clone())),
        })
    }

    /// Start the on-screen keyboard
    pub async fn start(&self) -> Result<()> {
        if *self.running.read().await {
            return Ok(());
        }

        // Start squeekboard if enabled
        if self.config.engine == a11y_core::config::OnscreenKeyboardEngine::Squeekboard {
            self.start_squeekboard().await?;
        }

        // Create Wayland surface for keyboard
        if let Some(wayland) = &self.wayland_manager {
            self.create_keyboard_surface(wayland).await?;
        }

        *self.running.write().await = true;
        self.event_bus.emit_async(A11yEvent::KeyboardShown).await;
        info!("On-screen keyboard started");
        Ok(())
    }

    /// Stop the on-screen keyboard
    pub async fn stop(&self) -> Result<()> {
        if !*self.running.read().await {
            return Ok(());
        }

        // Stop squeekboard
        self.stop_squeekboard().await?;

        // Destroy Wayland surface
        self.destroy_keyboard_surface().await?;

        *self.running.write().await = false;
        *self.visible.write().await = false;
        self.event_bus.emit_async(A11yEvent::KeyboardHidden).await;
        info!("On-screen keyboard stopped");
        Ok(())
    }

    /// Start squeekboard
    async fn start_squeekboard(&self) -> Result<()> {
        tokio::process::Command::new("squeekboard")
            .spawn()
            .map_err(|e| A11yError::Internal(format!("Failed to start squeekboard: {}", e)))?;

        Ok(())
    }

    /// Stop squeekboard
    async fn stop_squeekboard(&self) -> Result<()> {
        tokio::process::Command::new("pkill")
            .arg("squeekboard")
            .status()
            .await
            .map_err(|e| A11yError::Internal(format!("Failed to stop squeekboard: {}", e)))?;
        Ok(())
    }

    /// Create Wayland surface for keyboard
    async fn create_keyboard_surface(&self, wayland: &a11y_core::wayland::WaylandManager) -> Result<()> {
        let width = (1920 * self.config.size.width_percent as u32 / 100) as u32;
        let height = (1080 * self.config.size.height_percent as u32 / 100) as u32;

        let id = wayland.create_keyboard_layer(width, height).await?;
        *self.keyboard_surface_id.write().await = Some(id);
        Ok(())
    }

    /// Destroy keyboard surface
    async fn destroy_keyboard_surface(&self) -> Result<()> {
        if let Some(wayland) = &self.wayland_manager {
            if let Some(id) = self.keyboard_surface_id.read().await.as_ref() {
                wayland.destroy_surface(id).await?;
            }
        }
        Ok(())
    }

    /// Render keyboard to surface
    async fn render_keyboard(&self) -> Result<()> {
        // Would render keyboard using GTK/cairo or similar
        // This is a placeholder for the actual rendering logic
        Ok(())
    }

    /// Check if running
    pub fn is_running(&self) -> bool {
        *self.running.blocking_read()
    }
}

impl A11yService for OnscreenKeyboardService {
    fn name(&self) -> &str {
        "onscreen-keyboard"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn description(&self) -> &str {
        "On-screen keyboard (squeekboard, maliit)"
    }

    async fn initialize(&mut self) -> Result<()> {
        Ok(())
    }

    async fn start(&mut self) -> Result<()> {
        self.start().await
    }

    async fn stop(&mut self) -> Result<()> {
        self.stop().await
    }

    fn is_running(&self) -> bool {
        self.is_running()
    }

    async fn health_check(&self) -> Result<ServiceHealth> {
        if self.is_running() {
            Ok(ServiceHealth::healthy("On-screen keyboard running"))
        } else {
            Ok(ServiceHealth::unhealthy("On-screen keyboard not running", HashMap::new()))
        }
    }

    fn config_schema(&self) -> serde_json::Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "enabled": {"type": "boolean"},
                "engine": {"type": "string", "enum": ["squeekboard", "maliit", "onboard", "florence"]},
                "auto_show": {"type": "boolean"},
                "auto_hide": {"type": "boolean"},
                "layout": {"type": "string"},
                "theme": {"type": "object"},
                "size": {"type": "object"},
                "position": {"type": "string", "enum": ["bottom", "top", "floating", "docked"]},
                "word_prediction": {"type": "boolean"},
                "swipe_typing": {"type": "boolean"},
            }
        })
    }

    async fn update_config(&mut self, config: serde_json::Value) -> Result<()> {
        let new_config: OnscreenKeyboardConfig = serde_json::from_value(config)?;
        self.config = new_config;
        Ok(())
    }

    fn event_filter(&self) -> a11y_core::events::EventFilter {
        a11y_core::events::EventFilter::new()
            .with_category(a11y_core::events::EventCategory::OnscreenKeyboard)
            .with_category(a11y_core::events::EventCategory::Wayland)
    }

    async fn handle_event(&mut self, event: &A11yEvent) -> Result<()> {
        match event {
            A11yEvent::WindowFocused(_) => {
                if self.config.auto_show && !*self.visible.read().await {
                    self.show().await?;
                }
            }
            A11yEvent::InputMethodChanged(e) => {
                if e.action == a11y_core::events::InputMethodAction::Activated {
                    if self.config.auto_show {
                        self.show().await?;
                    }
                } else if e.action == a11y_core::events::InputMethodAction::Deactivated {
                    if self.config.auto_hide {
                        self.hide().await?;
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
}

impl OnscreenKeyboard for OnscreenKeyboardService {
    async fn show(&self) -> Result<()> {
        if *self.visible.read().await {
            return Ok(());
        }

        *self.visible.write().await = true;

        if let Some(wayland) = &self.wayland_manager {
            if let Some(id) = self.keyboard_surface_id.read().await.as_ref() {
                wayland.set_surface_visible(id, true).await?;
            }
        }

        self.render_keyboard().await?;
        self.event_bus.emit_async(A11yEvent::KeyboardShown).await;
        Ok(())
    }

    async fn hide(&self) -> Result<()> {
        if !*self.visible.read().await {
            return Ok(());
        }

        *self.visible.write().await = false;

        if let Some(wayland) = &self.wayland_manager {
            if let Some(id) = self.keyboard_surface_id.read().await.as_ref() {
                wayland.set_surface_visible(id, false).await?;
            }
        }

        self.event_bus.emit_async(A11yEvent::KeyboardHidden).await;
        Ok(())
    }

    async fn toggle(&self) -> Result<()> {
        if *self.visible.read().await {
            self.hide().await
        } else {
            self.show().await
        }
    }

    async fn is_visible(&self) -> Result<bool> {
        Ok(*self.visible.read().await)
    }

    async fn set_layout(&self, layout: &str) -> Result<()> {
        *self.current_layout.write().await = layout.to_string();
        self.config.layout.name = layout.to_string();
        self.render_keyboard().await?;
        self.event_bus.emit_async(A11yEvent::KeyboardLayoutChanged(layout.to_string())).await;
        Ok(())
    }

    async fn get_layout(&self) -> Result<String> {
        Ok(self.current_layout.read().await.clone())
    }

    async fn set_theme(&self, theme: KeyboardTheme) -> Result<()> {
        *self.current_theme.write().await = theme.clone();
        self.config.theme = theme;
        self.render_keyboard().await?;
        self.event_bus.emit_async(A11yEvent::KeyboardThemeChanged(theme)).await;
        Ok(())
    }

    async fn get_theme(&self) -> Result<KeyboardTheme> {
        Ok(self.current_theme.read().await.clone())
    }

    async fn set_position(&self, position: KeyboardPosition) -> Result<()> {
        self.config.position = position;
        // Would reposition Wayland surface
        Ok(())
    }

    async fn set_size(&self, size: KeyboardSize) -> Result<()> {
        self.config.size = size;
        // Would resize Wayland surface
        Ok(())
    }

    async fn key_press(&self, key: &str, modifiers: &[&str]) -> Result<()> {
        // Send virtual keyboard event
        if let Some(wayland) = &self.wayland_manager {
            // wayland.send_key(key, modifiers, true).await?;
            // wayland.send_key(key, modifiers, false).await?;
        }

        self.event_bus.emit_async(A11yEvent::KeyboardKeyPressed(a11y_core::types::KeyEvent {
            key: key.to_string(),
            modifiers: modifiers.iter().map(|s| s.to_string()).collect(),
            is_press: true,
            repeat: false,
            timestamp: a11y_core::utils::timestamp_ms(),
        })).await;

        Ok(())
    }

    async fn set_word_prediction(&self, enabled: bool) -> Result<()> {
        self.config.word_prediction = enabled;
        Ok(())
    }

    async fn set_swipe_typing(&self, enabled: bool) -> Result<()> {
        self.config.swipe_typing = enabled;
        Ok(())
    }

    async fn show_emoji_panel(&self) -> Result<()> {
        // Would show emoji panel
        Ok(())
    }

    async fn show_clipboard_panel(&self) -> Result<()> {
        // Would show clipboard panel
        Ok(())
    }
}