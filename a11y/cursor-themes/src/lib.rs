//! Cursor Themes Service for RustOS
//!
//! Provides cursor theme and size management

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{debug, info, warn};

use a11y_core::{A11yError, Result};
use a11y_core::config::{CursorThemeConfig, CursorColors, CursorAnimationConfig};
use a11y_core::events::{EventBus, A11yEvent};
use a11y_core::registry::SharedServiceRegistry;
use a11y_core::traits::{A11yService, CursorTheme, ServiceHealth};
use a11y_core::utils::run_command;

/// Cursor themes service implementation
pub struct CursorThemeService {
    config: CursorThemeConfig,
    registry: Arc<SharedServiceRegistry>,
    event_bus: Arc<EventBus>,
    running: Arc<RwLock<bool>>,
    gtk_integration: Option<Arc<a11y_core::gtk_integration::GtkIntegration>>,
}

impl CursorThemeService {
    /// Create a new cursor theme service
    pub async fn new(
        config: serde_json::Value,
        registry: Arc<SharedServiceRegistry>,
        event_bus: Arc<EventBus>,
    ) -> Result<Self> {
        let cursor_config: CursorThemeConfig = serde_json::from_value(config)?;

        // Get GTK integration from registry
        let gtk_integration = registry.get("gtk-integration").await;

        Ok(Self {
            config: cursor_config,
            registry,
            event_bus,
            running: Arc::new(RwLock::new(false)),
            gtk_integration,
        })
    }

    /// Start the cursor theme service
    pub async fn start(&self) -> Result<()> {
        if *self.running.read().await {
            return Ok(());
        }

        self.apply_cursor_theme().await?;
        self.apply_cursor_size().await?;
        self.apply_large_cursor().await?;
        self.apply_cursor_colors().await?;
        self.apply_cursor_animation().await?;

        *self.running.write().await = true;
        info!("Cursor themes service started");
        Ok(())
    }

    /// Stop the cursor theme service
    pub async fn stop(&self) -> Result<()> {
        if !*self.running.read().await {
            return Ok(());
        }

        *self.running.write().await = false;
        info!("Cursor themes service stopped");
        Ok(())
    }

    /// Apply cursor theme
    async fn apply_cursor_theme(&self) -> Result<()> {
        run_command("gsettings", &["set", "org.gnome.desktop.interface", "cursor-theme", &self.config.theme]).ok();
        run_command("gsettings", &["set", "org.gnome.desktop.interface", "cursor-size", &self.config.size.to_string()]).ok();

        Ok(())
    }

    /// Apply cursor size
    async fn apply_cursor_size(&self) -> Result<()> {
        run_command("gsettings", &["set", "org.gnome.desktop.interface", "cursor-size", &self.config.size.to_string()]).ok();
        Ok(())
    }

    /// Apply large cursor
    async fn apply_large_cursor(&self) -> Result<()> {
        if self.config.large_cursor {
            run_command("gsettings", &["set", "org.gnome.desktop.interface", "cursor-size", &self.config.large_cursor_size.to_string()]).ok();
        }
        Ok(())
    }

    /// Apply cursor colors
    async fn apply_cursor_colors(&self) -> Result<()> {
        if self.config.cursor_colors.enabled {
            // Custom cursor colors would require custom cursor theme
            // For now, just log
            debug!("Custom cursor colors: fg={:?}, bg={:?}", self.config.cursor_colors.foreground, self.config.cursor_colors.background);
        }
        Ok(())
    }

    /// Apply cursor animation
    async fn apply_cursor_animation(&self) -> Result<()> {
        if self.config.animation.enabled {
            run_command("gsettings", &["set", "org.gnome.desktop.interface", "cursor-blink", "true"]).ok();
            run_command("gsettings", &["set", "org.gnome.desktop.interface", "cursor-blink-time", &self.config.animation.blink_rate.to_string()]).ok();
            if self.config.animation.blink_timeout > 0 {
                run_command("gsettings", &["set", "org.gnome.desktop.interface", "cursor-blink-timeout", &self.config.animation.blink_timeout.to_string()]).ok();
            }
        } else {
            run_command("gsettings", &["set", "org.gnome.desktop.interface", "cursor-blink", "false"]).ok();
        }
        Ok(())
    }

