//! High Contrast Service for RustOS
//!
//! Provides high contrast theme support for GTK, Qt, and Wayland

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{debug, info, warn};

use a11y_core::{A11yError, Result};
use a11y_core::config::{HighContrastConfig, HighContrastTheme, CustomColorConfig, ApplyToConfig};
use a11y_core::events::{EventBus, A11yEvent};
use a11y_core::registry::SharedServiceRegistry;
use a11y_core::traits::{A11yService, HighContrast, ServiceHealth};
use a11y_core::utils::run_command;

/// High contrast service implementation
pub struct HighContrastService {
    config: HighContrastConfig,
    registry: Arc<SharedServiceRegistry>,
    event_bus: Arc<EventBus>,
    running: Arc<RwLock<bool>>,
    gtk_integration: Option<Arc<a11y_core::gtk_integration::GtkIntegration>>,
}

impl HighContrastService {
    /// Create a new high contrast service
    pub async fn new(
        config: serde_json::Value,
        registry: Arc<SharedServiceRegistry>,
        event_bus: Arc<EventBus>,
    ) -> Result<Self> {
        let hc_config: HighContrastConfig = serde_json::from_value(config)?;

        // Get GTK integration from registry
        let gtk_integration = registry.get("gtk-integration").await;

        Ok(Self {
            config: hc_config,
            registry,
            event_bus,
            running: Arc::new(RwLock::new(false)),
            gtk_integration,
        })
    }

    /// Start the high contrast service
    pub async fn start(&self) -> Result<()> {
        if *self.running.read().await {
            return Ok(());
        }

        if self.config.enabled {
            self.apply_high_contrast().await?;
        }

        *self.running.write().await = true;
        self.event_bus.emit_async(A11yEvent::HighContrastEnabled(true)).await;
        info!("High contrast service started");
        Ok(())
    }

    /// Stop the high contrast service
    pub async fn stop(&self) -> Result<()> {
        if !*self.running.read().await {
            return Ok(());
        }

        self.disable_high_contrast().await?;

        *self.running.write().await = false;
        self.event_bus.emit_async(A11yEvent::HighContrastEnabled(false)).await;
        info!("High contrast service stopped");
        Ok(())
    }

    /// Apply high contrast theme
    async fn apply_high_contrast(&self) -> Result<()> {
        // Apply to GTK
        if self.config.apply_to.gtk {
            self.apply_gtk_high_contrast().await?;
        }

        // Apply to Qt
        if self.config.apply_to.qt {
            self.apply_qt_high_contrast().await?;
        }

        // Apply to Wayland
        if self.config.apply_to.wayland {
            self.apply_wayland_high_contrast().await?;
        }

        // Apply to terminal
        if self.config.apply_to.terminal {
            self.apply_terminal_high_contrast().await?;
        }

        Ok(())
    }

    /// Disable high contrast
    async fn disable_high_contrast(&self) -> Result<()> {
        // Reset GTK theme
        if self.config.apply_to.gtk {
            if let Some(gtk) = &self.gtk_integration {
                // Reset to default theme
            }
        }

        // Reset Qt theme
        if self.config.apply_to.qt {
            run_command("qt5ct", &["--reset-theme"]).ok();
        }

        Ok(())
    }

