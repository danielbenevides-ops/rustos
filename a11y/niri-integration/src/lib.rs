//! RustOS Niri Integration
//!
//! Niri Wayland compositor integration for accessibility services.

pub mod config;
pub mod ipc;
pub mod commands;
pub mod window_manager;
pub mod workspace_manager;
pub mod keyboard_manager;
pub mod traits;
pub mod types;

pub use config::NiriIntegrationConfig;
pub use traits::{NiriIntegration, NiriEvent};
pub use types::*;

use std::sync::Arc;
use tokio::sync::RwLock;
use a11y_core::{A11yContext, Result};
use tracing::{info, error};

/// Main Niri integration service
pub struct NiriIntegrationService {
    config: Arc<RwLock<NiriIntegrationConfig>>,
    context: Option<Arc<A11yContext>>,
    ipc_client: Arc<ipc::NiriIpcClient>,
    window_manager: Arc<window_manager::WindowManager>,
    workspace_manager: Arc<workspace_manager::WorkspaceManager>,
    keyboard_manager: Arc<keyboard_manager::KeyboardManager>,
    running: Arc<RwLock<bool>>,
}

impl NiriIntegrationService {
    /// Create a new Niri integration service
    pub async fn new(config: NiriIntegrationConfig, context: Option<Arc<A11yContext>>) -> Result<Self> {
        let config = Arc::new(RwLock::new(config));
        let ipc_client = Arc::new(ipc::NiriIpcClient::new());
        let window_manager = Arc::new(window_manager::WindowManager::new(ipc_client.clone()));
        let workspace_manager = Arc::new(workspace_manager::WorkspaceManager::new(ipc_client.clone()));
        let keyboard_manager = Arc::new(keyboard_manager::KeyboardManager::new(ipc_client.clone()));

        Ok(Self {
            config,
            context,
            ipc_client,
            window_manager,
            workspace_manager,
            keyboard_manager,
            running: Arc::new(RwLock::new(false)),
        })
    }

    /// Initialize all components
    pub async fn initialize(&mut self) -> Result<()> {
        let cfg = self.config.read().await.clone();

        // Initialize IPC client
        self.ipc_client.initialize(&cfg.ipc).await?;

        // Initialize window manager
        self.window_manager.initialize(&cfg.window_manager).await?;

        // Initialize workspace manager
        self.workspace_manager.initialize(&cfg.workspace_manager).await?;

        // Initialize keyboard manager
        self.keyboard_manager.initialize(&cfg.keyboard_manager).await?;

        Ok(())
    }

    /// Start the service
    pub async fn start(&self) -> Result<()> {
        *self.running.write().await = true;

        self.ipc_client.start().await?;
        self.window_manager.start().await?;
        self.workspace_manager.start().await?;
        self.keyboard_manager.start().await?;

        info!("Niri integration service started");
        Ok(())
    }

    /// Stop the service
    pub async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;

        self.keyboard_manager.stop().await?;
        self.workspace_manager.stop().await?;
        self.window_manager.stop().await?;
        self.ipc_client.stop().await?;

        info!("Niri integration service stopped");
        Ok(())
    }

    /// Check if running
    pub async fn is_running(&self) -> bool {
        *self.running.read().await
    }

    /// Get IPC client
    pub fn ipc_client(&self) -> Arc<ipc::NiriIpcClient> {
        self.ipc_client.clone()
    }

    /// Get window manager
    pub fn window_manager(&self) -> Arc<window_manager::WindowManager> {
        self.window_manager.clone()
    }

    /// Get workspace manager
    pub fn workspace_manager(&self) -> Arc<workspace_manager::WorkspaceManager> {
        self.workspace_manager.clone()
    }

    /// Get keyboard manager
    pub fn keyboard_manager(&self) -> Arc<keyboard_manager::KeyboardManager> {
        self.keyboard_manager.clone()
    }
}

impl Drop for NiriIntegrationService {
    fn drop(&mut self) {
        // Note: stop() must be called explicitly
    }
}