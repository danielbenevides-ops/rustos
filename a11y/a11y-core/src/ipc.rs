//! IPC (Inter-Process Communication) for accessibility services

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::{mpsc, RwLock};
use tokio::net::{UnixListener, UnixStream};
use tokio::io::{AsyncReadExt, AsyncWriteExt, BufReader, BufWriter};
use tracing::{debug, info, warn, error};
use uuid::Uuid;

use crate::{A11yError, Result};
use crate::events::A11yEvent;
use crate::types::*;

/// IPC message types
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub enum IpcMessage {
    // Request/Response
    Request { id: String, method: String, params: serde_json::Value },
    Response { id: String, result: serde_json::Value },
    Error { id: String, code: i32, message: String },

    // Events
    Event(A11yEvent),

    // Service management
    RegisterService { name: String, pid: u32 },
    UnregisterService { name: String },
    ListServices,
    ServiceList(Vec<ServiceInfo>),

    // Configuration
    GetConfig { path: String },
    SetConfig { path: String, value: serde_json::Value },
    ConfigChanged(A11yConfigSnapshot),

    // Screen reader
    Speak { text: String, interrupt: bool },
    StopSpeech,
    SetSpeechRate { rate: f32 },
    SetSpeechPitch { pitch: f32 },
    SetSpeechVolume { volume: f32 },
    SetVoice { voice: String },
    SayAll { root_id: String },

    // Magnifier
    SetZoom { zoom: f32 },
    SetMagnifierPosition { x: i32, y: i32 },
    SetMagnifierMode { mode: MagnifierMode },
    SetFollowMode { mode: FollowMode },
    ToggleCrosshair { enabled: bool },
    ToggleLens { enabled: bool },
    SetColorEnhancement { enhancement: ColorEnhancement },

    // On-screen keyboard
    ShowKeyboard,
    HideKeyboard,
    ToggleKeyboard,
    SetKeyboardLayout { layout: String },
    SetKeyboardTheme { theme: KeyboardTheme },
    SetKeyboardPosition { position: KeyboardPosition },
    KeyPress { key: String, modifiers: Vec<String> },

    // High contrast
    SetHighContrast { enabled: bool },
    SetHighContrastTheme { theme: HighContrastTheme },
    SetCustomColors { colors: CustomColorConfig },
    CycleHighContrastTheme,
    IncreaseContrast,
    DecreaseContrast,

    // Cursor
    SetCursorTheme { theme: String },
    SetCursorSize { size: u32 },
    SetLargeCursor { enabled: bool },
    SetCursorColors { foreground: String, background: String },

    // Sticky keys
    SetStickyKeys { enabled: bool },
    SetSlowKeys { enabled: bool, delay_ms: u32 },
    SetBounceKeys { enabled: bool, delay_ms: u32 },
    SetMouseKeys { enabled: bool },
    SetToggleKeys { enabled: bool },

    // Voice control
    StartListening,
    StopListening,
    ToggleListening,
    AddVoiceCommand { command: VoiceCommand },
    RemoveVoiceCommand { name: String },
    StartDictation,
    StopDictation,
    SetWakeWord { wake_word: Option<String> },

    // Braille
    ConnectBraille { device: Option<String> },
    DisconnectBraille,
    WriteBraille { text: String },
    SetBrailleTable { table: String },
    SetBrailleGrade { grade: BrailleGrade },
    PanBrailleLeft,
    PanBrailleRight,

    // Sign language
    StartSignLanguage,
    StopSignLanguage,
    TranslateSignLanguage { text: String },
    SetSignLanguageAvatar { avatar: AvatarConfig },
    SetSignLanguageSpeed { speed: f32 },
    ReplaySignLanguage,
    ToggleSignLanguageText { show: bool },

    // Testing
    RunTestSuite { suite: String },
    RunTest { suite: String, test: String },
    ListTestSuites,
    GenerateTestReport { format: ReportFormat },

    // WCAG
    CheckWcagGuideline { guideline: String },
    CheckAllWcag,
    GetWcagGuideline { id: String },
    ListWcagGuidelines,
    SetWcagTargetLevel { level: WcagLevel },

    // Niri
    SendNiriKeybinding { binding: String },
    ExecuteNiriAction { action: NiriAction },
    GetNiriWorkspaces,
    GetNiriWindows,
    AnnounceNiriWorkspaceChange { workspace: WorkspaceInfo },
    AnnounceNiriWindowFocus { window: WindowInfo },

    // System
    Ping,
    Pong,
    Shutdown,
}

