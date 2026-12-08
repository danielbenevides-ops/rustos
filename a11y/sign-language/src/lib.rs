//! Sign Language Avatar Service for RustOS
//!
//! Provides sign language translation using Jester avatar

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{debug, info, warn};

use a11y_core::{A11yError, Result};
use a11y_core::config::{SignLanguageConfig, SignLanguageEngine, AvatarConfig, SignTranslationConfig, SignDisplayConfig, SkinTone, ClothingStyle, AvatarSize, AvatarPosition, SignWindowMode, TextPosition};
use a11y_core::events::{EventBus, A11yEvent};
use a11y_core::registry::SharedServiceRegistry;
use a11y_core::traits::{A11yService, SignLanguage, ServiceHealth};
use a11y_core::wayland::{WaylandManager, Layer, KeyboardMode};

/// Sign language service implementation
pub struct SignLanguageService {
    config: SignLanguageConfig,
    registry: Arc<SharedServiceRegistry>,
    event_bus: Arc<EventBus>,
    running: Arc<RwLock<bool>>,
    wayland_manager: Option<Arc<WaylandManager>>,
    avatar_surface_id: Arc<RwLock<Option<String>>>,
    current_translation: Arc<RwLock<String>>,
}

impl SignLanguageService {
    /// Create a new sign language service
    pub async fn new(
        config: serde_json::Value,
        registry: Arc<SharedServiceRegistry>,
        event_bus: Arc<EventBus>,
    ) -> Result<Self> {
        let sl_config: SignLanguageConfig = serde_json::from_value(config)?;

        // Get Wayland manager from registry
        let wayland_manager = registry.get("wayland-manager").await;

        Ok(Self {
            config: sl_config,
            registry,
            event_bus,
            running: Arc::new(RwLock::new(false)),
            wayland_manager,
            avatar_surface_id: Arc::new(RwLock::new(None)),
            current_translation: Arc::new(RwLock::new(String::new())),
        })
    }

    /// Start the sign language service
    pub async fn start(&self) -> Result<()> {
        if *self.running.read().await {
            return Ok(());
        }

        // Create Wayland surface for avatar
        if let Some(wayland) = &self.wayland_manager {
            self.create_avatar_surface(wayland).await?;
        }

        // Start Jester if enabled
        if self.config.engine == SignLanguageEngine::Jester {
            self.start_jester().await?;
        }

        *self.running.write().await = true;
        self.event_bus.emit_async(A11yEvent::SignLanguageStarted).await;
        info!("Sign language service started");
        Ok(())
    }

    /// Stop the sign language service
    pub async fn stop(&self) -> Result<()> {
        if !*self.running.read().await {
            return Ok(());
        }

        // Stop Jester
        self.stop_jester().await?;

        // Destroy Wayland surface
        self.destroy_avatar_surface().await?;

        *self.running.write().await = false;
        self.event_bus.emit_async(A11yEvent::SignLanguageStopped).await;
        info!("Sign language service stopped");
        Ok(())
    }

    /// Create avatar surface
    async fn create_avatar_surface(&self, wayland: &WaylandManager) -> Result<()> {
        let id = wayland.create_avatar_layer(
            self.config.display.width,
            self.config.display.height,
        ).await?;
        *self.avatar_surface_id.write().await = Some(id);
        Ok(())
    }

    /// Destroy avatar surface
    async fn destroy_avatar_surface(&self) -> Result<()> {
        if let Some(wayland) = &self.wayland_manager {
            if let Some(id) = self.avatar_surface_id.read().await.as_ref() {
                wayland.destroy_surface(id).await?;
            }
        }
        Ok(())
    }

    /// Start Jester
    async fn start_jester(&self) -> Result<()> {
        // Jester would be started as a separate process
        // For now, just log
        info!("Starting Jester sign language avatar");
        Ok(())
    }

    /// Stop Jester
    async fn stop_jester(&self) -> Result<()> {
        info!("Stopping Jester sign language avatar");
        Ok(())
    }

    /// Render avatar frame
    async fn render_avatar(&self, text: &str) -> Result<()> {
        // Would render sign language animation to Wayland surface
        // This is a placeholder for actual rendering logic
        *self.current_translation.write().await = text.to_string();
        Ok(())
    }

    /// Check if running
    pub fn is_running(&self) -> bool {
        *self.running.blocking_read()
    }
}

impl A11yService for SignLanguageService {
    fn name(&self) -> &str {
        "sign-language"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn description(&self) -> &str {
        "Sign language avatar (Jester)"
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
            Ok(ServiceHealth::healthy("Sign language service running"))
        } else {
            Ok(ServiceHealth::unhealthy("Sign language service not running", HashMap::new()))
        }
    }

    fn config_schema(&self) -> serde_json::Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "enabled": {"type": "boolean"},
                "engine": {"type": "string", "enum": ["jester", "simax"]},
                "avatar": {"type": "object"},
                "translation": {"type": "object"},
                "display": {"type": "object"},
            }
        })
    }

    async fn update_config(&mut self, config: serde_json::Value) -> Result<()> {
        let new_config: SignLanguageConfig = serde_json::from_value(config)?;
        self.config = new_config;
        Ok(())
    }

    fn event_filter(&self) -> a11y_core::events::EventFilter {
        a11y_core::events::EventFilter::new()
            .with_category(a11y_core::events::EventCategory::SignLanguage)
    }

    async fn handle_event(&mut self, event: &A11yEvent) -> Result<()> {
        match event {
            A11yEvent::ScreenReaderFocusChanged(e) => {
                if self.config.display.show_text {
                    self.translate(&format!("{}, {}", e.element_role, e.element_name)).await?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

impl SignLanguage for SignLanguageService {
    async fn start(&self) -> Result<()> {
        if let Some(wayland) = &self.wayland_manager {
            if let Some(id) = self.avatar_surface_id.read().await.as_ref() {
                wayland.set_surface_visible(id, true).await?;
            }
        }
        self.event_bus.emit_async(A11yEvent::SignLanguageStarted).await;
        Ok(())
    }

    async fn stop(&self) -> Result<()> {
        if let Some(wayland) = &self.wayland_manager {
            if let Some(id) = self.avatar_surface_id.read().await.as_ref() {
                wayland.set_surface_visible(id, false).await?;
            }
        }
        self.event_bus.emit_async(A11yEvent::SignLanguageStopped).await;
        Ok(())
    }

    async fn translate(&self, text: &str) -> Result<()> {
        self.render_avatar(text).await?;
        self.event_bus.emit_async(A11yEvent::SignLanguageTranslation(text.to_string())).await;
        Ok(())
    }

    async fn set_avatar(&self, avatar: AvatarConfig) -> Result<()> {
        self.config.avatar = avatar.clone();
        self.event_bus.emit_async(A11yEvent::SignLanguageAvatarChanged(avatar)).await;
        Ok(())
    }

    async fn get_avatar(&self) -> Result<AvatarConfig> {
        Ok(self.config.avatar.clone())
    }

    async fn set_language(&self, lang: &str) -> Result<()> {
        self.config.translation.language = lang.to_string();
        Ok(())
    }

    async fn set_speed(&self, speed: f32) -> Result<()> {
        self.config.translation.speed = speed.clamp(0.1, 3.0);
        Ok(())
    }

    async fn replay(&self) -> Result<()> {
        let text = self.current_translation.read().await.clone();
        if !text.is_empty() {
            self.translate(&text).await?;
        }
        Ok(())
    }

    async fn set_show_text(&self, show: bool) -> Result<()> {
        self.config.display.show_text = show;
        Ok(())
    }
}