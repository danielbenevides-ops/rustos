//! RustOS Sticky Keys, Slow Keys, Bounce Keys
//!
//! Accessibility features for keyboard input modification.

pub mod config;
pub mod sticky_keys;
pub mod slow_keys;
pub mod bounce_keys;
pub mod key_filter;
pub mod traits;
pub mod types;
pub mod wayland_integration;

pub use config::StickyKeysConfig;
pub use traits::{StickyKeysManager, StickyKeysEvent};
pub use types::*;

use std::sync::Arc;
use tokio::sync::RwLock;
use a11y_core::{A11yContext, Result};
use tracing::{info, error};

/// Main sticky keys service
pub struct StickyKeysService {
    config: Arc<RwLock<StickyKeysConfig>>,
    context: Option<Arc<A11yContext>>,
    key_filter: Arc<key_filter::KeyFilter>,
    sticky_keys: Arc<sticky_keys::StickyKeys>,
    slow_keys: Arc<slow_keys::SlowKeys>,
    bounce_keys: Arc<bounce_keys::BounceKeys>,
    #[cfg(feature = "wayland")]
    wayland: Option<Arc<wayland_integration::WaylandStickyKeys>>,
    running: Arc<RwLock<bool>>,
}

impl StickyKeysService {
    /// Create a new sticky keys service
    pub async fn new(config: StickyKeysConfig, context: Option<Arc<A11yContext>>) -> Result<Self> {
        let config = Arc::new(RwLock::new(config));
        let key_filter = Arc::new(key_filter::KeyFilter::new());
        let sticky_keys = Arc::new(sticky_keys::StickyKeys::new(key_filter.clone()));
        let slow_keys = Arc::new(slow_keys::SlowKeys::new(key_filter.clone()));
        let bounce_keys = Arc::new(bounce_keys::BounceKeys::new(key_filter.clone()));

        Ok(Self {
            config,
            context,
            key_filter,
            sticky_keys,
            slow_keys,
            bounce_keys,
            #[cfg(feature = "wayland")]
            wayland: None,
            running: Arc::new(RwLock::new(false)),
        })
    }

    /// Initialize all components
    pub async fn initialize(&mut self) -> Result<()> {
        let cfg = self.config.read().await.clone();

        // Initialize key filter
        self.key_filter.initialize(&cfg.filter).await?;

        // Initialize sticky keys
        if cfg.sticky_keys.enabled {
            self.sticky_keys.initialize(&cfg.sticky_keys).await?;
        }

        // Initialize slow keys
        if cfg.slow_keys.enabled {
            self.slow_keys.initialize(&cfg.slow_keys).await?;
        }

        // Initialize bounce keys
        if cfg.bounce_keys.enabled {
            self.bounce_keys.initialize(&cfg.bounce_keys).await?;
        }

        #[cfg(feature = "wayland")]
        if cfg.wayland.enabled {
            if let Some(ctx) = &self.context {
                if let Some(wayland_mgr) = ctx.wayland() {
                    let wayland = wayland_integration::WaylandStickyKeys::new(
                        cfg.wayland.clone(),
                        wayland_mgr,
                        self.key_filter.clone(),
                    ).await?;
                    self.wayland = Some(Arc::new(wayland));
                    info!("Wayland sticky keys initialized");
                }
            }
        }

        Ok(())
    }

    /// Start the service
    pub async fn start(&self) -> Result<()> {
        *self.running.write().await = true;

        self.key_filter.start().await?;

        let cfg = self.config.read().await;
        if cfg.sticky_keys.enabled {
            self.sticky_keys.start().await?;
        }
        if cfg.slow_keys.enabled {
            self.slow_keys.start().await?;
        }
        if cfg.bounce_keys.enabled {
            self.bounce_keys.start().await?;
        }

        #[cfg(feature = "wayland")]
        if let Some(wayland) = &self.wayland {
            wayland.start().await?;
        }

        info!("Sticky keys service started");
        Ok(())
    }

    /// Stop the service
    pub async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;

        #[cfg(feature = "wayland")]
        if let Some(wayland) = &self.wayland {
            wayland.stop().await?;
        }

        let cfg = self.config.read().await;
        if cfg.bounce_keys.enabled {
            self.bounce_keys.stop().await?;
        }
        if cfg.slow_keys.enabled {
            self.slow_keys.stop().await?;
        }
        if cfg.sticky_keys.enabled {
            self.sticky_keys.stop().await?;
        }

        self.key_filter.stop().await?;

        info!("Sticky keys service stopped");
        Ok(())
    }

    /// Check if running
    pub async fn is_running(&self) -> bool {
        *self.running.read().await
    }

    /// Get key filter
    pub fn key_filter(&self) -> Arc<key_filter::KeyFilter> {
        self.key_filter.clone()
    }

    /// Get sticky keys
    pub fn sticky_keys(&self) -> Arc<sticky_keys::StickyKeys> {
        self.sticky_keys.clone()
    }

    /// Get slow keys
    pub fn slow_keys(&self) -> Arc<slow_keys::SlowKeys> {
        self.slow_keys.clone()
    }

    /// Get bounce keys
    pub fn bounce_keys(&self) -> Arc<bounce_keys::BounceKeys> {
        self.bounce_keys.clone()
    }
}

impl Drop for StickyKeysService {
    fn drop(&mut self) {
        // Note: stop() must be called explicitly
    }
}