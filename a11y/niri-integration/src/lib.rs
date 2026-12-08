//! Niri Integration Service for RustOS
//!
//! Provides integration with Niri Wayland compositor for accessibility

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{debug, info, warn};

use a11y_core::{A11yError, Result};
use a11y_core::config::{NiriConfig, NiriKeybindings, NiriActions, NiriWorkspaceConfig, NiriWindowConfig, NiriOutputConfig, NiriInputConfig};
use a11y_core::events::{EventBus, A11yEvent};
use a11y_core::registry::SharedServiceRegistry;
use a11y_core::traits::{A11yService, NiriIntegration, ServiceHealth, NiriAction, WorkspaceInfo, WindowInfo, OutputInfo, WorkspaceA11ySettings, VerbosityLevel};
use a11y_core::utils::run_command;
use a11y_core::wayland::WaylandManager;

/// Niri integration service implementation
pub struct NiriIntegrationService {
    config: NiriConfig,
    registry: Arc<SharedServiceRegistry>,
    event_bus: Arc<EventBus>,
    running: Arc<RwLock<bool>>,
    wayland_manager: Option<Arc<WaylandManager>>,
    niri_socket: Option<PathBuf>,
    workspace_settings: Arc<RwLock<HashMap<u32, WorkspaceA11ySettings>>>,
    current_workspace: Arc<RwLock<Option<WorkspaceInfo>>>,
    focused_window: Arc<RwLock<Option<WindowInfo>>>,
}

impl NiriIntegrationService {
    /// Create a new Niri integration service
    pub async fn new(
        config: serde_json::Value,
        registry: Arc<SharedServiceRegistry>,
        event_bus: Arc<EventBus>,
    ) -> Result<Self> {
        let niri_config: NiriConfig = serde_json::from_value(config)?;

        // Get Wayland manager from registry
        let wayland_manager = registry.get("wayland-manager").await;

        // Find Niri socket
        let niri_socket = Self::find_niri_socket(&niri_config).await;

        Ok(Self {
            config: niri_config,
            registry,
            event_bus,
            running: Arc::new(RwLock::new(false)),
            wayland_manager,
            niri_socket,
            workspace_settings: Arc::new(RwLock::new(HashMap::new())),
            current_workspace: Arc::new(RwLock::new(None)),
            focused_window: Arc::new(RwLock::new(None)),
        })
    }

    /// Find Niri socket
    async fn find_niri_socket(config: &NiriConfig) -> Option<PathBuf> {
        if let Some(path) = &config.socket_path {
            return Some(path.clone());
        }

        if config.auto_detect {
            let runtime_dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/run/user/1000".to_string());
            let socket = PathBuf::from(runtime_dir).join("niri.sock");
            if socket.exists() {
                return Some(socket);
            }

            // Try default
            let socket = PathBuf::from("/tmp/niri.sock");
            if socket.exists() {
                return Some(socket);
            }
        }

        None
    }

    /// Start the Niri integration service
    pub async fn start(&self) -> Result<()> {
        if *self.running.read().await {
            return Ok(());
        }

        // Register keybindings with Niri
        self.register_keybindings().await?;

        // Subscribe to Niri events
        self.subscribe_to_events().await?;

        *self.running.write().await = true;
        info!("Niri integration service started");
        Ok(())
    }

    /// Stop the Niri integration service
    pub async fn stop(&self) -> Result<()> {
        if !*self.running.read().await {
            return Ok(());
        }

        // Unregister keybindings
        self.unregister_keybindings().await?;

        *self.running.write().await = false;
        info!("Niri integration service stopped");
        Ok(())
    }

    /// Register accessibility keybindings
    async fn register_keybindings(&self) -> Result<()> {
        let kb = &self.config.keybindings;

        // Would register keybindings via Niri IPC
        // For now, just log
        info!("Registering Niri accessibility keybindings");
        debug!("Toggle screen reader: {}", kb.toggle_screen_reader);
        debug!("Toggle magnifier: {}", kb.toggle_magnifier);
        debug!("Toggle on-screen keyboard: {}", kb.toggle_onscreen_keyboard);
        debug!("Toggle high contrast: {}", kb.toggle_high_contrast);
        debug!("Toggle large cursor: {}", kb.toggle_large_cursor);
        debug!("Toggle sticky keys: {}", kb.toggle_sticky_keys);
        debug!("Toggle voice control: {}", kb.toggle_voice_control);
        debug!("Toggle braille: {}", kb.toggle_braille);
        debug!("Toggle sign language: {}", kb.toggle_sign_language);
        debug!("Open a11y settings: {}", kb.open_a11y_settings);
        debug!("A11y quick menu: {}", kb.a11y_quick_menu);

        Ok(())
    }

