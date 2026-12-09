//! Workspace manager for Niri

use std::sync::Arc;
use tokio::sync::RwLock;
use std::collections::HashMap;
use a11y_core::Result;
use crate::types::{NiriWorkspace, NiriWorkspaceLayout, NiriWorkspaceOrientation, NiriEvent, NiriAction, NiriResult};
use crate::config::WorkspaceManagerConfig;
use crate::ipc::NiriIpcClient;
use crate::traits::WorkspaceManager;
use tracing::{debug, info};

/// Workspace manager implementation
pub struct WorkspaceManagerImpl {
    config: Arc<RwLock<WorkspaceManagerConfig>>,
    ipc_client: Arc<NiriIpcClient>,
    workspaces: Arc<RwLock<HashMap<String, NiriWorkspace>>>,
    active_workspace: Arc<RwLock<Option<String>>>,
    running: Arc<RwLock<bool>>,
    event_callbacks: Arc<RwLock<Vec<Box<dyn Fn(NiriEvent) + Send + Sync>>>>,
}

use std::collections::HashMap;

impl WorkspaceManagerImpl {
    /// Create a new workspace manager
    pub fn new(ipc_client: Arc<NiriIpcClient>) -> Self {
        Self {
            config: Arc::new(RwLock::new(WorkspaceManagerConfig::default())),
            ipc_client,
            workspaces: Arc::new(RwLock::new(HashMap::new())),
            active_workspace: Arc::new(RwLock::new(None)),
            running: Arc::new(RwLock::new(false)),
            event_callbacks: Arc::new(RwLock::new(Vec::new())),
        }
    }
}

#[async_trait::async_trait]
impl WorkspaceManager for WorkspaceManagerImpl {
    async fn initialize(&self, config: &WorkspaceManagerConfig) -> Result<()> {
        *self.config.write().await = config.clone();
        info!("Workspace manager initialized");
        Ok(())
    }

    async fn start(&self) -> Result<()> {
        *self.running.write().await = true;
        
        // Load initial workspaces
        self.refresh_workspaces().await?;
        
        info!("Workspace manager started");
        Ok(())
    }

    async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;
        info!("Workspace manager stopped");
        Ok(())
    }

    async fn get_workspaces(&self) -> Result<Vec<NiriWorkspace>> {
        self.refresh_workspaces().await?;
        Ok(self.workspaces.read().await.values().cloned().collect())
    }

    async fn get_active_workspace(&self) -> Result<Option<NiriWorkspace>> {
        let active = self.active_workspace.read().await.clone();
        if let Some(name) = active {
            Ok(self.workspaces.read().await.get(&name).cloned())
        } else {
            self.refresh_workspaces().await?;
            let active = self.active_workspace.read().await.clone();
            if let Some(name) = active {
                Ok(self.workspaces.read().await.get(&name).cloned())
            } else {
                Ok(None)
            }
        }
    }

    async fn activate_workspace(&self, name: &str) -> Result<()> {
        let result = self.ipc_client.send(NiriAction::ActivateWorkspace { name: name.to_string() }).await?;
        if matches!(result, NiriResult::Ok) {
            *self.active_workspace.write().await = Some(name.to_string());
            self.notify_event(NiriEvent::WorkspaceActivated { name: name.to_string() }).await;
        }
        Ok(())
    }

    async fn create_workspace(&self, name: &str) -> Result<()> {
        let result = self.ipc_client.send(NiriAction::CreateWorkspace { name: name.to_string() }).await?;
        if matches!(result, NiriResult::Ok) {
            self.refresh_workspaces().await?;
        }
        Ok(())
    }

    async fn destroy_workspace(&self, name: &str) -> Result<()> {
        let result = self.ipc_client.send(NiriAction::DestroyWorkspace { name: name.to_string() }).await?;
        if matches!(result, NiriResult::Ok) {
            self.workspaces.write().await.remove(name);
            if self.active_workspace.read().await.as_ref() == Some(&name.to_string()) {
                *self.active_workspace.write().await = None;
            }
            self.notify_event(NiriEvent::WorkspaceDestroyed { name: name.to_string() }).await;
        }
        Ok(())
    }

    async fn set_layout(&self, name: &str, layout: &str) -> Result<()> {
        let result = self.ipc_client.send(NiriAction::SetWorkspaceLayout { 
            name: name.to_string(), 
            layout: layout.to_string() 
        }).await?;
        
        if matches!(result, NiriResult::Ok) {
            if let Some(workspace) = self.workspaces.write().await.get_mut(name) {
                workspace.layout = match layout {
                    "column" => NiriWorkspaceLayout::Column,
                    "row" => NiriWorkspaceLayout::Row,
                    "grid" => NiriWorkspaceLayout::Grid,
                    _ => NiriWorkspaceLayout::Custom,
                };
            }
            self.notify_event(NiriEvent::WorkspaceLayoutChanged { 
                name: name.to_string(), 
                layout: layout.to_string() 
            }).await;
        }
        Ok(())
    }

    async fn on_workspace_event(&self, listener: Box<dyn Fn(NiriEvent) + Send + Sync>) {
        self.event_callbacks.write().await.push(listener);
    }
}

impl WorkspaceManagerImpl {
    /// Refresh workspaces from Niri
    async fn refresh_workspaces(&self) -> Result<()> {
        let result = self.ipc_client.send(NiriAction::GetWorkspaces).await?;
        if let NiriResult::Workspaces(workspaces) = result {
            let mut workspace_map = self.workspaces.write().await;
            workspace_map.clear();
            
            for workspace in workspaces {
                if workspace.active {
                    *self.active_workspace.write().await = Some(workspace.name.clone());
                }
                workspace_map.insert(workspace.name.clone(), workspace);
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

impl Default for WorkspaceManagerImpl {
    fn default() -> Self {
        panic!("WorkspaceManagerImpl requires IPC client")
    }
}