    /// Apply GTK high contrast
    async fn apply_gtk_high_contrast(&self) -> Result<()> {
        let theme_name = match self.config.theme {
            HighContrastTheme::HighContrast => "HighContrast",
            HighContrastTheme::HighContrastInverse => "HighContrastInverse",
            HighContrastTheme::HighContrastLargePrint => "HighContrastLargePrint",
            HighContrastTheme::HighContrastWhiteOnBlack => "HighContrastWhiteOnBlack",
            HighContrastTheme::HighContrastBlackOnWhite => "HighContrastBlackOnWhite",
            HighContrastTheme::HighContrastYellowOnBlack => "HighContrastYellowOnBlack",
            HighContrastTheme::HighContrastBlackOnYellow => "HighContrastBlackOnYellow",
            HighContrastTheme::HighContrastGreenOnBlack => "HighContrastGreenOnBlack",
            HighContrastTheme::HighContrastBlackOnGreen => "HighContrastBlackOnGreen",
            HighContrastTheme::Custom(ref name) => name,
            HighContrastTheme::System => return Ok(()),
        };

        // Set GTK theme
        run_command("gsettings", &["set", "org.gnome.desktop.interface", "gtk-theme", theme_name]).ok();
        run_command("gsettings", &["set", "org.gnome.desktop.interface", "color-scheme", "prefer-dark"]).ok();

        // Apply custom colors if configured
        if self.config.theme == HighContrastTheme::Custom || !self.config.custom_colors.background.is_none() {
            self.apply_custom_gtk_colors().await?;
        }

        Ok(())
    }

    /// Apply custom GTK colors via CSS
    async fn apply_custom_gtk_colors(&self) -> Result<()> {
        let colors = &self.config.custom_colors;
        let mut css = String::new();

        css.push_str("@define-color bg_color ");
        css.push_str(&colors.background.map(|c| format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)).unwrap_or_else(|| "#000000".to_string()));
        css.push_str(";\n");

        css.push_str("@define-color fg_color ");
        css.push_str(&colors.foreground.map(|c| format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)).unwrap_or_else(|| "#ffffff".to_string()));
        css.push_str(";\n");

        css.push_str("@define-color selected_bg_color ");
        css.push_str(&colors.selection_bg.map(|c| format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)).unwrap_or_else(|| "#ffff00".to_string()));
        css.push_str(";\n");

        css.push_str("@define-color selected_fg_color ");
        css.push_str(&colors.selection_fg.map(|c| format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)).unwrap_or_else(|| "#000000".to_string()));
        css.push_str(";\n");

        // Write CSS file
        let css_path = dirs::config_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("."))
            .join("gtk-4.0/high-contrast.css");

        tokio::fs::create_dir_all(css_path.parent().unwrap()).await.ok();
        tokio::fs::write(&css_path, css).await?;

        // Load CSS via GTK
        run_command("gsettings", &["set", "org.gnome.desktop.interface", "gtk-theme", "HighContrast"]).ok();

        Ok(())
    }

    /// Apply Qt high contrast
    async fn apply_qt_high_contrast(&self) -> Result<()> {
        let theme_name = match self.config.theme {
            HighContrastTheme::HighContrast => "HighContrast",
            HighContrastTheme::HighContrastInverse => "HighContrastInverse",
            _ => "HighContrast",
        };

        run_command("qt5ct", &["--set-theme", theme_name]).ok();
        run_command("qt6ct", &["--set-theme", theme_name]).ok();

        Ok(())
    }

    /// Apply Wayland high contrast
    async fn apply_wayland_high_contrast(&self) -> Result<()> {
        // Would use Wayland protocol for theme switching
        // For now, set environment variable
        std::env::set_var("GTK_THEME", match self.config.theme {
            HighContrastTheme::HighContrast => "HighContrast",
            HighContrastTheme::HighContrastInverse => "HighContrastInverse",
            _ => "HighContrast",
        });

        Ok(())
    }

    /// Apply terminal high contrast
    async fn apply_terminal_high_contrast(&self) -> Result<()> {
        // Would apply to terminal emulators
        Ok(())
    }

    /// Check if running
    pub fn is_running(&self) -> bool {
        *self.running.blocking_read()
    }
}

impl A11yService for HighContrastService {
    fn name(&self) -> &str {
        "high-contrast"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn description(&self) -> &str {
        "High contrast themes (GTK, Qt, Wayland)"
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
            Ok(ServiceHealth::healthy("High contrast service running"))
        } else {
            Ok(ServiceHealth::unhealthy("High contrast service not running", HashMap::new()))
        }
    }