    /// Unregister keybindings
    async fn unregister_keybindings(&self) -> Result<()> {
        info!("Unregistering Niri accessibility keybindings");
        Ok(())
    }

    /// Subscribe to Niri events
    async fn subscribe_to_events(&self) -> Result<()> {
        // Would connect to Niri IPC and subscribe to events
        // workspace-changed, window-focused, window-opened, window-closed, output-changed
        info!("Subscribing to Niri events");
        Ok(())
    }

    /// Send command to Niri
    async fn send_niri_command(&self, command: &str) -> Result<String> {
        if let Some(socket) = &self.niri_socket {
            // Would send command via Unix socket
            // For now, use niri msg command
            let output = run_command("niri", &["msg", command])?;
            Ok(output.stdout)
        } else {
            Err(A11yError::NotInitialized("Niri socket not found".into()))
        }
    }

    /// Get workspaces
    async fn get_workspaces_internal(&self) -> Result<Vec<WorkspaceInfo>> {
        let output = self.send_niri_command("workspaces").await?;
        // Parse JSON output
        let workspaces: Vec<WorkspaceInfo> = serde_json::from_str(&output)
            .unwrap_or_default();
        Ok(workspaces)
    }

    /// Get windows
    async fn get_windows_internal(&self) -> Result<Vec<WindowInfo>> {
        let output = self.send_niri_command("windows").await?;
        let windows: Vec<WindowInfo> = serde_json::from_str(&output)
            .unwrap_or_default();
        Ok(windows)
    }

    /// Get outputs
    async fn get_outputs_internal(&self) -> Result<Vec<OutputInfo>> {
        let output = self.send_niri_command("outputs").await?;
        let outputs: Vec<OutputInfo> = serde_json::from_str(&output)
            .unwrap_or_default();
        Ok(outputs)
    }

    /// Handle workspace change
    async fn handle_workspace_change(&self, workspace: WorkspaceInfo) -> Result<()> {
        let mut current = self.current_workspace.write().await;
        *current = Some(workspace.clone());

        if self.config.actions.announce_workspace_change {
            if let Some(screen_reader) = self.registry.get("screen-reader").await {
                screen_reader.speak(&format!("Workspace {}", workspace.name), true).await?;
            }
        }

        // Apply workspace-specific a11y settings
        if self.config.actions.high_contrast_per_workspace {
            if let Some(settings) = self.workspace_settings.read().await.get(&workspace.id) {
                self.apply_workspace_a11y_settings(&workspace, settings).await?;
            }
        }

        self.event_bus.emit_async(A11yEvent::WorkspaceChanged(a11y_core::events::WorkspaceEvent {
            workspace_id: workspace.id,
            workspace_name: workspace.name.clone(),
            action: a11y_core::events::WorkspaceAction::Focused,
            timestamp: a11y_core::utils::timestamp_sec(),
        })).await;

        Ok(())
    }

    /// Handle window focus
    async fn handle_window_focus(&self, window: WindowInfo) -> Result<()> {
        let mut focused = self.focused_window.write().await;
        *focused = Some(window.clone());

        if self.config.actions.announce_window_focus {
            if let Some(screen_reader) = self.registry.get("screen-reader").await {
                let text = format!("{} {}", window.role, window.title);
                screen_reader.speak(&text, true).await?;
            }
        }

        if self.config.actions.magnify_focused_window {
            if let Some(magnifier) = self.registry.get("magnifier").await {
                // Would magnify the focused window
            }
        }

        if self.config.actions.high_contrast_focused_window {
            if let Some(high_contrast) = self.registry.get("high-contrast").await {
                // Would apply high contrast to focused window
            }
        }

        self.event_bus.emit_async(A11yEvent::WindowFocused(a11y_core::events::WindowEvent {
            window_id: window.id,
            app_id: window.app_id.clone(),
            title: window.title.clone(),
            role: window.role.clone(),
            states: window.states.clone(),
            timestamp: a11y_core::utils::timestamp_sec(),
        })).await;

        Ok(())
    }

