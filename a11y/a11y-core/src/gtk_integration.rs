//! GTK Integration for accessibility

#[cfg(feature = "gtk")]
use gtk4::{prelude::*, Application, CssProvider, Settings, StyleContext};
#[cfg(feature = "gtk")]
use libadwaita::{prelude::*, StyleManager};
#[cfg(feature = "gtk")]
use gtk4_layer_shell::{LayerShell, Edge, KeyboardMode};

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{debug, info, warn};

use crate::{A11yError, Result};
use crate::config::{GtkConfig, HighContrastConfig, CursorThemeConfig};
use crate::events::EventBus;
use crate::traits::{A11yService, ServiceHealth};

/// GTK Integration for accessibility themes and settings
pub struct GtkIntegration {
    config: GtkConfig,
    event_bus: Arc<EventBus>,
    running: Arc<RwLock<bool>>,
    #[cfg(feature = "gtk")]
    app: Option<Application>,
    #[cfg(feature = "gtk")]
    style_manager: Option<StyleManager>,
    high_contrast_config: Arc<RwLock<HighContrastConfig>>,
    cursor_config: Arc<RwLock<CursorThemeConfig>>,
}

impl GtkIntegration {
    /// Create a new GTK integration
    pub async fn new(
        config: GtkConfig,
        registry: Arc<crate::registry::SharedServiceRegistry>,
        event_bus: Arc<EventBus>,
    ) -> Result<Self> {
        #[cfg(feature = "gtk")]
        {
            // Initialize GTK
            let app = Application::builder()
                .application_id("org.rustos.a11y")
                .build();

            let style_manager = StyleManager::default();

            Ok(Self {
                config,
                event_bus,
                running: Arc::new(RwLock::new(false)),
                app: Some(app),
                style_manager: Some(style_manager),
                high_contrast_config: Arc::new(RwLock::new(HighContrastConfig::default())),
                cursor_config: Arc::new(RwLock::new(CursorThemeConfig::default())),
            })
        }

        #[cfg(not(feature = "gtk"))]
        {
            Err(A11yError::Unsupported("gtk feature not enabled".into()))
        }
    }

    /// Start GTK integration
    pub async fn start(&self) -> Result<()> {
        if *self.running.read().await {
            return Ok(());
        }

        #[cfg(feature = "gtk")]
        {
            self.apply_theme().await?;
            self.apply_font().await?;
            self.apply_cursor().await?;
            self.apply_high_contrast().await?;
            self.apply_modules().await?;

            // Set environment variables
            for (key, value) in &self.config.env_overrides {
                std::env::set_var(key, value);
            }
        }

        *self.running.write().await = true;
        info!("GTK integration started");
        Ok(())
    }

    /// Stop GTK integration
    pub async fn stop(&self) -> Result<()> {
        if !*self.running.read().await {
            return Ok(());
        }

        *self.running.write().await = false;
        info!("GTK integration stopped");
        Ok(())
    }

    /// Apply GTK theme
    async fn apply_theme(&self) -> Result<()> {
        #[cfg(feature = "gtk")]
        {
            if let Some(theme_name) = &self.config.theme_name {
                if let Some(style_manager) = &self.style_manager {
                    style_manager.set_theme_name(theme_name);
                }

                // Also set via CSS provider for immediate effect
                let css = format!("@import url('resource:///org/gtk/libgtk/theme/{}.css');", theme_name);
                let provider = CssProvider::new();
                provider.load_from_data(css.as_bytes());

                if let Some(display) = gtk4::gdk::Display::default() {
                    StyleContext::add_provider_for_display(
                        &display,
                        &provider,
                        gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
                    );
                }
            }
        }
        Ok(())
    }

    /// Apply font settings
    async fn apply_font(&self) -> Result<()> {
        #[cfg(feature = "gtk")]
        {
            if let Some(settings) = Settings::default() {
                if let Some(font_name) = &self.config.font_name {
                    let font = if let Some(size) = self.config.font_size {
                        format!("{} {}", font_name, size)
                    } else {
                        font_name.clone()
                    };
                    settings.set_gtk_font_name(&font);
                }

                settings.set_gtk_enable_animations(self.config.enable_animations);
                settings.set_gtk_enable_antialiasing(self.config.enable_antialiasing);
                settings.set_gtk_enable_hinting(self.config.enable_hinting);
                settings.set_gtk_xft_rgba(match self.config.rgba_order {
                    crate::config::RgbaOrder::Rgb => "rgb",
                    crate::config::RgbaOrder::Bgr => "bgr",
                    crate::config::RgbaOrder::Vrgb => "vrgb",
                    crate::config::RgbaOrder::Vbgr => "vbgr",
                });
            }
        }
        Ok(())
    }

    /// Apply cursor theme
    async fn apply_cursor(&self) -> Result<()> {
        #[cfg(feature = "gtk")]
        {
            if let Some(settings) = Settings::default() {
                if let Some(cursor_theme) = &self.config.cursor_theme {
                    settings.set_gtk_cursor_theme_name(cursor_theme);
                }

                if let Some(cursor_size) = self.config.cursor_size {
                    settings.set_gtk_cursor_theme_size(cursor_size);
                }
            }
        }
        Ok(())
    }

    /// Apply high contrast
    async fn apply_high_contrast(&self) -> Result<()> {
        #[cfg(feature = "gtk")]
        {
            let hc_config = self.high_contrast_config.read().await;
            if hc_config.enabled {
                if let Some(theme_name) = &hc_config.gtk_theme {
                    if let Some(style_manager) = &self.style_manager {
                        style_manager.set_theme_name(theme_name);
                    }
                }

                if let Some(settings) = Settings::default() {
                    settings.set_gtk_application_prefer_dark_theme(true);
                }
            }
        }
        Ok(())
    }