    /// Check if running
    pub fn is_running(&self) -> bool {
        *self.running.blocking_read()
    }
}

impl A11yService for CursorThemeService {
    fn name(&self) -> &str {
        "cursor-themes"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn description(&self) -> &str {
        "Cursor themes and size management"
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
            Ok(ServiceHealth::healthy("Cursor themes service running"))
        } else {
            Ok(ServiceHealth::unhealthy("Cursor themes service not running", HashMap::new()))
        }
    }

    fn config_schema(&self) -> serde_json::Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "enabled": {"type": "boolean"},
                "theme": {"type": "string"},
                "size": {"type": "integer", "minimum": 16, "maximum": 128},
                "large_cursor": {"type": "boolean"},
                "large_cursor_size": {"type": "integer", "minimum": 16, "maximum": 128},
                "cursor_colors": {"type": "object"},
                "animation": {"type": "object"},
            }
        })
    }

    async fn update_config(&mut self, config: serde_json::Value) -> Result<()> {
        let new_config: CursorThemeConfig = serde_json::from_value(config)?;
        self.config = new_config;
        if self.is_running() {
            self.apply_cursor_theme().await?;
            self.apply_cursor_size().await?;
            self.apply_large_cursor().await?;
            self.apply_cursor_colors().await?;
            self.apply_cursor_animation().await?;
        }
        Ok(())
    }

    fn event_filter(&self) -> a11y_core::events::EventFilter {
        a11y_core::events::EventFilter::new()
            .with_category(a11y_core::events::EventCategory::Cursor)
    }

    async fn handle_event(&mut self, _event: &A11yEvent) -> Result<()> {
        Ok(())
    }
}

impl CursorTheme for CursorThemeService {
    async fn set_theme(&self, theme: &str) -> Result<()> {
        self.config.theme = theme.to_string();
        self.apply_cursor_theme().await?;
        self.event_bus.emit_async(A11yEvent::CursorThemeChanged(theme.to_string())).await;
        Ok(())
    }

    async fn get_theme(&self) -> Result<String> {
        Ok(self.config.theme.clone())
    }

    async fn list_themes(&self) -> Result<Vec<String>> {
        // Would scan cursor theme directories
        let mut themes = vec!["Adwaita".to_string(), "DMZ-White".to_string(), "DMZ-Black".to_string()];
        themes.extend(self.config.custom_cursors.keys().cloned());
        Ok(themes)
    }

    async fn set_size(&self, size: u32) -> Result<()> {
        self.config.size = size.clamp(16, 128);
        self.apply_cursor_size().await?;
        self.event_bus.emit_async(A11yEvent::CursorSizeChanged(self.config.size)).await;
        Ok(())
    }

    async fn get_size(&self) -> Result<u32> {
        Ok(self.config.size)
    }

    async fn set_large_cursor(&self, enabled: bool) -> Result<()> {
        self.config.large_cursor = enabled;
        self.apply_large_cursor().await?;
        self.event_bus.emit_async(A11yEvent::CursorLargeToggled(enabled)).await;
        Ok(())
    }

    async fn set_colors(&self, foreground: String, background: String) -> Result<()> {
        self.config.cursor_colors.enabled = true;
        // Parse colors from strings
        self.config.cursor_colors.foreground = a11y_core::types::Color::rgb(255, 255, 255); // placeholder
        self.config.cursor_colors.background = a11y_core::types::Color::rgb(0, 0, 0); // placeholder
        self.apply_cursor_colors().await?;
        self.event_bus.emit_async(A11yEvent::CursorColorsChanged(self.config.cursor_colors.clone())).await;
        Ok(())
    }

    async fn set_animation(&self, enabled: bool, blink_rate: u32) -> Result<()> {
        self.config.animation.enabled = enabled;
        self.config.animation.blink_rate = blink_rate;
        self.apply_cursor_animation().await?;
        Ok(())
    }
}