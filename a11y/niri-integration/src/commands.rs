//! Niri commands for accessibility

use std::sync::Arc;
use tokio::sync::RwLock;
use a11y_core::Result;
use crate::types::{NiriAction, NiriResult, NiriKeybinding, KeyCombination, ModifierKey, Key, SpecialKey, NiriActionHandler};
use crate::ipc::NiriIpcClient;
use crate::window_manager::WindowManager;
use crate::workspace_manager::WorkspaceManager;
use crate::keyboard_manager::KeyboardManager;
use tracing::{debug, info};

/// Niri commands for accessibility
pub struct NiriCommands {
    ipc_client: Arc<NiriIpcClient>,
    window_manager: Arc<WindowManager>,
    workspace_manager: Arc<WorkspaceManager>,
    keyboard_manager: Arc<KeyboardManager>,
    keybindings: Arc<RwLock<HashMap<String, NiriKeybinding>>>,
}

use std::collections::HashMap;

impl NiriCommands {
    /// Create new Niri commands
    pub fn new(
        ipc_client: Arc<NiriIpcClient>,
        window_manager: Arc<WindowManager>,
        workspace_manager: Arc<WorkspaceManager>,
        keyboard_manager: Arc<KeyboardManager>,
    ) -> Self {
        let mut commands = Self {
            ipc_client,
            window_manager,
            workspace_manager,
            keyboard_manager,
            keybindings: Arc::new(RwLock::new(HashMap::new())),
        };
        
        commands.load_default_keybindings();
        commands
    }

    /// Load default accessibility keybindings
    fn load_default_keybindings(&mut self) {
        let defaults = Self::default_keybindings();
        for kb in defaults {
            self.keybindings.blocking_write().insert(kb.id.clone(), kb);
        }
    }

    /// Default accessibility keybindings for Niri
    fn default_keybindings() -> Vec<NiriKeybinding> {
        vec![
            // Window management
            Self::make_kb("focus_window", "Focus Window", "Focus window by ID",
                vec![ModifierKey::Super], Key::Special(SpecialKey::F), NiriActionHandler::FocusWindow(String::new())),
            Self::make_kb("move_window_workspace", "Move Window to Workspace", "Move focused window to workspace",
                vec![ModifierKey::Super, ModifierKey::Shift], Key::Special(SpecialKey::M), NiriActionHandler::MoveWindowToWorkspace { window_id: String::new(), workspace: String::new() }),
            Self::make_kb("toggle_maximize", "Toggle Maximize", "Toggle window maximize",
                vec![ModifierKey::Super], Key::Special(SpecialKey::Return), NiriActionHandler::ToggleMaximize),
            Self::make_kb("toggle_minimize", "Toggle Minimize", "Toggle window minimize",
                vec![ModifierKey::Super, ModifierKey::Shift], Key::Special(SpecialKey::Return), NiriActionHandler::ToggleMinimize),
            Self::make_kb("toggle_fullscreen", "Toggle Fullscreen", "Toggle window fullscreen",
                vec![ModifierKey::Super], Key::Special(SpecialKey::F11), NiriActionHandler::ToggleFullscreen),
            Self::make_kb("close_window", "Close Window", "Close focused window",
                vec![ModifierKey::Super], Key::Special(SpecialKey::Q), NiriActionHandler::CloseWindow),
            
            // Workspace management
            Self::make_kb("next_workspace", "Next Workspace", "Switch to next workspace",
                vec![ModifierKey::Super], Key::Special(SpecialKey::Right), NiriActionHandler::NextWorkspace),
            Self::make_kb("prev_workspace", "Previous Workspace", "Switch to previous workspace",
                vec![ModifierKey::Super], Key::Special(SpecialKey::Left), NiriActionHandler::PrevWorkspace),
            Self::make_kb("activate_workspace", "Activate Workspace", "Activate workspace by name",
                vec![ModifierKey::Super], Key::Special(SpecialKey::W), NiriActionHandler::ActivateWorkspace(String::new())),
            Self::make_kb("create_workspace", "Create Workspace", "Create new workspace",
                vec![ModifierKey::Super, ModifierKey::Shift], Key::Special(SpecialKey::N), NiriActionHandler::CreateWorkspace),
            Self::make_kb("destroy_workspace", "Destroy Workspace", "Destroy current workspace",
                vec![ModifierKey::Super, ModifierKey::Shift], Key::Special(SpecialKey::Q), NiriActionHandler::DestroyWorkspace),
            Self::make_kb("toggle_layout", "Toggle Layout", "Toggle workspace layout",
                vec![ModifierKey::Super], Key::Special(SpecialKey::L), NiriActionHandler::ToggleLayout),
            Self::make_kb("next_layout", "Next Layout", "Cycle workspace layouts",
                vec![ModifierKey::Super, ModifierKey::Shift], Key::Special(SpecialKey::L), NiriActionHandler::NextLayout),
            
            // Keyboard
            Self::make_kb("set_keyboard_layout", "Set Keyboard Layout", "Set keyboard layout",
                vec![ModifierKey::Super], Key::Special(SpecialKey::K), NiriActionHandler::SetKeyboardLayout(String::new())),
            Self::make_kb("next_keyboard_layout", "Next Keyboard Layout", "Cycle keyboard layouts",
                vec![ModifierKey::Super, ModifierKey::Shift], Key::Special(SpecialKey::K), NiriActionHandler::NextKeyboardLayout),
            
            // Commands
            Self::make_kb("exec", "Execute Command", "Execute shell command",
                vec![ModifierKey::Super], Key::Special(SpecialKey::R), NiriActionHandler::Exec(String::new())),
        ]
    }

