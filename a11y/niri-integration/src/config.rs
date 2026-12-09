//! Niri integration configuration

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use a11y_core::config::KeybindingConfig;

/// Niri integration configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NiriIntegrationConfig {
    /// IPC configuration
    pub ipc: IpcConfig,
    /// Window manager configuration
    pub window_manager: WindowManagerConfig,
    /// Workspace manager configuration
    pub workspace_manager: WorkspaceManagerConfig,
    /// Keyboard manager configuration
    pub keyboard_manager: KeyboardManagerConfig,
    /// Keybinding configuration
    pub keybindings: KeybindingConfig,
    /// General settings
    pub general: GeneralConfig,
}

/// IPC configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpcConfig {
    /// Enable IPC
    pub enabled: bool,
    /// Niri socket path
    pub socket_path: Option<String>,
    /// Auto-connect
    pub auto_connect: bool,
    /// Reconnect interval (ms)
    pub reconnect_interval: u32,
    /// Command timeout (ms)
    pub command_timeout: u32,
}

impl Default for IpcConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            socket_path: None,
            auto_connect: true,
            reconnect_interval: 5000,
            command_timeout: 1000,
        }
    }
}

/// Window manager configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowManagerConfig {
    /// Enable window manager
    pub enabled: bool,
    /// Track window focus
    pub track_focus: bool,
    /// Track window geometry
    pub track_geometry: bool,
    /// Track window state
    pub track_state: bool,
    /// Window rules
    pub rules: Vec<WindowRule>,
}

impl Default for WindowManagerConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            track_focus: true,
            track_geometry: true,
            track_state: true,
            rules: vec![],
        }
    }
}

/// Window rule
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowRule {
    /// Rule name
    pub name: String,
    /// Match criteria
    pub match_criteria: WindowMatchCriteria,
    /// Actions
    pub actions: Vec<WindowAction>,
}

/// Window match criteria
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowMatchCriteria {
    /// App ID pattern
    pub app_id: Option<String>,
    /// Title pattern
    pub title: Option<String>,
    /// Window type
    pub window_type: Option<String>,
    /// Workspace
    pub workspace: Option<String>,
}

/// Window action
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WindowAction {
    Focus,
    MoveToWorkspace { workspace: String },
    SetGeometry { x: i32, y: i32, width: u32, height: u32 },
    Maximize,
    Minimize,
    Fullscreen,
    Close,
    SetOpacity { opacity: f32 },
    SetBorder { border: String },
    Custom { action: String, params: HashMap<String, String> },
}

/// Workspace manager configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceManagerConfig {
    /// Enable workspace manager
    pub enabled: bool,
    /// Track active workspace
    pub track_active: bool,
    /// Track workspace layouts
    pub track_layouts: bool,
    /// Workspace rules
    pub rules: Vec<WorkspaceRule>,
}

impl Default for WorkspaceManagerConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            track_active: true,
            track_layouts: true,
            rules: vec![],
        }
    }
}

/// Workspace rule
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceRule {
    /// Rule name
    pub name: String,
    /// Workspace name/pattern
    pub workspace: String,
    /// Actions
    pub actions: Vec<WorkspaceAction>,
}

/// Workspace action
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WorkspaceAction {
    Activate,
    MoveWindow { window_id: String },
    SetLayout { layout: String },
    SetOrientation { orientation: String },
    Custom { action: String, params: HashMap<String, String> },
}

/// Keyboard manager configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyboardManagerConfig {
    /// Enable keyboard manager
    pub enabled: bool,
    /// Track keyboard focus
    pub track_focus: bool,
    /// Track keyboard layout
    pub track_layout: bool,
    /// Track modifiers
    pub track_modifiers: bool,
    /// Keybindings
    pub keybindings: Vec<NiriKeybinding>,
}

impl Default for KeyboardManagerConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            track_focus: true,
            track_layout: true,
            track_modifiers: true,
            keybindings: vec![],
        }
    }
}

/// Niri keybinding
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NiriKeybinding {
    /// Action name
    pub action: String,
    /// Key combination
    pub keys: KeyCombination,
    /// Description
    pub description: String,
}

/// Key combination
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct KeyCombination {
    /// Modifiers
    pub modifiers: Vec<ModifierKey>,
    /// Main key
    pub key: Key,
}

/// Modifier key
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModifierKey {
    Ctrl,
    Shift,
    Alt,
    Super,
    Hyper,
    Meta,
}

/// Key
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Key {
    Char(char),
    F(u8),
    Special(SpecialKey),
}

/// Special key
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SpecialKey {
    Enter,
    Escape,
    Tab,
    Backspace,
    Delete,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
    Up,
    Down,
    Left,
    Right,
    Space,
    CapsLock,
    NumLock,
    ScrollLock,
    PrintScreen,
    Pause,
    Menu,
}

/// General settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneralConfig {
    /// Enable Niri integration on startup
    pub enabled: bool,
    /// Auto-start with desktop session
    pub autostart: bool,
    /// Enable debug logging
    pub debug: bool,
    /// Configuration file path
    pub config_path: Option<String>,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            autostart: true,
            debug: false,
            config_path: None,
        }
    }
}

impl Default for NiriIntegrationConfig {
    fn default() -> Self {
        Self {
            ipc: IpcConfig::default(),
            window_manager: WindowManagerConfig::default(),
            workspace_manager: WorkspaceManagerConfig::default(),
            keyboard_manager: KeyboardManagerConfig::default(),
            keybindings: KeybindingConfig::default(),
            general: GeneralConfig::default(),
        }
    }
}