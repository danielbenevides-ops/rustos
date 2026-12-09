//! Niri integration traits

use async_trait::async_trait;
use a11y_core::Result;
use crate::types::{NiriEvent, NiriIntegrationStatus, NiriKeybinding, KeyCombination, NiriWindow, NiriWorkspace, NiriKeyboardLayout, NiriModifierState, NiriAction, NiriResult};

/// Niri integration trait
#[async_trait]
pub trait NiriIntegration: Send + Sync {
    /// Start the integration
    async fn start(&self) -> Result<()>;

    /// Stop the integration
    async fn stop(&self) -> Result<()>;

    /// Check if running
    async fn is_running(&self) -> bool;

    /// Get status
    async fn status(&self) -> NiriIntegrationStatus;

    /// Send action
    async fn send_action(&self, action: NiriAction) -> Result<NiriResult>;

    /// Register event listener
    async fn on_event(&self, listener: Box<dyn Fn(NiriEvent) + Send + Sync>);

    /// Trigger keybinding action
    async fn trigger_action(&self, action_id: &str) -> Result<()>;
}

/// IPC client trait
#[async_trait]
pub trait IpcClient: Send + Sync {
    /// Initialize
    async fn initialize(&self, config: &crate::config::IpcConfig) -> Result<()>;

    /// Start
    async fn start(&self) -> Result<()>;

    /// Stop
    async fn stop(&self) -> Result<()>;

    /// Check if connected
    async fn is_connected(&self) -> bool;

    /// Send action
    async fn send(&self, action: NiriAction) -> Result<NiriResult>;

    /// Register event handler
    async fn on_event(&self, listener: Box<dyn Fn(NiriEvent) + Send + Sync>);
}

/// Window manager trait
#[async_trait]
pub trait WindowManager: Send + Sync {
    /// Initialize
    async fn initialize(&self, config: &crate::config::WindowManagerConfig) -> Result<()>;

    /// Start
    async fn start(&self) -> Result<()>;

    /// Stop
    async fn stop(&self) -> Result<()>;

    /// Get all windows
    async fn get_windows(&self) -> Result<Vec<NiriWindow>>;

    /// Get focused window
    async fn get_focused_window(&self) -> Result<Option<NiriWindow>>;

    /// Focus window
    async fn focus_window(&self, id: &str) -> Result<()>;

    /// Move window to workspace
    async fn move_to_workspace(&self, window_id: &str, workspace: &str) -> Result<()>;

    /// Set window geometry
    async fn set_geometry(&self, id: &str, x: i32, y: i32, width: u32, height: u32) -> Result<()>;

    /// Maximize window
    async fn maximize(&self, id: &str) -> Result<()>;

    /// Minimize window
    async fn minimize(&self, id: &str) -> Result<()>;

    /// Fullscreen window
    async fn fullscreen(&self, id: &str) -> Result<()>;

    /// Close window
    async fn close(&self, id: &str) -> Result<()>;

    /// Set window opacity
    async fn set_opacity(&self, id: &str, opacity: f32) -> Result<()>;

    /// Register window event listener
    async fn on_window_event(&self, listener: Box<dyn Fn(NiriEvent) + Send + Sync>);
}

/// Workspace manager trait
#[async_trait]
pub trait WorkspaceManager: Send + Sync {
    /// Initialize
    async fn initialize(&self, config: &crate::config::WorkspaceManagerConfig) -> Result<()>;

    /// Start
    async fn start(&self) -> Result<()>;

    /// Stop
    async fn stop(&self) -> Result<()>;

    /// Get all workspaces
    async fn get_workspaces(&self) -> Result<Vec<NiriWorkspace>>;

    /// Get active workspace
    async fn get_active_workspace(&self) -> Result<Option<NiriWorkspace>>;

    /// Activate workspace
    async fn activate_workspace(&self, name: &str) -> Result<()>;

    /// Create workspace
    async fn create_workspace(&self, name: &str) -> Result<()>;

    /// Destroy workspace
    async fn destroy_workspace(&self, name: &str) -> Result<()>;

    /// Set workspace layout
    async fn set_layout(&self, name: &str, layout: &str) -> Result<()>;

    /// Register workspace event listener
    async fn on_workspace_event(&self, listener: Box<dyn Fn(NiriEvent) + Send + Sync>);
}

/// Keyboard manager trait
#[async_trait]
pub trait KeyboardManager: Send + Sync {
    /// Initialize
    async fn initialize(&self, config: &crate::config::KeyboardManagerConfig) -> Result<()>;

    /// Start
    async fn start(&self) -> Result<()>;

    /// Stop
    async fn stop(&self) -> Result<()>;

    /// Get keyboard layout
    async fn get_layout(&self) -> Result<NiriKeyboardLayout>;

    /// Set keyboard layout
    async fn set_layout(&self, layout: &str) -> Result<()>;

    /// Get modifier state
    async fn get_modifiers(&self) -> Result<NiriModifierState>;

    /// Simulate key press
    async fn simulate_key(&self, key: &str, modifiers: &[String]) -> Result<()>;

    /// Register keyboard event listener
    async fn on_keyboard_event(&self, listener: Box<dyn Fn(NiriEvent) + Send + Sync>);
}