    fn make_kb(
        id: &str,
        name: &str,
        description: &str,
        modifiers: Vec<ModifierKey>,
        key: Key,
        handler: NiriActionHandler,
    ) -> NiriKeybinding {
        NiriKeybinding {
            id: id.to_string(),
            name: name.to_string(),
            description: description.to_string(),
            keys: KeyCombination { modifiers, key },
            handler,
            enabled: true,
        }
    }

    /// Execute a command
    pub async fn execute(&self, action: NiriActionHandler) -> Result<()> {
        match action {
            NiriActionHandler::FocusWindow(id) => {
                self.window_manager.focus_window(&id).await?;
            }
            NiriActionHandler::MoveWindowToWorkspace { window_id, workspace } => {
                self.window_manager.move_to_workspace(&window_id, &workspace).await?;
            }
            NiriActionHandler::ToggleMaximize => {
                if let Some(window) = self.window_manager.get_focused_window().await? {
                    self.window_manager.maximize(&window.id).await?;
                }
            }
            NiriActionHandler::ToggleMinimize => {
                if let Some(window) = self.window_manager.get_focused_window().await? {
                    self.window_manager.minimize(&window.id).await?;
                }
            }
            NiriActionHandler::ToggleFullscreen => {
                if let Some(window) = self.window_manager.get_focused_window().await? {
                    self.window_manager.fullscreen(&window.id).await?;
                }
            }
            NiriActionHandler::CloseWindow => {
                if let Some(window) = self.window_manager.get_focused_window().await? {
                    self.window_manager.close(&window.id).await?;
                }
            }
            NiriActionHandler::NextWorkspace => {
                let workspaces = self.workspace_manager.get_workspaces().await?;
                if let Some(active) = self.workspace_manager.get_active_workspace().await? {
                    if let Some(idx) = workspaces.iter().position(|w| w.name == active.name) {
                        let next = (idx + 1) % workspaces.len();
                        self.workspace_manager.activate_workspace(&workspaces[next].name).await?;
                    }
                }
            }
            NiriActionHandler::PrevWorkspace => {
                let workspaces = self.workspace_manager.get_workspaces().await?;
                if let Some(active) = self.workspace_manager.get_active_workspace().await? {
                    if let Some(idx) = workspaces.iter().position(|w| w.name == active.name) {
                        let prev = if idx == 0 { workspaces.len() - 1 } else { idx - 1 };
                        self.workspace_manager.activate_workspace(&workspaces[prev].name).await?;
                    }
                }
            }
            NiriActionHandler::ActivateWorkspace(name) => {
                self.workspace_manager.activate_workspace(&name).await?;
            }
            NiriActionHandler::CreateWorkspace => {
                let name = format!("workspace-{}", uuid::Uuid::new_v4().to_string()[..8].to_string());
                self.workspace_manager.create_workspace(&name).await?;
            }
            NiriActionHandler::DestroyWorkspace => {
                if let Some(active) = self.workspace_manager.get_active_workspace().await? {
                    self.workspace_manager.destroy_workspace(&active.name).await?;
                }
            }
            NiriActionHandler::ToggleLayout => {
                if let Some(active) = self.workspace_manager.get_active_workspace().await? {
                    let next = match active.layout {
                        crate::types::NiriWorkspaceLayout::Column => "row",
                        crate::types::NiriWorkspaceLayout::Row => "grid",
                        crate::types::NiriWorkspaceLayout::Grid => "column",
                        crate::types::NiriWorkspaceLayout::Custom => "column",
                    };
                    self.workspace_manager.set_layout(&active.name, next).await?;
                }
            }
            NiriActionHandler::NextLayout => {
                if let Some(active) = self.workspace_manager.get_active_workspace().await? {
                    let next = match active.layout {
                        crate::types::NiriWorkspaceLayout::Column => "row",
                        crate::types::NiriWorkspaceLayout::Row => "grid",
                        crate::types::NiriWorkspaceLayout::Grid => "column",
                        crate::types::NiriWorkspaceLayout::Custom => "column",
                    };
                    self.workspace_manager.set_layout(&active.name, next).await?;
                }
            }
            NiriActionHandler::SetKeyboardLayout(layout) => {
                self.keyboard_manager.set_layout(&layout).await?;
            }
            NiriActionHandler::NextKeyboardLayout => {
                // Would cycle through available layouts
            }
            NiriActionHandler::Exec(cmd) => {
                let _ = self.ipc_client.send(crate::types::NiriAction::Exec { command: cmd }).await?;
            }
            NiriActionHandler::Custom(_) => {
                // Custom action
            }
        }
        Ok(())
    }

    /// Handle keybinding
    pub async fn handle_keybinding(&self, combination: KeyCombination) -> Result<bool> {
        let keybindings = self.keybindings.read().await;
        for kb in keybindings.values() {
            if kb.enabled && kb.keys == combination {
                return self.execute(kb.handler.clone()).await.map(|_| true);
            }
        }
        Ok(false)
    }

    /// Get all keybindings
    pub async fn keybindings(&self) -> Vec<NiriKeybinding> {
        self.keybindings.read().await.values().cloned().collect()
    }
}