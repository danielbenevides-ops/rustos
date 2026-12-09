//! Window manager for Niri

use std::sync::Arc;
use tokio::sync::RwLock;
use std::collections::HashMap;
use a11y_core::Result;
use crate::types::{NiriWindow, NiriWindowState, NiriEvent, NiriAction, NiriResult, Rectangle};
use crate::config::WindowManagerConfig;
use crate::traits::WindowManager;
use crate::ipc::NiriIpcClient;
use tracing::{debug, info};

/// Window manager implementation
pub struct WindowManagerImpl {
    config: Arc<RwLock<WindowManagerConfig>>,
    ipc_client: Arc<NiriIpcClient>,
    windows: Arc<RwLock<HashMap<String, NiriWindow>>>,
    focused_window: Arc<RwLock<Option<String>>>,
    running: Arc<RwLock<bool>>,
    event_callbacks: Arc<RwLock<Vec<Box<dyn Fn(NiriEvent) + Send + Sync>>>>,
}

impl WindowManagerImpl {
    /// Create a new window manager
    pub fn new(ipc_client: Arc<NiriIpcClient>) -> Self {
        Self {
            config: Arc::new(RwLock::new(WindowManagerConfig::default())),
            ipc_client,
            windows: Arc::new(RwLock::new(HashMap::new())),
            focused_window: Arc::new(RwLock::new(None)),
            running: Arc::new(RwLock::new(false)),
            event_callbacks: Arc::new(RwLock::new(Vec::new())),
        }
    }
}

#[async_trait::async_trait]
impl WindowManager for WindowManagerImpl {
    async fn initialize(&self, config: &WindowManagerConfig) -> Result<()> {
        *self.config.write().await = config.clone();
        info!("Window manager initialized");
        Ok(())
    }

    async fn start(&self) -> Result<()> {
        *self.running.write().await = true;
        
        // Load initial windows
        self.refresh_windows().await?;
        
        info!("Window manager started");
        Ok(())
    }

