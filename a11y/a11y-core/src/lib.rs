//! RustOS Accessibility Core Library
//!
//! Provides core accessibility primitives, traits, and infrastructure
//! for all a11y components in RustOS.

pub mod config;
pub mod error;
pub mod events;
pub mod geometry;
pub mod ipc;
pub mod registry;
pub mod settings;
pub mod traits;
pub mod types;
pub mod utils;

#[cfg(feature = "atspi")]
pub mod atspi_bridge;

#[cfg(feature = "speech")]
pub mod speech;

#[cfg(feature = "gtk")]
pub mod gtk_integration;

#[cfg(feature = "wayland")]
pub mod wayland;

pub use error::{A11yError, Result};
pub use traits::*;
pub use types::*;

use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{info, warn};

/// Main accessibility context that coordinates all a11y services
pub struct A11yContext {
    config: Arc<RwLock<config::A11yConfig>>,
    registry: Arc<registry::ServiceRegistry>,
    event_bus: Arc<events::EventBus>,
    #[cfg(feature = "atspi")]
    atspi_bridge: Option<Arc<atspi_bridge::AtspiBridge>>,
    #[cfg(feature = "speech")]
    speech: Option<Arc<speech::SpeechManager>>,
    #[cfg(feature = "gtk")]
    gtk_integration: Option<Arc<gtk_integration::GtkIntegration>>,
    #[cfg(feature = "wayland")]
    wayland: Option<Arc<wayland::WaylandManager>>,
}

impl A11yContext {
    /// Create a new accessibility context
    pub async fn new(config: config::A11yConfig) -> Result<Self> {
        let config = Arc::new(RwLock::new(config));
        let registry = Arc::new(registry::ServiceRegistry::new());
        let event_bus = Arc::new(events::EventBus::new());

        let ctx = Self {
            config: config.clone(),
            registry: registry.clone(),
            event_bus: event_bus.clone(),
            #[cfg(feature = "atspi")]
            atspi_bridge: None,
            #[cfg(feature = "speech")]
            speech: None,
            #[cfg(feature = "gtk")]
            gtk_integration: None,
            #[cfg(feature = "wayland")]
            wayland: None,
        };

        info!("A11yContext created");
        Ok(ctx)
    }

    /// Initialize all enabled accessibility services
    pub async fn initialize(&mut self) -> Result<()> {
        let cfg = self.config.read().await;

        #[cfg(feature = "atspi")]
        if cfg.atspi.enabled {
            let bridge = atspi_bridge::AtspiBridge::new(
                cfg.atspi.clone(),
                self.registry.clone(),
                self.event_bus.clone(),
            ).await?;
            self.atspi_bridge = Some(Arc::new(bridge));
            info!("AT-SPI bridge initialized");
        }

        #[cfg(feature = "speech")]
        if cfg.speech.enabled {
            let speech = speech::SpeechManager::new(
                cfg.speech.clone(),
                self.event_bus.clone(),
            ).await?;
            self.speech = Some(Arc::new(speech));
            info!("Speech manager initialized");
        }

        #[cfg(feature = "gtk")]
        if cfg.gtk.enabled {
            let gtk = gtk_integration::GtkIntegration::new(
                cfg.gtk.clone(),
                self.registry.clone(),
                self.event_bus.clone(),
            ).await?;
            self.gtk_integration = Some(Arc::new(gtk));
            info!("GTK integration initialized");
        }

        #[cfg(feature = "wayland")]
        if cfg.wayland.enabled {
            let wayland = wayland::WaylandManager::new(
                cfg.wayland.clone(),
                self.registry.clone(),
                self.event_bus.clone(),
            ).await?;
            self.wayland = Some(Arc::new(wayland));
            info!("Wayland manager initialized");
        }

        Ok(())
    }

    /// Start all services
    pub async fn start(&self) -> Result<()> {
        #[cfg(feature = "atspi")]
        if let Some(bridge) = &self.atspi_bridge {
            bridge.start().await?;
        }

        #[cfg(feature = "speech")]
        if let Some(speech) = &self.speech {
            speech.start().await?;
        }

        #[cfg(feature = "gtk")]
        if let Some(gtk) = &self.gtk_integration {
            gtk.start().await?;
        }

        #[cfg(feature = "wayland")]
        if let Some(wayland) = &self.wayland {
            wayland.start().await?;
        }

        info!("All accessibility services started");
        Ok(())
    }

    /// Stop all services gracefully
    pub async fn stop(&self) -> Result<()> {
        #[cfg(feature = "wayland")]
        if let Some(wayland) = &self.wayland {
            wayland.stop().await?;
        }

        #[cfg(feature = "gtk")]
        if let Some(gtk) = &self.gtk_integration {
            gtk.stop().await?;
        }

        #[cfg(feature = "speech")]
        if let Some(speech) = &self.speech {
            speech.stop().await?;
        }

        #[cfg(feature = "atspi")]
        if let Some(bridge) = &self.atspi_bridge {
            bridge.stop().await?;
        }

        info!("All accessibility services stopped");
        Ok(())
    }

    /// Get the configuration
    pub fn config(&self) -> Arc<RwLock<config::A11yConfig>> {
        self.config.clone()
    }

    /// Get the service registry
    pub fn registry(&self) -> Arc<registry::ServiceRegistry> {
        self.registry.clone()
    }

    /// Get the event bus
    pub fn events(&self) -> Arc<events::EventBus> {
        self.event_bus.clone()
    }

    /// Get AT-SPI bridge if enabled
    #[cfg(feature = "atspi")]
    pub fn atspi(&self) -> Option<Arc<atspi_bridge::AtspiBridge>> {
        self.atspi_bridge.clone()
    }

    /// Get speech manager if enabled
    #[cfg(feature = "speech")]
    pub fn speech(&self) -> Option<Arc<speech::SpeechManager>> {
        self.speech.clone()
    }

    /// Get GTK integration if enabled
    #[cfg(feature = "gtk")]
    pub fn gtk(&self) -> Option<Arc<gtk_integration::GtkIntegration>> {
        self.gtk_integration.clone()
    }

    /// Get Wayland manager if enabled
    #[cfg(feature = "wayland")]
    pub fn wayland(&self) -> Option<Arc<wayland::WaylandManager>> {
        self.wayland.clone()
    }
}

impl Drop for A11yContext {
    fn drop(&mut self) {
        // Note: stop() must be called explicitly before drop
        // because we can't await in Drop
    }
}

/// Global accessibility context instance
static GLOBAL_CONTEXT: std::sync::OnceLock<Arc<A11yContext>> = std::sync::OnceLock::new();

/// Initialize the global accessibility context
pub async fn init_global(config: config::A11yConfig) -> Result<Arc<A11yContext>> {
    let mut ctx = A11yContext::new(config).await?;
    ctx.initialize().await?;
    ctx.start().await?;
    let arc = Arc::new(ctx);
    GLOBAL_CONTEXT.set(arc.clone()).map_err(|_| {
        A11yError::AlreadyInitialized("Global context already initialized".into())
    })?;
    Ok(arc)
}

/// Get the global accessibility context
pub fn global() -> Option<Arc<A11yContext>> {
    GLOBAL_CONTEXT.get().cloned()
}

/// Shutdown the global accessibility context
pub async fn shutdown_global() -> Result<()> {
    if let Some(ctx) = GLOBAL_CONTEXT.get() {
        ctx.stop().await?;
    }
    Ok(())
}