//! RustOS Sign Language Avatar
//!
//! Jester compatible sign language avatar for Wayland/niri compositor.

pub mod config;
pub mod avatar_renderer;
pub mod sign_dictionary;
pub mod text_to_sign;
pub mod jester_compat;
pub mod traits;
pub mod types;
pub mod wayland_integration;

#[cfg(feature = "gtk")]
pub mod gtk_avatar;

pub use config::SignLanguageConfig;
pub use traits::{SignLanguageAvatar, SignLanguageEvent};
pub use types::*;

use std::sync::Arc;
use tokio::sync::RwLock;
use a11y_core::{A11yContext, Result};
use tracing::{info, error};

/// Main sign language service
pub struct SignLanguageService {
    config: Arc<RwLock<SignLanguageConfig>>,
    context: Option<Arc<A11yContext>>,
    avatar_renderer: Arc<avatar_renderer::AvatarRenderer>,
    sign_dictionary: Arc<sign_dictionary::SignDictionary>,
    text_to_sign: Arc<text_to_sign::TextToSign>,
    #[cfg(feature = "wayland")]
    wayland: Option<Arc<wayland_integration::WaylandSignLanguage>>,
    #[cfg(feature = "gtk")]
    gtk_avatar: Option<Arc<gtk_avatar::GtkAvatar>>,
    running: Arc<RwLock<bool>>,
}

impl SignLanguageService {
    /// Create a new sign language service
    pub async fn new(config: SignLanguageConfig, context: Option<Arc<A11yContext>>) -> Result<Self> {
        let config = Arc::new(RwLock::new(config));
        let avatar_renderer = Arc::new(avatar_renderer::AvatarRenderer::new());
        let sign_dictionary = Arc::new(sign_dictionary::SignDictionary::new());
        let text_to_sign = Arc::new(text_to_sign::TextToSign::new(sign_dictionary.clone()));

        Ok(Self {
            config,
            context,
            avatar_renderer,
            sign_dictionary,
            text_to_sign,
            #[cfg(feature = "wayland")]
            wayland: None,
            #[cfg(feature = "gtk")]
            gtk_avatar: None,
            running: Arc::new(RwLock::new(false)),
        })
    }

    /// Initialize all components
    pub async fn initialize(&mut self) -> Result<()> {
        let cfg = self.config.read().await.clone();

        // Initialize avatar renderer
        self.avatar_renderer.initialize(&cfg.avatar).await?;

        // Initialize sign dictionary
        self.sign_dictionary.initialize(&cfg.dictionary).await?;

        // Initialize text-to-sign
        self.text_to_sign.initialize(&cfg.text_to_sign).await?;

        #[cfg(feature = "wayland")]
        if cfg.wayland.enabled {
            if let Some(ctx) = &self.context {
                if let Some(wayland_mgr) = ctx.wayland() {
                    let wayland = wayland_integration::WaylandSignLanguage::new(
                        cfg.wayland.clone(),
                        wayland_mgr,
                        self.avatar_renderer.clone(),
                    ).await?;
                    self.wayland = Some(Arc::new(wayland));
                    info!("Wayland sign language initialized");
                }
            }
        }

        #[cfg(feature = "gtk")]
        if cfg.gtk.enabled {
            let gtk = gtk_avatar::GtkAvatar::new(
                cfg.gtk.clone(),
                self.avatar_renderer.clone(),
            ).await?;
            self.gtk_avatar = Some(Arc::new(gtk));
            info!("GTK sign language avatar initialized");
        }

        Ok(())
    }

    /// Start the service
    pub async fn start(&self) -> Result<()> {
        *self.running.write().await = true;

        self.avatar_renderer.start().await?;
        self.sign_dictionary.start().await?;
        self.text_to_sign.start().await?;

        #[cfg(feature = "wayland")]
        if let Some(wayland) = &self.wayland {
            wayland.start().await?;
        }

        #[cfg(feature = "gtk")]
        if let Some(gtk) = &self.gtk_avatar {
            gtk.start().await?;
        }

        info!("Sign language service started");
        Ok(())
    }

    /// Stop the service
    pub async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;

        #[cfg(feature = "gtk")]
        if let Some(gtk) = &self.gtk_avatar {
            gtk.stop().await?;
        }

        #[cfg(feature = "wayland")]
        if let Some(wayland) = &self.wayland {
            wayland.stop().await?;
        }

        self.text_to_sign.stop().await?;
        self.sign_dictionary.stop().await?;
        self.avatar_renderer.stop().await?;

        info!("Sign language service stopped");
        Ok(())
    }

    /// Check if running
    pub async fn is_running(&self) -> bool {
        *self.running.read().await
    }

    /// Translate text to sign language
    pub async fn translate(&self, text: &str) -> Result<Vec<Sign>> {
        self.text_to_sign.translate(text).await
    }

    /// Get avatar renderer
    pub fn avatar_renderer(&self) -> Arc<avatar_renderer::AvatarRenderer> {
        self.avatar_renderer.clone()
    }
}

impl Drop for SignLanguageService {
    fn drop(&mut self) {
        // Note: stop() must be called explicitly
    }
}