    /// Apply workspace a11y settings
    async fn apply_workspace_a11y_settings(&self, workspace: &WorkspaceInfo, settings: &WorkspaceA11ySettings) -> Result<()> {
        if settings.high_contrast {
            if let Some(hc) = self.registry.get("high-contrast").await {
                hc.set_enabled(true).await?;
            }
        }

        if settings.magnifier_zoom > 1.0 {
            if let Some(mag) = self.registry.get("magnifier").await {
                mag.set_zoom(settings.magnifier_zoom).await?;
            }
        }

        if let Some(sr) = self.registry.get("screen-reader").await {
            sr.set_verbosity(settings.screen_reader_verbosity).await?;
        }

        if settings.large_cursor {
            if let Some(cursor) = self.registry.get("cursor-themes").await {
                cursor.set_large_cursor(true).await?;
            }
        }

        Ok(())
    }

    /// Check if running
    pub fn is_running(&self) -> bool {
        *self.running.blocking_read()
    }
}

impl A11yService for NiriIntegrationService {
    fn name(&self) -> &str {
        "niri-integration"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn description(&self) -> &str {
        "Niri Wayland compositor integration"
    }

    async fn initialize(&mut self) -> Result<()> {
        Ok(())
    }

    async fn start(&mut self) -> Result<()> {
        self.start().await
    }

    async fn stop(&mut self) -> Result<()> {
        self.stop().await
    }

    fn is_running(&self) -> bool {
        self.is_running()
    }

    async fn health_check(&self) -> Result<ServiceHealth> {
        if self.is_running() {
            Ok(ServiceHealth::healthy("Niri integration running"))
        } else {
            Ok(ServiceHealth::unhealthy("Niri integration not running", HashMap::new()))
        }
    }

    fn config_schema(&self) -> serde_json::Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "enabled": {"type": "boolean"},
                "auto_detect": {"type": "boolean"},
                "keybindings": {"type": "object"},
                "actions": {"type": "object"},
                "workspaces": {"type": "object"},
                "windows": {"type": "object"},
            }
        })
    }

    async fn update_config(&mut self, config: serde_json::Value) -> Result<()> {
        let new_config: NiriConfig = serde_json::from_value(config)?;
        self.config = new_config;
        Ok(())
    }

    fn event_filter(&self) -> a11y_core::events::EventFilter {
        a11y_core::events::EventFilter::new()
            .with_category(a11y_core::events::EventCategory::Wayland)
    }

    async fn handle_event(&mut self, event: &A11yEvent) -> Result<()> {
        match event {
            A11yEvent::WorkspaceChanged(e) => {
                let workspace = WorkspaceInfo {
                    id: e.workspace_id,
                    name: e.workspace_name.clone(),
                    focused: true,
                    windows: vec![],
                };
                self.handle_workspace_change(workspace).await?;
            }
            A11yEvent::WindowFocused(e) => {
                let window = WindowInfo {
                    id: e.window_id,
                    app_id: e.app_id.clone(),
                    title: e.title.clone(),
                    role: e.role.clone(),
                    states: e.states.clone(),
                    workspace: 0,
                    focused: true,
                };
                self.handle_window_focus(window).await?;
            }
            _ => {}
        }
        Ok(())
    }
}

impl NiriIntegration for NiriIntegrationService {
    async fn connect(&self) -> Result<()> {
        self.niri_socket = Self::find_niri_socket(&self.config).await;
        Ok(())
    }

    async fn disconnect(&self) -> Result<()> {
        self.niri_socket = None;
        Ok(())
    }

    async fn is_connected(&self) -> Result<bool> {
        Ok(self.niri_socket.is_some())
    }

    async fn send_keybinding(&self, binding: &str) -> Result<()> {
        self.send_niri_command(&format!("action {}", binding)).await?;
        Ok(())
    }

