//! RustOS High Contrast Themes
//!
//! High contrast theme support for GTK, Qt, and Wayland compositors.

pub mod config;
pub mod gtk_theme;
pub mod qt_theme;
pub mod wayland_theme;
pub mod theme_engine;
pub mod traits;
pub mod types;

pub use config::HighContrastConfig;
pub use traits::{HighContrastManager, HighContrastEvent};
pub use types::*;

use std::sync::Arc;
use tokio::sync::RwLock;
use a11y_core::{A11yContext, Result};
use tracing::{info, error};

/// Main high contrast service
pub struct HighContrastService {
    config: Arc<RwLock<HighContrastConfig>>,
    context: Option<Arc<A11yContext>>,
    theme_engine: Arc<theme_engine::ThemeEngine>,
    #[cfg(feature = "gtk")]
    gtk_theme: Option<Arc<gtk_theme::GtkHighContrast>>,
    #[cfg(feature = "qt")]
    qt_theme: Option<Arc<qt_theme::QtHighContrast>>,
    #[cfg(feature = "wayland")]
    wayland_theme: Option<Arc<wayland_theme::WaylandHighContrast>>,
    running: Arc<RwLock<bool>>,
}

impl HighContrastService {
    /// Create a new high contrast service
    pub async fn new(config: HighContrastConfig, context: Option<Arc<A11yContext>>) -> Result<Self> {
        let config = Arc::new(RwLock::new(config));
        let theme_engine = Arc::new(theme_engine::ThemeEngine::new());

        Ok(Self {
            config,
            context,
            theme_engine,
            #[cfg(feature = "gtk")]
            gtk_theme: None,
            #[cfg(feature = "qt")]
            qt_theme: None,
            #[cfg(feature = "wayland")]
            wayland_theme: None,
            running: Arc::new(RwLock::new(false)),
        })
    }

    /// Initialize all components
    pub async fn initialize(&mut self) -> Result<()> {
        let cfg = self.config.read().await.clone();

        // Initialize theme engine
        self.theme_engine.initialize(&cfg.engine).await?;

        #[cfg(feature = "gtk")]
        if cfg.gtk.enabled {
            let gtk = gtk_theme::GtkHighContrast::new(
                cfg.gtk.clone(),
                self.theme_engine.clone(),
            ).await?;
            self.gtk_theme = Some(Arc::new(gtk));
            info!("GTK high contrast initialized");
        }

        #[cfg(feature = "qt")]
        if cfg.qt.enabled {
            let qt = qt_theme::QtHighContrast::new(
                cfg.qt.clone(),
                self.theme_engine.clone(),
            ).await?;
            self.qt_theme = Some(Arc::new(qt));
            info!("Qt high contrast initialized");
        }

        #[cfg(feature = "wayland")]
        if cfg.wayland.enabled {
            if let Some(ctx) = &self.context {
                if let Some(wayland_mgr) = ctx.wayland() {
                    let wayland = wayland_theme::WaylandHighContrast::new(
                        cfg.wayland.clone(),
                        wayland_mgr,
                        self.theme_engine.clone(),
                    ).await?;
                    self.wayland_theme = Some(Arc::new(wayland));
                    info!("Wayland high contrast initialized");
                }
            }
        }

        Ok(())
    }

    /// Start the high contrast service
    pub async fn start(&self) -> Result<()> {
        *self.running.write().await = true;

        self.theme_engine.start().await?;

        #[cfg(feature = "gtk")]
        if let Some(gtk) = &self.gtk_theme {
            gtk.start().await?;
        }

        #[cfg(feature = "qt")]
        if let Some(qt) = &self.qt_theme {
            qt.start().await?;
        }

        #[cfg(feature = "wayland")]
        if let Some(wayland) = &self.wayland_theme {
            wayland.start().await?;
        }

        info!("High contrast service started");
        Ok(())
    }

    /// Stop the high contrast service
    pub async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;

        #[cfg(feature = "wayland")]
        if let Some(wayland) = &self.wayland_theme {
            wayland.stop().await?;
        }

        #[cfg(feature = "qt")]
        if let Some(qt) = &self.qt_theme {
            qt.stop().await?;
        }

        #[cfg(feature = "gtk")]
        if let Some(gtk) = &self.gtk_theme {
            gtk.stop().await?;
        }

        self.theme_engine.stop().await?;

        info!("High contrast service stopped");
        Ok(())
    }

    /// Check if running
    pub async fn is_running(&self) -> bool {
        *self.running.read().await
    }

    /// Toggle high contrast
    pub async fn toggle(&self) -> Result<bool> {
        self.theme_engine.toggle().await
    }

    /// Set theme
    pub async fn set_theme(&self, theme: &str) -> Result<()> {
        self.theme_engine.set_theme(theme).await
    }

    /// Get current theme
    pub async fn current_theme(&self) -> String {
        self.theme_engine.current_theme().await
    }

    /// Get theme engine
    pub fn theme_engine(&self) -> Arc<theme_engine::ThemeEngine> {
        self.theme_engine.clone()
    }
}

impl Drop for HighContrastService {
    fn drop(&mut self) {
        // Note: stop() must be called explicitly
    }
}