    async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;
        info!("Window manager stopped");
        Ok(())
    }

    async fn get_windows(&self) -> Result<Vec<NiriWindow>> {
        self.refresh_windows().await?;
        Ok(self.windows.read().await.values().cloned().collect())
    }

    async fn get_focused_window(&self) -> Result<Option<NiriWindow>> {
        let focused_id = self.focused_window.read().await.clone();
        if let Some(id) = focused_id {
            Ok(self.windows.read().await.get(&id).cloned())
        } else {
            self.refresh_windows().await?;
            let focused_id = self.focused_window.read().await.clone();
            if let Some(id) = focused_id {
                Ok(self.windows.read().await.get(&id).cloned())
            } else {
                Ok(None)
            }
        }
    }

    async fn focus_window(&self, id: &str) -> Result<()> {
        let result = self.ipc_client.send(NiriAction::FocusWindow { id: id.to_string() }).await?;
        if matches!(result, NiriResult::Ok) {
            *self.focused_window.write().await = Some(id.to_string());
            self.notify_event(NiriEvent::WindowFocused { id: id.to_string() }).await;
        }
        Ok(())
    }

    async fn move_to_workspace(&self, window_id: &str, workspace: &str) -> Result<()> {
        let result = self.ipc_client.send(NiriAction::MoveWindowToWorkspace { 
            window_id: window_id.to_string(), 
            workspace: workspace.to_string() 
        }).await?;
        
        if matches!(result, NiriResult::Ok) {
            if let Some(window) = self.windows.write().await.get_mut(window_id) {
                window.workspace = workspace.to_string();
            }
            self.notify_event(NiriEvent::WindowMoved { 
                id: window_id.to_string(), 
                workspace: workspace.to_string() 
            }).await;
        }
        Ok(())
    }

    async fn set_geometry(&self, id: &str, x: i32, y: i32, width: u32, height: u32) -> Result<()> {
        let result = self.ipc_client.send(NiriAction::SetWindowGeometry { 
            id: id.to_string(), 
            x, y, width, height 
        }).await?;
        
        if matches!(result, NiriResult::Ok) {
            if let Some(window) = self.windows.write().await.get_mut(id) {
                window.geometry = Rectangle { x, y, width, height };
            }
            self.notify_event(NiriEvent::WindowGeometryChanged { 
                id: id.to_string(), 
                geometry: Rectangle { x, y, width, height } 
            }).await;
        }
        Ok(())
    }

    async fn maximize(&self, id: &str) -> Result<()> {
        let result = self.ipc_client.send(NiriAction::MaximizeWindow { id: id.to_string() }).await?;
        if matches!(result, NiriResult::Ok) {
            if let Some(window) = self.windows.write().await.get_mut(id) {
                window.state = NiriWindowState::Maximized;
            }
            self.notify_event(NiriEvent::WindowStateChanged { 
                id: id.to_string(), 
                state: NiriWindowState::Maximized 
            }).await;
        }
        Ok(())
    }

    async fn minimize(&self, id: &str) -> Result<()> {
        let result = self.ipc_client.send(NiriAction::MinimizeWindow { id: id.to_string() }).await?;
        if matches!(result, NiriResult::Ok) {
            if let Some(window) = self.windows.write().await.get_mut(id) {
                window.state = NiriWindowState::Minimized;
            }
            self.notify_event(NiriEvent::WindowStateChanged { 
                id: id.to_string(), 
                state: NiriWindowState::Minimized 
            }).await;
        }
        Ok(())
    }

    async fn fullscreen(&self, id: &str) -> Result<()> {
        let result = self.ipc_client.send(NiriAction::FullscreenWindow { id: id.to_string() }).await?;
        if matches!(result, NiriResult::Ok) {
            if let Some(window) = self.windows.write().await.get_mut(id) {
                window.fullscreen = !window.fullscreen;
                window.state = if window.fullscreen { NiriWindowState::Fullscreen } else { NiriWindowState::Normal };
            }
            self.notify_event(NiriEvent::WindowStateChanged { 
                id: id.to_string(), 
                state: if self.windows.read().await.get(id).map(|w| w.fullscreen).unwrap_or(false) { 
                    NiriWindowState::Fullscreen 
                } else { 
                    NiriWindowState::Normal 
                }
            }).await;
        }
        Ok(())
    }

    async fn close(&self, id: &str) -> Result<()> {
        let result = self.ipc_client.send(NiriAction::CloseWindow { id: id.to_string() }).await?;
        if matches!(result, NiriResult::Ok) {
            self.windows.write().await.remove(id);
            if self.focused_window.read().await.as_ref() == Some(&id.to_string()) {
                *self.focused_window.write().await = None;
            }
            self.notify_event(NiriEvent::WindowClosed { id: id.to_string() }).await;
        }
        Ok(())
    }

    async fn set_opacity(&self, id: &str, opacity: f32) -> Result<()> {
        let result = self.ipc_client.send(NiriAction::SetWindowOpacity { 
            id: id.to_string(), 
            opacity 
        }).await?;
        
        if matches!(result, NiriResult::Ok) {
            if let Some(window) = self.windows.write().await.get_mut(id) {
                window.opacity = opacity;
            }
        }
        Ok(())
    }

    async fn on_window_event(&self, listener: Box<dyn Fn(NiriEvent) + Send + Sync>) {
        self.event_callbacks.write().await.push(listener);
    }
}

impl WindowManagerImpl {
    /// Refresh windows from Niri
    async fn refresh_windows(&self) -> Result<()> {
        let result = self.ipc_client.send(NiriAction::GetWindows).await?;
        if let NiriResult::Windows(windows) = result {
            let mut window_map = self.windows.write().await;
            window_map.clear();
            
            for window in windows {
                if window.focused {
                    *self.focused_window.write().await = Some(window.id.clone());
                }
                window_map.insert(window.id.clone(), window);
            }
        }
        Ok(())
    }

    /// Notify event
    async fn notify_event(&self, event: NiriEvent) {
        let callbacks = self.event_callbacks.read().await;
        for callback in callbacks.iter() {
            callback(event.clone());
        }
    }
}

impl Default for WindowManagerImpl {
    fn default() -> Self {
        // This would need an IPC client - not used directly
        panic!("WindowManagerImpl requires IPC client")
    }
}