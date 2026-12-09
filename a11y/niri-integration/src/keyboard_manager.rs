//! Keyboard manager for Niri

use std::sync::Arc;
use tokio::sync::RwLock;
use a11y_core::Result;
use crate::types::{NiriKeyboardLayout, NiriModifierState, NiriEvent, NiriAction, NiriResult};
use crate::config::KeyboardManagerConfig;
use crate::ipc::NiriIpcClient;
use crate::traits::KeyboardManager;
use tracing::{debug, info};

/// Keyboard manager implementation
pub struct KeyboardManagerImpl {
    config: Arc<RwLock<KeyboardManagerConfig>>,
    ipc_client: Arc<NiriIpcClient>,
    current_layout: Arc<RwLock<Option<NiriKeyboardLayout>>>,
    modifiers: Arc<RwLock<NiriModifierState>>,
    running: Arc<RwLock<bool>>,
    event_callbacks: Arc<RwLock<Vec<Box<dyn Fn(NiriEvent) + Send + Sync>>>>,
}

impl KeyboardManagerImpl {
    /// Create a new keyboard manager
    pub fn new(ipc_client: Arc<NiriIpcClient>) -> Self {
        Self {
            config: Arc::new(RwLock::new(KeyboardManagerConfig::default())),
            ipc_client,
            current_layout: Arc::new(RwLock::new(None)),
            modifiers: Arc::new(RwLock::new(NiriModifierState::default())),
            running: Arc::new(RwLock::new(false)),
            event_callbacks: Arc::new(RwLock::new(Vec::new())),
        }
    }
}

#[async_trait::async_trait]
impl KeyboardManager for KeyboardManagerImpl {
    async fn initialize(&self, config: &KeyboardManagerConfig) -> Result<()> {
        *self.config.write().await = config.clone();
        info!("Keyboard manager initialized");
        Ok(())
    }

    async fn start(&self) -> Result<()> {
        *self.running.write().await = true;
        
        // Load initial layout
        self.refresh_layout().await?;
        
        info!("Keyboard manager started");
        Ok(())
    }

    async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;
        info!("Keyboard manager stopped");
        Ok(())
    }

    async fn get_layout(&self) -> Result<NiriKeyboardLayout> {
        self.refresh_layout().await?;
        Ok(self.current_layout.read().await.clone().unwrap_or_default())
    }

    async fn set_layout(&self, layout: &str) -> Result<()> {
        let result = self.ipc_client.send(crate::types::NiriAction::SetKeyboardLayout { layout: layout.to_string() }).await?;
        if matches!(result, crate::types::NiriResult::Ok) {
            self.refresh_layout().await?;
        }
        Ok(())
    }

    async fn get_modifiers(&self) -> Result<NiriModifierState> {
        Ok(self.modifiers.read().await.clone())
    }

    async fn simulate_key(&self, key: &str, modifiers: &[String]) -> Result<()> {
        // Would send key event via Niri
        let mut cmd = String::new();
        for m in modifiers {
            cmd.push_str(&format!("{} ", m));
        }
        cmd.push_str(key);
        
        let result = self.ipc_client.send(crate::types::NiriAction::Exec { command: cmd }).await?;
        Ok(())
    }

    async fn on_keyboard_event(&self, listener: Box<dyn Fn(NiriEvent) + Send + Sync>) {
        self.event_callbacks.write().await.push(listener);
    }
}

impl KeyboardManagerImpl {
    /// Refresh keyboard layout from Niri
    async fn refresh_layout(&self) -> Result<()> {
        let result = self.ipc_client.send(crate::types::NiriAction::GetKeyboardLayout).await?;
        if let crate::types::NiriResult::KeyboardLayout(layout) = result {
            *self.current_layout.write().await = Some(layout);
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

impl Default for KeyboardManagerImpl {
    fn default() -> Self {
        panic!("KeyboardManagerImpl requires IPC client")
    }
}