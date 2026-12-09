//! RustOS Braille Display Support
//!
//! BRLTTY compatible braille display driver for Wayland/niri compositor.

pub mod config;
pub mod display_driver;
pub mod brltty_client;
pub mod translation;
pub mod traits;
pub mod types;
pub mod wayland_integration;

pub use config::BrailleConfig;
pub use traits::{BrailleDisplay, BrailleEvent};
pub use types::*;

use std::sync::Arc;
use tokio::sync::RwLock;
use a11y_core::{A11yContext, Result};
use tracing::{info, error};

/// Main braille service
pub struct BrailleService {
    config: Arc<RwLock<BrailleConfig>>,
    context: Option<Arc<A11yContext>>,
    display_driver: Arc<display_driver::DisplayDriver>,
    brltty_client: Option<Arc<brltty_client::BrlttyClient>>,
    #[cfg(feature = "wayland")]
    wayland: Option<Arc<wayland_integration::WaylandBraille>>,
    running: Arc<RwLock<bool>>,
}

impl BrailleService {
    /// Create a new braille service
    pub async fn new(config: BrailleConfig, context: Option<Arc<A11yContext>>) -> Result<Self> {
        let config = Arc::new(RwLock::new(config));
        let display_driver = Arc::new(display_driver::DisplayDriver::new());

        Ok(Self {
            config,
            context,
            display_driver,
            brltty_client: None,
            #[cfg(feature = "wayland")]
            wayland: None,
            running: Arc::new(RwLock::new(false)),
        })
    }

    /// Initialize all components
    pub async fn initialize(&mut self) -> Result<()> {
        let cfg = self.config.read().await.clone();

        // Initialize display driver
        self.display_driver.initialize(&cfg.driver).await?;

        // Initialize BRLTTY client
        if cfg.brltty.enabled {
            let client = brltty_client::BrlttyClient::new(cfg.brltty.clone()).await?;
            self.brltty_client = Some(Arc::new(client));
            info!("BRLTTY client initialized");
        }

        #[cfg(feature = "wayland")]
        if cfg.wayland.enabled {
            if let Some(ctx) = &self.context {
                if let Some(wayland_mgr) = ctx.wayland() {
                    let wayland = wayland_integration::WaylandBraille::new(
                        cfg.wayland.clone(),
                        wayland_mgr,
                        self.display_driver.clone(),
                    ).await?;
                    self.wayland = Some(Arc::new(wayland));
                    info!("Wayland braille integration initialized");
                }
            }
        }

        Ok(())
    }

    /// Start the braille service
    pub async fn start(&self) -> Result<()> {
        *self.running.write().await = true;

        self.display_driver.start().await?;

        if let Some(client) = &self.brltty_client {
            client.start().await?;
        }

        #[cfg(feature = "wayland")]
        if let Some(wayland) = &self.wayland {
            wayland.start().await?;
        }

        info!("Braille service started");
        Ok(())
    }

    /// Stop the braille service
    pub async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;

        #[cfg(feature = "wayland")]
        if let Some(wayland) = &self.wayland {
            wayland.stop().await?;
        }

        if let Some(client) = &self.brltty_client {
            client.stop().await?;
        }

        self.display_driver.stop().await?;

        info!("Braille service stopped");
        Ok(())
    }

    /// Check if running
    pub async fn is_running(&self) -> bool {
        *self.running.read().await
    }

    /// Get display driver
    pub fn display_driver(&self) -> Arc<display_driver::DisplayDriver> {
        self.display_driver.clone()
    }
}

impl Drop for BrailleService {
    fn drop(&mut self) {
        // Note: stop() must be called explicitly
    }
}