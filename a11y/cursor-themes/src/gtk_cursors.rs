//! GTK cursor theme

#[cfg(feature = "gtk")]
use gtk4::prelude::*;
#[cfg(feature = "gtk")]
use gtk4::{Settings, gdk::Cursor as GdkCursor, gdk::Texture, gdk::Display};
#[cfg(feature = "gtk")]
use std::sync::Arc;
#[cfg(feature = "gtk")]
use tokio::sync::RwLock;
#[cfg(feature = "gtk")]
use a11y_core::Result;
#[cfg(feature = "gtk")]
use crate::config::GtkCursorConfig;
#[cfg(feature = "gtk")]
use crate::cursor_manager::CursorManager;
#[cfg(feature = "gtk")]
use crate::traits::GtkCursorTheme;
#[cfg(feature = "gtk")]
use tracing::{debug, info};

/// GTK cursor theme implementation
#[cfg(feature = "gtk")]
pub struct GtkCursorTheme {
    config: Arc<RwLock<GtkCursorConfig>>,
    cursor_manager: Arc<CursorManager>,
}

#[cfg(feature = "gtk")]
impl GtkCursorTheme {
    /// Create a new GTK cursor theme handler
    pub async fn new(
        config: GtkCursorConfig,
        cursor_manager: Arc<CursorManager>,
    ) -> Result<Self> {
        Ok(Self {
            config: Arc::new(RwLock::new(config)),
            cursor_manager,
        })
    }

    /// Initialize GTK cursor theme
    pub async fn initialize(&self, config: &GtkCursorConfig) -> Result<()> {
        *self.config.write().await = config.clone();
        info!("GTK cursor theme initialized");
        Ok(())
    }

    /// Start GTK cursor theme
    pub async fn start(&self) -> Result<()> {
        let config = self.config.read().await;
        if config.enabled {
            self.apply_theme(&config.theme, config.size).await?;
        }
        Ok(())
    }

    /// Stop GTK cursor theme
    pub async fn stop(&self) -> Result<()> {
        // Reset to default cursor
        if let Some(display) = Display::default() {
            let default_cursor = GdkCursor::from_name("default", Some(&display));
            // Would set as default cursor
        }
        Ok(())
    }

    /// Apply cursor theme to GTK
    pub async fn apply_theme(&self, theme: &str, size: u32) -> Result<()> {
        let settings = Settings::default();
        settings.set_gtk_cursor_theme_name(Some(theme));
        settings.set_gtk_cursor_theme_size(size as i32);
        
        debug!("Applied GTK cursor theme: {} size: {}", theme, size);
        Ok(())
    }

    /// Get current theme
    pub async fn current_theme(&self) -> String {
        self.config.read().await.theme.clone()
    }

    /// Get current size
    pub async fn current_size(&self) -> u32 {
        self.config.read().await.size
    }

    /// Create GDK cursor from cursor info
    pub fn create_gdk_cursor(&self, cursor_info: &crate::types::CursorInfo) -> Result<GdkCursor> {
        if let Some(display) = Display::default() {
            if let Some(image_data) = &cursor_info.image_data {
                let texture = Texture::new_for_data(
                    image_data.clone().into(),
                    crate::types::image::PixelFormat::Rgba8888,
                    cursor_info.width,
                    cursor_info.height,
                    cursor_info.width * 4,
                );
                
                let cursor = GdkCursor::from_texture(
                    &texture,
                    cursor_info.hotspot_x as i32,
                    cursor_info.hotspot_y as i32,
                );
                Ok(cursor)
            } else {
                // Fallback to named cursor
                let cursor = GdkCursor::from_name(&cursor_info.name, Some(&display));
                Ok(cursor)
            }
        } else {
            Err(a11y_core::A11yError::Internal("No display available".to_string()))
        }
    }
}

/// Stub for when GTK is not enabled
#[cfg(not(feature = "gtk"))]
pub struct GtkCursorTheme;

#[cfg(not(feature = "gtk"))]
impl GtkCursorTheme {
    pub async fn new(
        _config: GtkCursorConfig,
        _cursor_manager: Arc<CursorManager>,
    ) -> Result<Self> {
        Err(a11y_core::A11yError::FeatureDisabled("gtk".to_string()))
    }

    pub async fn initialize(&self, _config: &GtkCursorConfig) -> Result<()> { Ok(()) }
    pub async fn start(&self) -> Result<()> { Ok(()) }
    pub async fn stop(&self) -> Result<()> { Ok(()) }
    pub async fn apply_theme(&self, _theme: &str, _size: u32) -> Result<()> { Ok(()) }
    pub async fn current_theme(&self) -> String { String::new() }
    pub async fn current_size(&self) -> u32 { 0 }
}