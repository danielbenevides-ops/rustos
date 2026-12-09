//! RustOS On-Screen Keyboard
//!
//! Squeekboard/maliit compatible on-screen keyboard for Wayland/niri compositor.

pub mod config;
pub mod key_layout;
pub mod key_handler;
pub mod maliit_compat;
pub mod squeekboard_compat;
pub mod traits;
pub mod types;
pub mod virtual_keyboard;
pub mod wayland_integration;

#[cfg(feature = "gtk")]
pub mod gtk_keyboard;

pub use config::OnScreenKeyboardConfig;
pub use traits::{OnScreenKeyboard, KeyboardEvent};
pub use types::*;

use std::sync::Arc;
use tokio::sync::RwLock;
use a11y_core::{A11yContext, Result};
use tracing::{info, error};

/// Main on-screen keyboard service
pub struct OnScreenKeyboardService {
    config: Arc<RwLock<OnScreenKeyboardConfig>>,
    context: Option<Arc<A11yContext>>,
    keyboard: Arc<virtual_keyboard::VirtualKeyboard>,
    key_handler: Arc<key_handler::KeyHandler>,
    #[cfg(feature = "wayland")]
    wayland: Option<Arc<wayland_integration::WaylandKeyboard>>,
    #[cfg(feature = "squeekboard")]
    squeekboard: Option<Arc<squeekboard_compat::SqueekboardCompat>>,
    #[cfg(feature = "maliit")]
    maliit: Option<Arc<maliit_compat::MaliitCompat>>,
    #[cfg(feature = "gtk")]
    gtk_keyboard: Option<Arc<gtk_keyboard::GtkKeyboard>>,
    running: Arc<RwLock<bool>>,
}

impl OnScreenKeyboardService {
    /// Create a new on-screen keyboard service
    pub async fn new(config: OnScreenKeyboardConfig, context: Option<Arc<A11yContext>>) -> Result<Self> {
        let config = Arc::new(RwLock::new(config));
        let keyboard = Arc::new(virtual_keyboard::VirtualKeyboard::new());
        let key_handler = Arc::new(key_handler::KeyHandler::new());

        Ok(Self {
            config,
            context,
            keyboard,
            key_handler,
            #[cfg(feature = "wayland")]
            wayland: None,
            #[cfg(feature = "squeekboard")]
            squeekboard: None,
            #[cfg(feature = "maliit")]
            maliit: None,
            #[cfg(feature = "gtk")]
            gtk_keyboard: None,
            running: Arc::new(RwLock::new(false)),
        })
    }

    /// Initialize all components
    pub async fn initialize(&mut self) -> Result<()> {
        let cfg = self.config.read().await.clone();

        // Initialize virtual keyboard
        self.keyboard.initialize(&cfg.virtual_keyboard).await?;
        self.key_handler.initialize(&cfg.key_handler).await?;

        #[cfg(feature = "wayland")]
        if cfg.wayland.enabled {
            if let Some(ctx) = &self.context {
                if let Some(wayland_mgr) = ctx.wayland() {
                    let wayland = wayland_integration::WaylandKeyboard::new(
                        cfg.wayland.clone(),
                        wayland_mgr,
                        self.keyboard.clone(),
                        self.key_handler.clone(),
                    ).await?;
                    self.wayland = Some(Arc::new(wayland));
                    info!("Wayland keyboard integration initialized");
                }
            }
        }

        #[cfg(feature = "squeekboard")]
        if cfg.squeekboard.enabled {
            let squeekboard = squeekboard_compat::SqueekboardCompat::new(
                cfg.squeekboard.clone(),
                self.keyboard.clone(),
            ).await?;
            self.squeekboard = Some(Arc::new(squeekboard));
            info!("Squeekboard compatibility initialized");
        }

        #[cfg(feature = "maliit")]
        if cfg.maliit.enabled {
            let maliit = maliit_compat::MaliitCompat::new(
                cfg.maliit.clone(),
                self.keyboard.clone(),
            ).await?;
            self.maliit = Some(Arc::new(maliit));
            info!("Maliit compatibility initialized");
        }

        #[cfg(feature = "gtk")]
        if cfg.gtk.enabled {
            let gtk_kb = gtk_keyboard::GtkKeyboard::new(
                cfg.gtk.clone(),
                self.keyboard.clone(),
                self.key_handler.clone(),
            ).await?;
            self.gtk_keyboard = Some(Arc::new(gtk_kb));
            info!("GTK keyboard initialized");
        }

        Ok(())
    }

    /// Start the on-screen keyboard
    pub async fn start(&self) -> Result<()> {
        *self.running.write().await = true;

        self.keyboard.start().await?;
        self.key_handler.start().await?;

        #[cfg(feature = "wayland")]
        if let Some(wayland) = &self.wayland {
            wayland.start().await?;
        }

        #[cfg(feature = "squeekboard")]
        if let Some(squeekboard) = &self.squeekboard {
            squeekboard.start().await?;
        }

        #[cfg(feature = "maliit")]
        if let Some(maliit) = &self.maliit {
            maliit.start().await?;
        }

        #[cfg(feature = "gtk")]
        if let Some(gtk_kb) = &self.gtk_keyboard {
            gtk_kb.start().await?;
        }

        info!("On-screen keyboard started");
        Ok(())
    }

    /// Stop the on-screen keyboard
    pub async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;

        #[cfg(feature = "gtk")]
        if let Some(gtk_kb) = &self.gtk_keyboard {
            gtk_kb.stop().await?;
        }

        #[cfg(feature = "maliit")]
        if let Some(maliit) = &self.maliit {
            maliit.stop().await?;
        }

        #[cfg(feature = "squeekboard")]
        if let Some(squeekboard) = &self.squeekboard {
            squeekboard.stop().await?;
        }

        #[cfg(feature = "wayland")]
        if let Some(wayland) = &self.wayland {
            wayland.stop().await?;
        }

        self.key_handler.stop().await?;
        self.keyboard.stop().await?;

        info!("On-screen keyboard stopped");
        Ok(())
    }

    /// Check if running
    pub async fn is_running(&self) -> bool {
        *self.running.read().await
    }

    /// Show keyboard
    pub async fn show(&self) -> Result<()> {
        self.keyboard.show().await
    }

    /// Hide keyboard
    pub async fn hide(&self) -> Result<()> {
        self.keyboard.hide().await
    }

    /// Toggle keyboard visibility
    pub async fn toggle(&self) -> Result<bool> {
        self.keyboard.toggle().await
    }

    /// Set layout
    pub async fn set_layout(&self, layout: &str) -> Result<()> {
        self.keyboard.set_layout(layout).await
    }

    /// Get virtual keyboard
    pub fn keyboard(&self) -> Arc<virtual_keyboard::VirtualKeyboard> {
        self.keyboard.clone()
    }

    /// Get key handler
    pub fn key_handler(&self) -> Arc<key_handler::KeyHandler> {
        self.key_handler.clone()
    }
}

impl Drop for OnScreenKeyboardService {
    fn drop(&mut self) {
        // Note: stop() must be called explicitly
    }
}