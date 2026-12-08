//! RustOS Screen Magnifier
//!
//! Magnus/wl-magnifier compatible screen magnifier for Wayland/niri compositor.

pub mod config;
pub mod cursor_tracker;
pub mod magnifier_engine;
pub mod magnus_compat;
pub mod shaders;
pub mod traits;
pub mod types;
pub mod wl_magnifier;

#[cfg(feature = "wayland")]
pub mod wayland_integration;

pub use config::MagnifierConfig;
pub use traits::{Magnifier, MagnifierEvent};
pub use types::*;

use std::sync::Arc;
use tokio::sync::RwLock;
use a11y_core::{A11yContext, Result};
use tracing::{info, error};

/// Main magnifier service
pub struct MagnifierService {
    config: Arc<RwLock<MagnifierConfig>>,
    context: Option<Arc<A11yContext>>,
    engine: Arc<magnifier_engine::MagnifierEngine>,
    cursor_tracker: Arc<cursor_tracker::CursorTracker>,
    #[cfg(feature = "wayland")]
    wayland: Option<Arc<wayland_integration::WaylandMagnifier>>,
    #[cfg(feature = "wl-magnifier")]
    wl_magnifier: Option<Arc<wl_magnifier::WlMagnifierProtocol>>,
    #[cfg(feature = "magnus")]
    magnus: Option<Arc<magnus_compat::MagnusCompat>>,
    running: Arc<RwLock<bool>>,
}

impl MagnifierService {
    /// Create a new magnifier service
    pub async fn new(config: MagnifierConfig, context: Option<Arc<A11yContext>>) -> Result<Self> {
        let config = Arc::new(RwLock::new(config));
        let engine = Arc::new(magnifier_engine::MagnifierEngine::new());
        let cursor_tracker = Arc::new(cursor_tracker::CursorTracker::new());

        Ok(Self {
            config,
            context,
            engine,
            cursor_tracker,
            #[cfg(feature = "wayland")]
            wayland: None,
            #[cfg(feature = "wl-magnifier")]
            wl_magnifier: None,
            #[cfg(feature = "magnus")]
            magnus: None,
            running: Arc::new(RwLock::new(false)),
        })
    }

    /// Initialize all components
    pub async fn initialize(&mut self) -> Result<()> {
        let cfg = self.config.read().await.clone();

        // Initialize engine
        self.engine.initialize(&cfg.engine).await?;

        #[cfg(feature = "wayland")]
        if cfg.wayland.enabled {
            if let Some(ctx) = &self.context {
                if let Some(wayland_mgr) = ctx.wayland() {
                    let wayland = wayland_integration::WaylandMagnifier::new(
                        cfg.wayland.clone(),
                        wayland_mgr,
                        self.engine.clone(),
                        self.cursor_tracker.clone(),
                    ).await?;
                    self.wayland = Some(Arc::new(wayland));
                    info!("Wayland magnifier integration initialized");
                }
            }
        }

        #[cfg(feature = "wl-magnifier")]
        if cfg.wl_magnifier.enabled {
            if let Some(ctx) = &self.context {
                if let Some(wayland_mgr) = ctx.wayland() {
                    let wl_mag = wl_magnifier::WlMagnifierProtocol::new(
                        cfg.wl_magnifier.clone(),
                        wayland_mgr,
                        self.engine.clone(),
                    ).await?;
                    self.wl_magnifier = Some(Arc::new(wl_mag));
                    info!("wl-magnifier protocol initialized");
                }
            }
        }

        #[cfg(feature = "magnus")]
        if cfg.magnus.enabled {
            let magnus = magnus_compat::MagnusCompat::new(
                cfg.magnus.clone(),
                self.engine.clone(),
            ).await?;
            self.magnus = Some(Arc::new(magnus));
            info!("Magnus compatibility layer initialized");
        }

        Ok(())
    }

    /// Start the magnifier
    pub async fn start(&self) -> Result<()> {
        *self.running.write().await = true;

        self.engine.start().await?;
        self.cursor_tracker.start().await?;

        #[cfg(feature = "wayland")]
        if let Some(wayland) = &self.wayland {
            wayland.start().await?;
        }

        #[cfg(feature = "wl-magnifier")]
        if let Some(wl_mag) = &self.wl_magnifier {
            wl_mag.start().await?;
        }

        #[cfg(feature = "magnus")]
        if let Some(magnus) = &self.magnus {
            magnus.start().await?;
        }

        info!("Magnifier started");
        Ok(())
    }

    /// Stop the magnifier
    pub async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;

        #[cfg(feature = "magnus")]
        if let Some(magnus) = &self.magnus {
            magnus.stop().await?;
        }

        #[cfg(feature = "wl-magnifier")]
        if let Some(wl_mag) = &self.wl_magnifier {
            wl_mag.stop().await?;
        }

        #[cfg(feature = "wayland")]
        if let Some(wayland) = &self.wayland {
            wayland.stop().await?;
        }

        self.cursor_tracker.stop().await?;
        self.engine.stop().await?;

        info!("Magnifier stopped");
        Ok(())
    }

    /// Check if running
    pub async fn is_running(&self) -> bool {
        *self.running.read().await
    }

    /// Set zoom level
    pub async fn set_zoom(&self, zoom: f32) -> Result<()> {
        self.engine.set_zoom(zoom).await
    }

    /// Get zoom level
    pub async fn zoom(&self) -> f32 {
        self.engine.zoom().await
    }

    /// Toggle magnifier
    pub async fn toggle(&self) -> Result<bool> {
        self.engine.toggle().await
    }

    /// Get engine
    pub fn engine(&self) -> Arc<magnifier_engine::MagnifierEngine> {
        self.engine.clone()
    }

    /// Get cursor tracker
    pub fn cursor_tracker(&self) -> Arc<cursor_tracker::CursorTracker> {
        self.cursor_tracker.clone()
    }
}

impl Drop for MagnifierService {
    fn drop(&mut self) {
        // Note: stop() must be called explicitly
    }
}