    fn config_schema(&self) -> serde_json::Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "enabled": {"type": "boolean"},
                "theme": {"type": "string", "enum": ["system", "high-contrast", "high-contrast-inverse", "high-contrast-large-print", "high-contrast-white-on-black", "high-contrast-black-on-white", "high-contrast-yellow-on-black", "high-contrast-black-on-yellow", "high-contrast-green-on-black", "high-contrast-black-on-green"]},
                "auto_detect": {"type": "boolean"},
                "custom_colors": {"type": "object"},
                "apply_to": {"type": "object"},
            }
        })
    }

    async fn update_config(&mut self, config: serde_json::Value) -> Result<()> {
        let new_config: HighContrastConfig = serde_json::from_value(config)?;
        self.config = new_config;
        if self.is_running() {
            self.apply_high_contrast().await?;
        }
        Ok(())
    }

    fn event_filter(&self) -> a11y_core::events::EventFilter {
        a11y_core::events::EventFilter::new()
            .with_category(a11y_core::events::EventCategory::HighContrast)
    }

    async fn handle_event(&mut self, event: &A11yEvent) -> Result<()> {
        // Handle events if needed
        Ok(())
    }
}

impl HighContrast for HighContrastService {
    async fn set_enabled(&self, enabled: bool) -> Result<()> {
        if enabled {
            self.apply_high_contrast().await?;
        } else {
            self.disable_high_contrast().await?;
        }
        self.config.enabled = enabled;
        self.event_bus.emit_async(A11yEvent::HighContrastEnabled(enabled)).await;
        Ok(())
    }

    async fn is_enabled(&self) -> Result<bool> {
        Ok(self.config.enabled)
    }

    async fn set_theme(&self, theme: HighContrastTheme) -> Result<()> {
        self.config.theme = theme;
        if self.config.enabled {
            self.apply_high_contrast().await?;
        }
        self.event_bus.emit_async(A11yEvent::HighContrastThemeChanged(theme)).await;
        Ok(())
    }

    async fn get_theme(&self) -> Result<HighContrastTheme> {
        Ok(self.config.theme)
    }

    async fn set_custom_colors(&self, colors: CustomColorConfig) -> Result<()> {
        self.config.custom_colors = colors;
        if self.config.enabled {
            self.apply_custom_gtk_colors().await?;
        }
        self.event_bus.emit_async(A11yEvent::HighContrastColorsChanged(colors)).await;
        Ok(())
    }

    async fn get_custom_colors(&self) -> Result<CustomColorConfig> {
        Ok(self.config.custom_colors.clone())
    }

    async fn set_apply_to(&self, targets: ApplyToConfig) -> Result<()> {
        self.config.apply_to = targets;
        if self.config.enabled {
            self.apply_high_contrast().await?;
        }
        Ok(())
    }

    async fn cycle_theme(&self) -> Result<()> {
        let themes = [
            HighContrastTheme::HighContrast,
            HighContrastTheme::HighContrastInverse,
            HighContrastTheme::HighContrastLargePrint,
            HighContrastTheme::HighContrastWhiteOnBlack,
            HighContrastTheme::HighContrastBlackOnWhite,
            HighContrastTheme::HighContrastYellowOnBlack,
            HighContrastTheme::HighContrastBlackOnYellow,
            HighContrastTheme::HighContrastGreenOnBlack,
            HighContrastTheme::HighContrastBlackOnGreen,
        ];

        let current_index = themes.iter().position(|t| *t == self.config.theme).unwrap_or(0);
        let next_index = (current_index + 1) % themes.len();
        self.set_theme(themes[next_index]).await
    }

    async fn increase_contrast(&self) -> Result<()> {
        // Would increase contrast levels
        Ok(())
    }

    async fn decrease_contrast(&self) -> Result<()> {
        // Would decrease contrast levels
        Ok(())
    }
}