    async fn execute_action(&self, action: NiriAction) -> Result<()> {
        match action {
            NiriAction::ToggleScreenReader => {
                if let Some(sr) = self.registry.get("screen-reader").await {
                    if sr.is_running() {
                        sr.stop().await?;
                    } else {
                        sr.start().await?;
                    }
                }
            }
            NiriAction::ToggleMagnifier => {
                if let Some(mag) = self.registry.get("magnifier").await {
                    if mag.is_running() {
                        mag.stop().await?;
                    } else {
                        mag.start().await?;
                    }
                }
            }
            NiriAction::ToggleOnscreenKeyboard => {
                if let Some(kb) = self.registry.get("onscreen-keyboard").await {
                    kb.toggle().await?;
                }
            }
            NiriAction::ToggleHighContrast => {
                if let Some(hc) = self.registry.get("high-contrast").await {
                    let enabled = !hc.is_enabled().await.unwrap_or(false);
                    hc.set_enabled(enabled).await?;
                }
            }
            NiriAction::ToggleLargeCursor => {
                if let Some(cursor) = self.registry.get("cursor-themes").await {
                    // Toggle large cursor
                }
            }
            NiriAction::ToggleStickyKeys => {
                if let Some(sk) = self.registry.get("sticky-keys").await {
                    let enabled = *sk.sticky_enabled.read().await;
                    sk.set_sticky_keys(!enabled).await?;
                }
            }
            NiriAction::ToggleVoiceControl => {
                if let Some(vc) = self.registry.get("voice-control").await {
                    vc.toggle_listening().await?;
                }
            }
            NiriAction::ToggleBraille => {
                if let Some(br) = self.registry.get("braille").await {
                    let connected = br.is_connected().await.unwrap_or(false);
                    if connected {
                        br.disconnect().await?;
                    } else {
                        br.connect(None).await?;
                    }
                }
            }
            NiriAction::ToggleSignLanguage => {
                if let Some(sl) = self.registry.get("sign-language").await {
                    if sl.is_running() {
                        sl.stop().await?;
                    } else {
                        sl.start().await?;
                    }
                }
            }
            NiriAction::OpenA11ySettings => {
                // Open settings dialog
            }
            NiriAction::A11yQuickMenu => {
                // Show quick menu
            }
            NiriAction::AnnounceWorkspaceChange => {
                if let Some(workspace) = self.current_workspace.read().await.clone() {
                    self.handle_workspace_change(workspace).await?;
                }
            }
            NiriAction::AnnounceWindowFocus => {
                if let Some(window) = self.focused_window.read().await.clone() {
                    self.handle_window_focus(window).await?;
                }
            }
            NiriAction::MagnifyFocusedWindow => {
                if let Some(mag) = self.registry.get("magnifier").await {
                    // Magnify focused window
                }
            }
            NiriAction::HighContrastFocusedWindow => {
                if let Some(hc) = self.registry.get("high-contrast").await {
                    // Apply high contrast to focused window
                }
            }
        }
        Ok(())
    }

    async fn get_workspaces(&self) -> Result<Vec<WorkspaceInfo>> {
        self.get_workspaces_internal().await
    }

    async fn get_windows(&self) -> Result<Vec<WindowInfo>> {
        self.get_windows_internal().await
    }

    async fn get_outputs(&self) -> Result<Vec<OutputInfo>> {
        self.get_outputs_internal().await
    }

    async fn announce_workspace_change(&self, workspace: &WorkspaceInfo) -> Result<()> {
        self.handle_workspace_change(workspace.clone()).await
    }

    async fn announce_window_focus(&self, window: &WindowInfo) -> Result<()> {
        self.handle_window_focus(window.clone()).await
    }

    async fn set_workspace_a11y(&self, workspace_id: u32, settings: WorkspaceA11ySettings) -> Result<()> {
        self.workspace_settings.write().await.insert(workspace_id, settings);
        Ok(())
    }

    async fn get_workspace_a11y(&self, workspace_id: u32) -> Result<WorkspaceA11ySettings> {
        Ok(self.workspace_settings.read().await.get(&workspace_id).cloned()
            .unwrap_or_default())
    }
}