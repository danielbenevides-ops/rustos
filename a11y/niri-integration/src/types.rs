//! Niri integration types and data structures

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use a11y_core::types::{Point, Rectangle};

/// Niri window
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NiriWindow {
    /// Window ID
    pub id: String,
    /// App ID
    pub app_id: String,
    /// Window title
    pub title: String,
    /// Window geometry
    pub geometry: Rectangle,
    /// Workspace
    pub workspace: String,
    /// Window state
    pub state: WindowState,
    /// Is focused
    pub focused: bool,
    /// Is fullscreen
    pub fullscreen: bool,
    /// Opacity
    pub opacity: f32,
    /// Border
    pub border: String,
    /// PID
    pub pid: Option<u32>,
}

/// Window state
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WindowState {
    Normal,
    Maximized,
    Minimized,
    Fullscreen,
    Tiled,
    Floating,
}

/// Niri workspace
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NiriWorkspace {
    /// Workspace name
    pub name: String,
    /// Workspace ID
    pub id: String,
    /// Is active
    pub active: bool,
    /// Windows in workspace
    pub windows: Vec<String>,
    /// Layout
    pub layout: WorkspaceLayout,
    /// Orientation
    pub orientation: WorkspaceOrientation,
}

/// Workspace layout
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WorkspaceLayout {
    Column,
    Row,
    Grid,
    Custom,
}

/// Workspace orientation
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WorkspaceOrientation {
    Horizontal,
    Vertical,
}

/// Niri keyboard layout
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NiriKeyboardLayout {
    /// Layout name
    pub name: String,
    /// Layout variant
    pub variant: Option<String>,
    /// Options
    pub options: Vec<String>,
}

/// Niri modifier state
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NiriModifierState {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub super_key: bool,
    pub caps_lock: bool,
    pub num_lock: bool,
}

/// Niri IPC message
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum NiriMessage {
    /// Request
    Request { id: u64, action: NiriAction },
    /// Response
    Response { id: u64, result: NiriResult },
    /// Event
    Event { event: NiriEvent },
}

/// Niri action
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum NiriAction {
    /// Get windows
    GetWindows,
    /// Get workspaces
    GetWorkspaces,
    /// Get focused window
    GetFocusedWindow,
    /// Get keyboard layout
    GetKeyboardLayout,
    /// Focus window
    FocusWindow { id: String },
    /// Move window to workspace
    MoveWindowToWorkspace { window_id: String, workspace: String },
    /// Set window geometry
    SetWindowGeometry { id: String, x: i32, y: i32, width: u32, height: u32 },
    /// Maximize window
    MaximizeWindow { id: String },
    /// Minimize window
    MinimizeWindow { id: String },
    /// Fullscreen window
    FullscreenWindow { id: String },
    /// Close window
    CloseWindow { id: String },
    /// Set window opacity
    SetWindowOpacity { id: String, opacity: f32 },
    /// Activate workspace
    ActivateWorkspace { name: String },
    /// Create workspace
    CreateWorkspace { name: String },
    /// Destroy workspace
    DestroyWorkspace { name: String },
    /// Set workspace layout
    SetWorkspaceLayout { name: String, layout: String },
    /// Set keyboard layout
    SetKeyboardLayout { layout: String },
    /// Execute command
    Exec { command: String },
    /// Custom action
    Custom { action: String, params: HashMap<String, String> },
}

/// Niri result
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum NiriResult {
    Ok,
    Windows(Vec<NiriWindow>),
    Workspaces(Vec<NiriWorkspace>),
    FocusedWindow(Option<NiriWindow>),
    KeyboardLayout(NiriKeyboardLayout),
    Error(String),
}

/// Niri event
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum NiriEvent {
    WindowOpened { window: NiriWindow },
    WindowClosed { id: String },
    WindowFocused { id: String },
    WindowMoved { id: String, workspace: String },
    WindowGeometryChanged { id: String, geometry: Rectangle },
    WindowStateChanged { id: String, state: WindowState },
    WorkspaceActivated { name: String },
    WorkspaceCreated { workspace: NiriWorkspace },
    WorkspaceDestroyed { name: String },
    WorkspaceLayoutChanged { name: String, layout: String },
    KeyboardLayoutChanged { layout: NiriKeyboardLayout },
    ModifierStateChanged { modifiers: NiriModifierState },
    Error { message: String },
}

/// Niri integration status
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NiriIntegrationStatus {
    /// Whether connected
    pub connected: bool,
    /// Socket path
    pub socket_path: Option<String>,
    /// Windows count
    pub windows_count: usize,
    /// Workspaces count
    pub workspaces_count: usize,
    /// Active workspace
    pub active_workspace: Option<String>,
    /// Focused window
    pub focused_window: Option<String>,
    /// Keyboard layout
    pub keyboard_layout: Option<String>,
}

/// Keybinding for Niri
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NiriKeybinding {
    /// Action ID
    pub id: String,
    /// Human-readable name
    pub name: String,
    /// Description
    pub description: String,
    /// Key combination
    pub keys: KeyCombination,
    /// Action handler
    pub handler: NiriActionHandler,
    /// Whether action is enabled
    pub enabled: bool,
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

/// Niri action handler
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum NiriActionHandler {
    FocusWindow(String),
    MoveWindowToWorkspace { window_id: String, workspace: String },
    ToggleMaximize,
    ToggleMinimize,
    ToggleFullscreen,
    CloseWindow,
    NextWorkspace,
    PrevWorkspace,
    ActivateWorkspace(String),
    CreateWorkspace,
    DestroyWorkspace,
    ToggleLayout,
    NextLayout,
    SetKeyboardLayout(String),
    NextKeyboardLayout,
    Exec(String),
    Custom(String),
}