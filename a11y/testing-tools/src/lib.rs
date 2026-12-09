//! RustOS Accessibility Testing Tools
//!
//! Accerciser/at-spi2-core compatible testing tools for Wayland/niri compositor.

pub mod config;
pub mod accessibility_inspector;
pub mod event_monitor;
pub mod tree_inspector;
pub mod accerciser_compat;
pub mod automated_testing;
pub mod traits;
pub mod types;
pub mod wayland_integration;

pub use config::TestingToolsConfig;
pub use traits::{TestingTool, TestingEvent};
pub use types::*;

use std::sync::Arc;
use tokio::sync::RwLock;
use a11y_core::{A11yContext, Result};
use tracing::{info, error};

/// Main testing tools service
pub struct TestingToolsService {
    config: Arc<RwLock<TestingToolsConfig>>,
    context: Option<Arc<A11yContext>>,
    inspector: Arc<accessibility_inspector::AccessibilityInspector>,
    event_monitor: Arc<event_monitor::EventMonitor>,
    tree_inspector: Arc<tree_inspector::TreeInspector>,
    automated_testing: Arc<automated_testing::AutomatedTesting>,
    #[cfg(feature = "wayland")]
    wayland: Option<Arc<wayland_integration::WaylandTestingTools>>,
    #[cfg(feature = "accerciser")]
    accerciser: Option<Arc<accerciser_compat::AccerciserCompat>>,
    running: Arc<RwLock<bool>>,
}

impl TestingToolsService {
    /// Create a new testing tools service
    pub async fn new(config: TestingToolsConfig, context: Option<Arc<A11yContext>>) -> Result<Self> {
        let config = Arc::new(RwLock::new(config));
        let inspector = Arc::new(accessibility_inspector::AccessibilityInspector::new());
        let event_monitor = Arc::new(event_monitor::EventMonitor::new());
        let tree_inspector = Arc::new(tree_inspector::TreeInspector::new());
        let automated_testing = Arc::new(automated_testing::AutomatedTesting::new());

        Ok(Self {
            config,
            context,
            inspector,
            event_monitor,
            tree_inspector,
            automated_testing,
            #[cfg(feature = "wayland")]
            wayland: None,
            #[cfg(feature = "accerciser")]
            accerciser: None,
            running: Arc::new(RwLock::new(false)),
        })
    }

    /// Initialize all components
    pub async fn initialize(&mut self) -> Result<()> {
        let cfg = self.config.read().await.clone();

        // Initialize inspector
        self.inspector.initialize(&cfg.inspector).await?;

        // Initialize event monitor
        self.event_monitor.initialize(&cfg.event_monitor).await?;

        // Initialize tree inspector
        self.tree_inspector.initialize(&cfg.tree_inspector).await?;

        // Initialize automated testing
        self.automated_testing.initialize(&cfg.automated).await?;

        #[cfg(feature = "wayland")]
        if cfg.wayland.enabled {
            if let Some(ctx) = &self.context {
                if let Some(wayland_mgr) = ctx.wayland() {
                    let wayland = wayland_integration::WaylandTestingTools::new(
                        cfg.wayland.clone(),
                        wayland_mgr,
                        self.inspector.clone(),
                    ).await?;
                    self.wayland = Some(Arc::new(wayland));
                    info!("Wayland testing tools initialized");
                }
            }
        }

        #[cfg(feature = "accerciser")]
        if cfg.accerciser.enabled {
            let accerciser = accerciser_compat::AccerciserCompat::new(
                cfg.accerciser.clone(),
                self.inspector.clone(),
            ).await?;
            self.accerciser = Some(Arc::new(accerciser));
            info!("Accerciser compatibility initialized");
        }

        Ok(())
    }

    /// Start the service
    pub async fn start(&self) -> Result<()> {
        *self.running.write().await = true;

        self.inspector.start().await?;
        self.event_monitor.start().await?;
        self.tree_inspector.start().await?;
        self.automated_testing.start().await?;

        #[cfg(feature = "wayland")]
        if let Some(wayland) = &self.wayland {
            wayland.start().await?;
        }

        #[cfg(feature = "accerciser")]
        if let Some(accerciser) = &self.accerciser {
            accerciser.start().await?;
        }

        info!("Testing tools service started");
        Ok(())
    }

    /// Stop the service
    pub async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;

        #[cfg(feature = "accerciser")]
        if let Some(accerciser) = &self.accerciser {
            accerciser.stop().await?;
        }

        #[cfg(feature = "wayland")]
        if let Some(wayland) = &self.wayland {
            wayland.stop().await?;
        }

        self.automated_testing.stop().await?;
        self.tree_inspector.stop().await?;
        self.event_monitor.stop().await?;
        self.inspector.stop().await?;

        info!("Testing tools service stopped");
        Ok(())
    }

    /// Check if running
    pub async fn is_running(&self) -> bool {
        *self.running.read().await
    }

    /// Get inspector
    pub fn inspector(&self) -> Arc<accessibility_inspector::AccessibilityInspector> {
        self.inspector.clone()
    }
}

impl Drop for TestingToolsService {
    fn drop(&mut self) {
        // Note: stop() must be called explicitly
    }
}