/// Service info for IPC
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ServiceInfo {
    pub name: String,
    pub pid: u32,
    pub version: String,
    pub status: ServiceStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ServiceStatus {
    Starting,
    Running,
    Stopping,
    Stopped,
    Error,
}

/// Config snapshot for IPC
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct A11yConfigSnapshot {
    pub version: String,
    pub timestamp: u64,
    pub changed_keys: Vec<String>,
}

/// IPC client for communicating with accessibility daemon
pub struct IpcClient {
    socket_path: PathBuf,
    stream: Option<UnixStream>,
    pending_requests: Arc<RwLock<HashMap<String, tokio::sync::oneshot::Sender<IpcMessage>>>>,
    event_tx: mpsc::UnboundedSender<A11yEvent>,
    event_rx: Option<mpsc::UnboundedReceiver<A11yEvent>>,
}

impl IpcClient {
    /// Create a new IPC client
    pub fn new(socket_path: PathBuf) -> Self {
        let (event_tx, event_rx) = mpsc::unbounded_channel();
        Self {
            socket_path,
            stream: None,
            pending_requests: Arc::new(RwLock::new(HashMap::new())),
            event_tx,
            event_rx: Some(event_rx),
        }
    }

    /// Connect to the daemon
    pub async fn connect(&mut self) -> Result<()> {
        let stream = UnixStream::connect(&self.socket_path).await?;
        self.stream = Some(stream);
        info!("Connected to accessibility daemon at {:?}", self.socket_path);

        // Start reading loop
        let stream = self.stream.as_mut().unwrap();
        let (reader, writer) = stream.into_split();
        let mut reader = BufReader::new(reader);
        let mut writer = BufWriter::new(writer);
        let pending = self.pending_requests.clone();
        let event_tx = self.event_tx.clone();

        tokio::spawn(async move {
            let mut buffer = Vec::new();
            loop {
                match reader.read_buf(&mut buffer).await {
                    Ok(0) => break, // EOF
                    Ok(_) => {
                        // Try to parse complete messages
                        while let Some((msg, consumed)) = Self::parse_message(&buffer) {
                            buffer.drain(0..consumed);

                            match msg {
                                IpcMessage::Response { id, .. } | IpcMessage::Error { id, .. } => {
                                    let mut pending = pending.write().await;
                                    if let Some(tx) = pending.remove(&id) {
                                        let _ = tx.send(msg);
                                    }
                                }
                                IpcMessage::Event(event) => {
                                    let _ = event_tx.send(event);
                                }
                                _ => {
                                    debug!("Received unexpected message: {:?}", msg);
                                }
                            }
                        }
                    }
                    Err(e) => {
                        error!("IPC read error: {}", e);
                        break;
                    }
                }
            }
        });

        Ok(())
    }

    /// Send a request and wait for response
    pub async fn request(&mut self, method: &str, params: serde_json::Value) -> Result<serde_json::Value> {
        let id = Uuid::new_v4().to_string();
        let (tx, rx) = tokio::sync::oneshot::channel();

        {
            let mut pending = self.pending_requests.write().await;
            pending.insert(id.clone(), tx);
        }

        let msg = IpcMessage::Request {
            id: id.clone(),
            method: method.to_string(),
            params,
        };

        self.send_message(msg).await?;

        match tokio::time::timeout(std::time::Duration::from_secs(30), rx).await {
            Ok(Ok(IpcMessage::Response { result, .. })) => Ok(result),
            Ok(Ok(IpcMessage::Error { message, .. })) => Err(A11yError::Internal(message)),
            Ok(Ok(_)) => Err(A11yError::Internal("Unexpected response type".into())),
            Ok(Err(_)) => Err(A11yError::Internal("Request cancelled".into())),
            Err(_) => Err(A11yError::Timeout("Request timeout".into())),
        }
    }

    /// Send a notification (no response expected)
    pub async fn notify(&mut self, msg: IpcMessage) -> Result<()> {
        self.send_message(msg).await
    }

    /// Get event receiver
    pub fn take_event_receiver(&mut self) -> Option<mpsc::UnboundedReceiver<A11yEvent>> {
        self.event_rx.take()
    }

    /// Send message
    async fn send_message(&mut self, msg: IpcMessage) -> Result<()> {
        let stream = self.stream.as_mut()
            .ok_or_else(|| A11yError::Internal("Not connected".into()))?;

        let data = serde_json::to_vec(&msg)?;
        let len = data.len() as u32;
        let mut buf = Vec::with_capacity(4 + data.len());
        buf.extend_from_slice(&len.to_le_bytes());
        buf.extend_from_slice(&data);

        stream.write_all(&buf).await?;
        stream.flush().await?;

        Ok(())
    }

    /// Parse message from buffer
    fn parse_message(buffer: &[u8]) -> Option<(IpcMessage, usize)> {
        if buffer.len() < 4 {
            return None;
        }

        let len = u32::from_le_bytes([buffer[0], buffer[1], buffer[2], buffer[3]]) as usize;
        if buffer.len() < 4 + len {
            return None;
        }

        let data = &buffer[4..4 + len];
        match serde_json::from_slice(data) {
            Ok(msg) => Some((msg, 4 + len)),
            Err(e) => {
                warn!("Failed to parse IPC message: {}", e);
                None
            }
        }
    }

    /// Convenience methods for common operations

    /// Speak text
    pub async fn speak(&mut self, text: &str, interrupt: bool) -> Result<()> {
        self.notify(IpcMessage::Speak {
            text: text.to_string(),
            interrupt,
        }).await
    }

    /// Stop speech
    pub async fn stop_speech(&mut self) -> Result<()> {
        self.notify(IpcMessage::StopSpeech).await
    }

    /// Set magnifier zoom
    pub async fn set_zoom(&mut self, zoom: f32) -> Result<()> {
        self.notify(IpcMessage::SetZoom { zoom }).await
    }

    /// Toggle high contrast
    pub async fn toggle_high_contrast(&mut self) -> Result<()> {
        self.notify(IpcMessage::SetHighContrast { enabled: true }).await
    }

    /// Show on-screen keyboard
    pub async fn show_keyboard(&mut self) -> Result<()> {
        self.notify(IpcMessage::ShowKeyboard).await
    }

    /// Hide on-screen keyboard
    pub async fn hide_keyboard(&mut self) -> Result<()> {
        self.notify(IpcMessage::HideKeyboard).await
    }

    /// Execute Niri action
    pub async fn execute_niri_action(&mut self, action: NiriAction) -> Result<()> {
        self.notify(IpcMessage::ExecuteNiriAction { action }).await
    }

    /// Send Niri keybinding
    pub async fn send_niri_keybinding(&mut self, binding: &str) -> Result<()> {
        self.notify(IpcMessage::SendNiriKeybinding { binding: binding.to_string() }).await
    }

    /// Run test suite
    pub async fn run_test_suite(&mut self, suite: &str) -> Result<TestResult> {
        let result = self.request("run_test_suite", serde_json::json!({ "suite": suite })).await?;
        Ok(serde_json::from_value(result)?)
    }

    /// Check WCAG guideline
    pub async fn check_wcag_guideline(&mut self, guideline: &str) -> Result<WcagStatus> {
        let result = self.request("check_wcag_guideline", serde_json::json!({ "guideline": guideline })).await?;
        Ok(serde_json::from_value(result)?)
    }

    /// Ping daemon
    pub async fn ping(&mut self) -> Result<()> {
        self.request("ping", serde_json::json!({})).await?;
        Ok(())
    }
}

/// IPC server for accessibility daemon
pub struct IpcServer {
    socket_path: PathBuf,
    listener: Option<UnixListener>,
    handlers: Arc<RwLock<HashMap<String, Box<dyn IpcHandler>>>>,
    event_bus: Arc<crate::events::EventBus>,
    clients: Arc<RwLock<HashMap<u64, IpcClientHandle>>>,
    next_client_id: Arc<std::sync::atomic::AtomicU64>,
}

struct IpcClientHandle {
    writer: BufWriter<tokio::net::unix::OwnedWriteHalf>,
    event_tx: mpsc::UnboundedSender<A11yEvent>,
}

#[async_trait::async_trait]
trait IpcHandler: Send + Sync {
    async fn handle(&self, msg: IpcMessage, ctx: &IpcContext) -> Result<Option<IpcMessage>>;
    fn methods(&self) -> Vec<String>;
}

struct IpcContext {
    client_id: u64,
    server: Arc<IpcServer>,
}

impl IpcServer {
    pub fn new(socket_path: PathBuf, event_bus: Arc<crate::events::EventBus>) -> Self {
        Self {
            socket_path,
            listener: None,
            handlers: Arc::new(RwLock::new(HashMap::new())),
            event_bus,
            clients: Arc::new(RwLock::new(HashMap::new())),
            next_client_id: Arc::new(std::sync::atomic::AtomicU64::new(1)),
        }
    }

    pub async fn start(&mut self) -> Result<()> {
        // Remove existing socket
        let _ = tokio::fs::remove_file(&self.socket_path).await;

        let listener = UnixListener::bind(&self.socket_path)?;
        info!("IPC server listening on {:?}", self.socket_path);
        self.listener = Some(listener);

        // Accept connections
        let listener = self.listener.as_mut().unwrap();
        let server = Arc::new(self.clone());

        tokio::spawn(async move {
            loop {
                match listener.accept().await {
                    Ok((stream, _)) => {
                        let server = server.clone();
                        tokio::spawn(async move {
                            if let Err(e) = server.handle_connection(stream).await {
                                error!("Connection error: {}", e);
                            }
                        });
                    }
                    Err(e) => {
                        error!("Accept error: {}", e);
                    }
                }
            }
        });

        // Subscribe to events and broadcast to clients
        let mut event_rx = self.event_bus.subscribe();
        let clients = self.clients.clone();

        tokio::spawn(async move {
            while let Ok(event) = event_rx.recv().await {
                let clients = clients.read().await;
                for (_, handle) in clients.iter() {
                    let msg = IpcMessage::Event(event.clone());
                    let data = serde_json::to_vec(&msg).unwrap();
                    let len = data.len() as u32;
                    let mut buf = Vec::with_capacity(4 + data.len());
                    buf.extend_from_slice(&len.to_le_bytes());
                    buf.extend_from_slice(&data);
                    let _ = handle.writer.write_all(&buf).await;
                    let _ = handle.writer.flush().await;
                }
            }
        });

        Ok(())
    }

    pub fn register_handler(&self, handler: Box<dyn IpcHandler>) {
        let methods = handler.methods();
        let mut handlers = self.handlers.blocking_write();
        for method in methods {
            handlers.insert(method, handler);
        }
    }

    async fn handle_connection(&self, stream: UnixStream) -> Result<()> {
        let client_id = self.next_client_id.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let (reader, writer) = stream.into_split();
        let mut reader = BufReader::new(reader);
        let writer = BufWriter::new(writer);

        let (event_tx, mut event_rx) = mpsc::unbounded_channel();

        // Register client
        {
            let mut clients = self.clients.write().await;
            clients.insert(client_id, IpcClientHandle { writer, event_tx });
        }

        // Handle incoming messages
        let server = Arc::new(self.clone());
        let handlers = self.handlers.clone();

        let read_task = tokio::spawn(async move {
            let mut buffer = Vec::new();
            loop {
                match reader.read_buf(&mut buffer).await {
                    Ok(0) => break,
                    Ok(_) => {
                        while let Some((msg, consumed)) = IpcClient::parse_message(&buffer) {
                            buffer.drain(0..consumed);

                            let handlers = handlers.read().await;
                            if let Some(handler) = handlers.get(&msg.method().unwrap_or_default()) {
                                let ctx = IpcContext {
                                    client_id,
                                    server: server.clone(),
                                };
                                if let Ok(Some(response)) = handler.handle(msg, &ctx).await {
                                    let _ = server.send_to_client(client_id, response).await;
                                }
                            } else {
                                // Try to find handler by method name in request
                                if let IpcMessage::Request { method, .. } = &msg {
                                    if let Some(handler) = handlers.get(method) {
                                        let ctx = IpcContext {
                                            client_id,
                                            server: server.clone(),
                                        };
                                        if let Ok(Some(response)) = handler.handle(msg, &ctx).await {
                                            let _ = server.send_to_client(client_id, response).await;
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Err(e) => {
                        error!("Read error: {}", e);
                        break;
                    }
                }
            }

            // Cleanup
            server.clients.write().await.remove(&client_id);
        });

        // Forward events to client
        let writer = server.clients.read().await.get(&client_id).map(|h| h.writer.clone());
        if let Some(mut writer) = writer {
            tokio::spawn(async move {
                while let Some(event) = event_rx.recv().await {
                    let msg = IpcMessage::Event(event);
                    let data = serde_json::to_vec(&msg).unwrap();
                    let len = data.len() as u32;
                    let mut buf = Vec::with_capacity(4 + data.len());
                    buf.extend_from_slice(&len.to_le_bytes());
                    buf.extend_from_slice(&data);
                    if writer.write_all(&buf).await.is_err() {
                        break;
                    }
                    if writer.flush().await.is_err() {
                        break;
                    }
                }
            });
        }

        read_task.await?;
        Ok(())
    }

    async fn send_to_client(&self, client_id: u64, msg: IpcMessage) -> Result<()> {
        let mut clients = self.clients.write().await;
        if let Some(handle) = clients.get_mut(&client_id) {
            let data = serde_json::to_vec(&msg)?;
            let len = data.len() as u32;
            let mut buf = Vec::with_capacity(4 + data.len());
            buf.extend_from_slice(&len.to_le_bytes());
            buf.extend_from_slice(&data);
            handle.writer.write_all(&buf).await?;
            handle.writer.flush().await?;
        }
        Ok(())
    }

    fn clone(&self) -> Self {
        Self {
            socket_path: self.socket_path.clone(),
            listener: None,
            handlers: self.handlers.clone(),
            event_bus: self.event_bus.clone(),
            clients: self.clients.clone(),
            next_client_id: self.next_client_id.clone(),
        }
    }
}

impl IpcMessage {
    fn method(&self) -> Option<String> {
        match self {
            IpcMessage::Request { method, .. } => Some(method.clone()),
            _ => None,
        }
    }
}

/// Macro for implementing IPC handlers
#[macro_export]
macro_rules! ipc_handler {
    ($name:ident, $($method:ident($($param:ident: $type:ty),*) -> $ret:ty),* $(,)?) => {
        struct $name;

        #[async_trait::async_trait]
        impl IpcHandler for $name {
            async fn handle(&self, msg: IpcMessage, ctx: &IpcContext) -> Result<Option<IpcMessage>> {
                match msg {
                    $(
                        IpcMessage::Request { id, method, params } if method == stringify!($method) => {
                            let req: $crate::ipc::${stringify!($method) Request} = serde_json::from_value(params)?;
                            let result = self.$method(ctx, $(req.$param),*).await?;
                            Ok(Some(IpcMessage::Response { id, result: serde_json::to_value(result)? }))
                        }
                    )*
                    _ => Ok(None),
                }
            }

            fn methods(&self) -> Vec<String> {
                vec![$(stringify!($method).to_string()),*]
            }
        }

        impl $name {
            $(
                async fn $method(&self, ctx: &IpcContext, $($param: $type),*) -> Result<$ret> {
                    // Implemented by user
                    unimplemented!()
                }
            )*
        }
    };
}