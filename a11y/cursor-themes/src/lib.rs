//! RustOS Cursor Themes
//!
//! Large cursor and cursor theme support for Wayland and GTK.

pub mod config;
pub mod cursor_loader;
pub mod cursor_manager;
pub mod gtk_cursors;
pub mod wayland_cursors;
pub mod xcursor_parser;
pub mod traits;
pub mod types;

pub use config::CursorThemeConfig;
pub use traits::{CursorThemeManager, CursorThemeEvent};
pub use types::*;

use std::sync::Arc;
use tokio::sync::RwLock;
use a11y_core::{A11yContext, Result};
use tracing::{info, error};

/// Main cursor theme service
pub struct CursorThemeService {
    config: Arc<RwLock<CursorThemeConfig>>,
    context: Option<Arc<A11yContext>>,
    cursor_manager: Arc<cursor_manager::CursorManager>,
    #[cfg(feature = "gtk")]
    gtk_cursors: Option<Arc<gtk_cursors::GtkCursorTheme>>,
    #[cfg(feature = "wayland")]
    wayland_cursors: Option<Arc<wayland_cursors::WaylandCursorTheme>>,
    running: Arc<RwLock<bool>>,
}

impl CursorThemeService {
    /// Create a new cursor theme service
    pub async fn new(config: CursorThemeConfig, context: Option<Arc<A11yContext>>) -> Result<Self> {
        let config = Arc::new(RwLock::new(config));
        let cursor_manager = Arc::new(cursor_manager::CursorManager::new());

        Ok(Self {
            config,
            context,
            cursor_manager,
            #[cfg(feature = "gtk")]
            gtk_cursors: None,
            #[cfg(feature = "wayland")]
            wayland_cursors: None,
            running: Arc::new(RwLock::new(false)),
        })
    }

    /// Initialize all components
    pub async fn initialize(&mut self) -> Result<()> {
        let cfg = self.config.read().await.clone();

        // Initialize cursor manager
        self.cursor_manager.initialize(&cfg.manager).await?;

        #[cfg(feature = "gtk")]
        if cfg.gtk.enabled {
            let gtk = gtk_cursors::GtkCursorTheme::new(
                cfg.gtk.clone(),
                self.cursor_manager.clone(),
            ).await?;
            self.gtk_cursors = Some(Arc::new(gtk));
            info!("GTK cursor theme initialized");
        }

        #[cfg(feature = "wayland")]
        if cfg.wayland.enabled {
            if let Some(ctx) = &self.context {
                if let Some(wayland_mgr) = ctx.wayland() {
                    let wayland = wayland_cursors::WaylandCursorTheme::new(
                        cfg.wayland.clone(),
                        wayland_mgr,
                        self.cursor_manager.clone(),
                    ).await?;
                    self.wayland_cursors = Some(Arc::new(wayland));
                    info!("Wayland cursor theme initialized");
                }
            }
        }

        Ok(())
    }

    /// Start the cursor theme service
    pub async fn start(&self) -> Result<()> {
        *self.running.write().await = true;

        self.cursor_manager.start().await?;

        #[cfg(feature = "gtk")]
        if let Some(gtk) = &self.gtk_cursors {
            gtk.start().await?;
        }

        #[cfg(feature = "wayland")]
        if let Some(wayland) = &self.wayland_cursors {
            wayland.start().await?;
        }

        info!("Cursor theme service started");
        Ok(())
    }

    /// Stop the cursor theme service
    pub async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;

        #[cfg(feature = "wayland")]
        if let Some(wayland) = &self.wayland_cursors {
            wayland.stop().await?;
        }

        #[cfg(feature = "gtk")]
        if let Some(gtk) = &self.gtk_cursors {
            gtk.stop().await?;
        }

        self.cursor_manager.stop().await?;

        info!("Cursor theme service stopped");
        Ok(())
    }

    /// Check if running
    pub async fn is_running(&self) -> bool {
        *self.running.read().await
    }

    /// Set cursor theme
    pub async fn set_theme(&self, theme: &str, size: u32) -> Result<()> {
        self.cursor_manager.set_theme(theme, size).await
    }

    /// Get current theme
    pub async fn current_theme(&self) -> String {
        self.cursor_manager.current_theme().await
    }

    /// Get current size
    pub async fn current_size(&self) -> u32 {
        self.cursor_manager.current_size().await
    }

    /// Set cursor size
    pub async fn set_size(&self, size: u32) -> Result<()> {
        self.cursor_manager.set_size(size).await
    }

    /// Get cursor manager
    pub fn cursor_manager(&self) -> Arc<cursor_manager::CursorManager> {
        self.cursor_manager.clone()
    }
}

impl Drop for CursorThemeService {
    fn drop(&mut self) {
        // Note: stop() must be called explicitly
    }
}