    /// Load GTK modules
    async fn apply_modules(&self) -> Result<()> {
        #[cfg(feature = "gtk")]
        {
            for module in &self.config.gtk_modules {
                // GTK modules are loaded via GTK_MODULES env var
                let current = std::env::var("GTK_MODULES").unwrap_or_default();
                let new = if current.is_empty() {
                    module.clone()
                } else {
                    format!("{}:{}", current, module)
                };
                std::env::set_var("GTK_MODULES", new);
            }
        }
        Ok(())
    }

    /// Set high contrast configuration
    pub async fn set_high_contrast_config(&self, config: HighContrastConfig) -> Result<()> {
        *self.high_contrast_config.write().await = config;
        self.apply_high_contrast().await
    }

    /// Set cursor configuration
    pub async fn set_cursor_config(&self, config: CursorThemeConfig) -> Result<()> {
        *self.cursor_config.write().await = config;
        self.apply_cursor().await
    }

    /// Create accessible window
    #[cfg(feature = "gtk")]
    pub fn create_window(&self, title: &str) -> gtk4::ApplicationWindow {
        let app = self.app.as_ref().unwrap();
        let window = gtk4::ApplicationWindow::builder()
            .application(app)
            .title(title)
            .default_width(800)
            .default_height(600)
            .build();

        // Set accessibility attributes
        window.set_accessible_role(gtk4::AccessibleRole::Dialog);
        window
    }

    /// Create accessible button
    #[cfg(feature = "gtk")]
    pub fn create_button(&self, label: &str, action: impl Fn() + 'static) -> gtk4::Button {
        let button = gtk4::Button::with_label(label);
        button.connect_clicked(move |_| action());
        button.set_accessible_role(gtk4::AccessibleRole::Button);
        button
    }

    /// Create live region for announcements
    #[cfg(feature = "gtk")]
    pub fn create_live_region(&self, polite: bool) -> gtk4::Label {
        let label = gtk4::Label::new(None);
        label.set_visible(false);
        label.set_accessible_role(gtk4::AccessibleRole::Status);
        if polite {
            label.set_property("live", "polite");
        } else {
            label.set_property("live", "assertive");
        }
        label
    }

    /// Announce to screen readers
    #[cfg(feature = "gtk")]
    pub fn announce(&self, message: &str, polite: bool) {
        if let Some(app) = &self.app {
            if let Some(window) = app.active_window() {
                if let Some(label) = window
                    .downcast_ref::<gtk4::ApplicationWindow>()
                    .and_then(|w| w.child())
                    .and_then(|c| c.downcast_ref::<gtk4::Box>())
                    .and_then(|b| b.first_child())
                    .and_then(|c| c.downcast_ref::<gtk4::Label>())
                {
                    label.set_text(message);
                    label.set_visible(true);

                    // Hide after delay
                    let label_clone = label.clone();
                    glib::timeout_add_seconds_local(3, move || {
                        label_clone.set_visible(false);
                        glib::ControlFlow::Break
                    });
                }
            }
        }
    }

    /// Check if running
    pub fn is_running(&self) -> bool {
        *self.running.blocking_read()
    }
}

impl crate::traits::A11yService for GtkIntegration {
    fn name(&self) -> &str {
        "gtk-integration"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn description(&self) -> &str {
        "GTK accessibility integration"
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
            Ok(ServiceHealth::healthy("GTK integration running"))
        } else {
            Ok(ServiceHealth::unhealthy("GTK integration not running", HashMap::new()))
        }
    }

    fn config_schema(&self) -> serde_json::Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "enabled": {"type": "boolean"},
                "theme_name": {"type": "string"},
                "icon_theme": {"type": "string"},
                "font_name": {"type": "string"},
                "font_size": {"type": "integer"},
                "cursor_theme": {"type": "string"},
                "cursor_size": {"type": "integer"},
                "enable_animations": {"type": "boolean"},
            }
        })
    }

    async fn update_config(&mut self, config: serde_json::Value) -> Result<()> {
        let new_config: GtkConfig = serde_json::from_value(config)?;
        self.config = new_config;
        if self.is_running() {
            self.apply_theme().await?;
            self.apply_font().await?;
            self.apply_cursor().await?;
        }
        Ok(())
    }

    fn event_filter(&self) -> crate::events::EventFilter {
        crate::events::EventFilter::new()
            .with_category(crate::events::EventCategory::HighContrast)
            .with_category(crate::events::EventCategory::Cursor)
    }

    async fn handle_event(&mut self, event: &crate::events::A11yEvent) -> Result<()> {
        use crate::events::A11yEvent;
        match event {
            A11yEvent::HighContrastEnabled(enabled) => {
                let mut hc_config = self.high_contrast_config.write().await;
                hc_config.enabled = *enabled;
                self.apply_high_contrast().await?;
            }
            A11yEvent::HighContrastThemeChanged(theme) => {
                let mut hc_config = self.high_contrast_config.write().await;
                hc_config.theme = *theme;
                self.apply_high_contrast().await?;
            }
            A11yEvent::CursorThemeChanged(theme) => {
                let mut cursor_config = self.cursor_config.write().await;
                cursor_config.theme = theme.clone();
                self.apply_cursor().await?;
            }
            A11yEvent::CursorSizeChanged(size) => {
                let mut cursor_config = self.cursor_config.write().await;
                cursor_config.size = *size;
                self.apply_cursor().await?;
            }
            _ => {}
        }
        Ok(())
    }
}