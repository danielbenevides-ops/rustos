//! GTK high contrast theme

#[cfg(feature = "gtk")]
use gtk4::prelude::*;
#[cfg(feature = "gtk")]
use gtk4::{Settings, CssProvider, StyleContext, STYLE_PROVIDER_PRIORITY_APPLICATION};
#[cfg(feature = "gtk")]
use libadwaita::prelude::*;
#[cfg(feature = "gtk")]
use std::sync::Arc;
#[cfg(feature = "gtk")]
use tokio::sync::RwLock;
#[cfg(feature = "gtk")]
use a11y_core::Result;
#[cfg(feature = "gtk")]
use crate::config::GtkHighContrastConfig;
#[cfg(feature = "gtk")]
use crate::traits::ThemeEngine;
#[cfg(feature = "gtk")]
use tracing::{debug, info};

/// GTK high contrast implementation
#[cfg(feature = "gtk")]
pub struct GtkHighContrast {
    config: Arc<RwLock<GtkHighContrastConfig>>,
    theme_engine: Arc<dyn ThemeEngine>,
    css_provider: Option<CssProvider>,
}

#[cfg(feature = "gtk")]
impl GtkHighContrast {
    /// Create a new GTK high contrast handler
    pub async fn new(
        config: GtkHighContrastConfig,
        theme_engine: Arc<dyn ThemeEngine>,
    ) -> Result<Self> {
        Ok(Self {
            config: Arc::new(RwLock::new(config)),
            theme_engine,
            css_provider: None,
        })
    }

    /// Initialize GTK high contrast
    pub async fn initialize(&self, config: &GtkHighContrastConfig) -> Result<()> {
        *self.config.write().await = config.clone();
        
        // Create CSS provider
        let css_provider = CssProvider::new();
        self.css_provider = Some(css_provider);
        
        // Apply to default display
        if let Some(display) = gtk4::gdk::Display::default() {
            StyleContext::add_provider_for_display(
                &display,
                &css_provider,
                STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }
        
        info!("GTK high contrast initialized");
        Ok(())
    }

    /// Start GTK high contrast
    pub async fn start(&self) -> Result<()> {
        let config = self.config.read().await;
        if config.enabled {
            let theme = self.theme_engine.current_theme().await;
            self.apply_theme(&theme, config.variant).await?;
        }
        Ok(())
    }

    /// Stop GTK high contrast
    pub async fn stop(&self) -> Result<()> {
        // Remove CSS provider
        if let Some(css_provider) = &self.css_provider {
            if let Some(display) = gtk4::gdk::Display::default() {
                StyleContext::remove_provider_for_display(&display, css_provider);
            }
        }
        Ok(())
    }

    /// Apply theme to GTK
    pub async fn apply_theme(&self, theme: &str, variant: crate::config::GtkThemeVariant) -> Result<()> {
        let css = self.theme_engine.generate_css(theme).await?;
        let custom_css = self.config.read().await.custom_css.clone();
        
        let mut full_css = css;
        if let Some(custom) = custom_css {
            full_css.push_str("\n/* Custom CSS */\n");
            full_css.push_str(&custom);
        }
        
        if let Some(css_provider) = &self.css_provider {
            css_provider.load_from_string(&full_css);
        }
        
        // Apply GTK settings
        self.apply_gtk_settings(variant).await?;
        
        debug!("Applied GTK theme: {} ({:?})", theme, variant);
        Ok(())
    }

    /// Apply GTK settings
    async fn apply_gtk_settings(&self, variant: crate::config::GtkThemeVariant) -> Result<()> {
        let settings = Settings::default();
        let config = self.config.read().await;
        
        match variant {
            crate::config::GtkThemeVariant::Standard => {
                settings.set_gtk_theme_name(Some("HighContrast"));
                settings.set_gtk_application_prefer_dark_theme(false);
            }
            crate::config::GtkThemeVariant::Inverse => {
                settings.set_gtk_theme_name(Some("HighContrastInverse"));
                settings.set_gtk_application_prefer_dark_theme(true);
            }
            crate::config::GtkThemeVariant::LargePrint => {
                settings.set_gtk_theme_name(Some("HighContrastLargePrint"));
                settings.set_gtk_application_prefer_dark_theme(false);
                // Increase font size
                settings.set_gtk_font_name(Some("Sans 16"));
            }
            crate::config::GtkThemeVariant::Custom => {
                // Use custom theme name if provided
                if let Some(gtk_settings) = &config.gtk.theme_name {
                    settings.set_gtk_theme_name(Some(gtk_settings));
                }
            }
        }
        
        // Apply icon theme
        if let Some(icon_theme) = config.gtk.icon_theme.as_ref() {
            settings.set_gtk_icon_theme_name(Some(icon_theme));
        }
        
        // Apply cursor theme
        if let Some(cursor_theme) = config.gtk.cursor_theme.as_ref() {
            settings.set_gtk_cursor_theme_name(Some(cursor_theme));
        }
        
        // Apply font
        if let Some(font_name) = config.gtk.font_name.as_ref() {
            settings.set_gtk_font_name(Some(font_name));
        }
        
        Ok(())
    }

    /// Generate GTK CSS for theme
    pub async fn generate_css(&self, theme: &str) -> Result<String> {
        self.theme_engine.generate_css(theme).await
    }

    /// Reload GTK settings
    pub async fn reload_settings(&self) -> Result<()> {
        let config = self.config.read().await.clone();
        let theme = self.theme_engine.current_theme().await;
        self.apply_theme(&theme, config.variant).await
    }
}

/// Stub for when GTK is not enabled
#[cfg(not(feature = "gtk"))]
pub struct GtkHighContrast;

#[cfg(not(feature = "gtk"))]
impl GtkHighContrast {
    pub async fn new(
        _config: GtkHighContrastConfig,
        _theme_engine: Arc<dyn ThemeEngine>,
    ) -> Result<Self> {
        Err(a11y_core::A11yError::FeatureDisabled("gtk".to_string()))
    }

    pub async fn initialize(&self, _config: &GtkHighContrastConfig) -> Result<()> { Ok(()) }
    pub async fn start(&self) -> Result<()> { Ok(()) }
    pub async fn stop(&self) -> Result<()> { Ok(()) }
    pub async fn apply_theme(&self, _theme: &str, _variant: crate::config::GtkThemeVariant) -> Result<()> { Ok(()) }
    pub async fn generate_css(&self, _theme: &str) -> Result<String> { Ok(String::new()) }
    pub async fn reload_settings(&self) -> Result<()> { Ok(()) }
}