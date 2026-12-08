//! Event system for accessibility subsystem

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{broadcast, mpsc, RwLock};
use tracing::{debug, trace};
use uuid::Uuid;

use crate::{A11yError, Result};
use crate::types::*;

/// Event bus for accessibility events
pub struct EventBus {
    broadcast_tx: broadcast::Sender<A11yEvent>,
    direct_channels: Arc<RwLock<HashMap<String, mpsc::UnboundedSender<A11yEvent>>>>,
    subscription_count: Arc<RwLock<usize>>,
}

impl EventBus {
    /// Create a new event bus
    pub fn new() -> Self {
        let (broadcast_tx, _) = broadcast::channel(1024);
        Self {
            broadcast_tx,
            direct_channels: Arc::new(RwLock::new(HashMap::new())),
            subscription_count: Arc::new(RwLock::new(0)),
        }
    }

    /// Subscribe to all events via broadcast channel
    pub fn subscribe(&self) -> broadcast::Receiver<A11yEvent> {
        let mut count = self.subscription_count.blocking_write();
        *count += 1;
        self.broadcast_tx.subscribe()
    }

    /// Subscribe to specific event types via direct channel
    pub async fn subscribe_direct(&self, name: &str) -> mpsc::UnboundedReceiver<A11yEvent> {
        let (tx, rx) = mpsc::unbounded_channel();
        self.direct_channels.write().await.insert(name.to_string(), tx);
        rx
    }

    /// Unsubscribe from direct channel
    pub async fn unsubscribe_direct(&self, name: &str) {
        self.direct_channels.write().await.remove(name);
    }

    /// Emit an event to all subscribers
    pub fn emit(&self, event: A11yEvent) {
        trace!("Emitting event: {:?}", event);
        let _ = self.broadcast_tx.send(event.clone());

        // Also send to direct channels
        let channels = self.direct_channels.blocking_read();
        for (_, tx) in channels.iter() {
            let _ = tx.send(event.clone());
        }
    }

    /// Emit an event asynchronously
    pub async fn emit_async(&self, event: A11yEvent) {
        trace!("Emitting event async: {:?}", event);
        let _ = self.broadcast_tx.send(event.clone());

        let channels = self.direct_channels.read().await;
        for (_, tx) in channels.iter() {
            let _ = tx.send(event.clone());
        }
    }

    /// Get subscription count
    pub async fn subscription_count(&self) -> usize {
        *self.subscription_count.read().await
    }
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new()
    }
}

/// Main accessibility event types
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub enum A11yEvent {
    // Screen reader events
    ScreenReaderStarted,
    ScreenReaderStopped,
    ScreenReaderFocusChanged(FocusEvent),
    ScreenReaderCaretMoved(CaretEvent),
    ScreenReaderProgressChanged(ProgressEvent),
    ScreenReaderSayAllStarted,
    ScreenReaderSayAllStopped,
    ScreenReaderSettingsChanged(ScreenReaderSettings),

    // Magnifier events
    MagnifierStarted,
    MagnifierStopped,
    MagnifierZoomChanged(f32),
    MagnifierPositionChanged(Position),
    MagnifierModeChanged(MagnifierMode),
    MagnifierFollowModeChanged(FollowMode),
    MagnifierSettingsChanged(MagnifierSettings),

    // On-screen keyboard events
    KeyboardShown,
    KeyboardHidden,
    KeyboardKeyPressed(KeyEvent),
    KeyboardLayoutChanged(String),
    KeyboardThemeChanged(KeyboardTheme),
    KeyboardSettingsChanged(OnscreenKeyboardSettings),

    // High contrast events
    HighContrastEnabled(bool),
    HighContrastThemeChanged(HighContrastTheme),
    HighContrastColorsChanged(CustomColorConfig),
    HighContrastSettingsChanged(HighContrastSettings),

    // Cursor events
    CursorThemeChanged(String),
    CursorSizeChanged(u32),
    CursorLargeToggled(bool),
    CursorColorsChanged(CursorColors),
    CursorSettingsChanged(CursorSettings),

    // Sticky keys events
    StickyKeysToggled(bool),
    StickyKeysModifierLocked(String, bool),
    SlowKeysToggled(bool),
    BounceKeysToggled(bool),
    MouseKeysToggled(bool),
    ToggleKeysToggled(bool),
    StickyKeysSettingsChanged(StickyKeysSettings),

    // Voice control events
    VoiceControlStarted,
    VoiceControlStopped,
    VoiceCommandRecognized(VoiceCommandEvent),
    VoiceDictationStarted,
    VoiceDictationStopped,
    VoiceDictationText(String),
    VoiceWakeWordDetected,
    VoiceSettingsChanged(VoiceControlSettings),

    // Braille events
    BrailleConnected(String),
    BrailleDisconnected(String),
    BrailleTextUpdated(String),
    BrailleCursorMoved(u32),
    BrailleSettingsChanged(BrailleSettings),

    // Sign language events
    SignLanguageStarted,
    SignLanguageStopped,
    SignLanguageTranslation(String),
    SignLanguageAvatarChanged(AvatarConfig),
    SignLanguageSettingsChanged(SignLanguageSettings),

    // Testing events
    TestSuiteStarted(String),
    TestSuiteCompleted(TestResult),
    TestCaseStarted(String),
    TestCaseCompleted(TestCaseResult),
    AccessibilityViolation(Violation),

    // WCAG events
    WcagCheckStarted,
    WcagCheckCompleted(WcagReport),
    WcagGuidelineStatusChanged(String, WcagStatus),

    // System events
    ConfigChanged(A11yConfigSnapshot),
    ServiceRegistered(String),
    ServiceUnregistered(String),
    ServiceError(String, String),
    SessionStarted,
    SessionEnded,
    ShutdownRequested,

    // Niri/Wayland events
    WorkspaceChanged(WorkspaceEvent),
    WindowFocused(WindowEvent),
    WindowOpened(WindowEvent),
    WindowClosed(WindowEvent),
    OutputChanged(OutputEvent),
    InputMethodChanged(InputMethodEvent),
}

impl A11yEvent {
    /// Get event category
    pub fn category(&self) -> EventCategory {
        match self {
            Self::ScreenReaderStarted
            | Self::ScreenReaderStopped
            | Self::ScreenReaderFocusChanged(_)
            | Self::ScreenReaderCaretMoved(_)
            | Self::ScreenReaderProgressChanged(_)
            | Self::ScreenReaderSayAllStarted
            | Self::ScreenReaderSayAllStopped
            | Self::ScreenReaderSettingsChanged(_) => EventCategory::ScreenReader,

            Self::MagnifierStarted
            | Self::MagnifierStopped
            | Self::MagnifierZoomChanged(_)
            | Self::MagnifierPositionChanged(_)
            | Self::MagnifierModeChanged(_)
            | Self::MagnifierFollowModeChanged(_)
            | Self::MagnifierSettingsChanged(_) => EventCategory::Magnifier,

            Self::KeyboardShown
            | Self::KeyboardHidden
            | Self::KeyboardKeyPressed(_)
            | Self::KeyboardLayoutChanged(_)
            | Self::KeyboardThemeChanged(_)
            | Self::KeyboardSettingsChanged(_) => EventCategory::OnscreenKeyboard,

            Self::HighContrastEnabled(_)
            | Self::HighContrastThemeChanged(_)
            | Self::HighContrastColorsChanged(_)
            | Self::HighContrastSettingsChanged(_) => EventCategory::HighContrast,

            Self::CursorThemeChanged(_)
            | Self::CursorSizeChanged(_)
            | Self::CursorLargeToggled(_)
            | Self::CursorColorsChanged(_)
            | Self::CursorSettingsChanged(_) => EventCategory::Cursor,

            Self::StickyKeysToggled(_)
            | Self::StickyKeysModifierLocked(_, _)
            | Self::SlowKeysToggled(_)
            | Self::BounceKeysToggled(_)
            | Self::MouseKeysToggled(_)
            | Self::ToggleKeysToggled(_)
            | Self::StickyKeysSettingsChanged(_) => EventCategory::StickyKeys,

            Self::VoiceControlStarted
            | Self::VoiceControlStopped
            | Self::VoiceCommandRecognized(_)
            | Self::VoiceDictationStarted
            | Self::VoiceDictationStopped
            | Self::VoiceDictationText(_)
            | Self::VoiceWakeWordDetected
            | Self::VoiceSettingsChanged(_) => EventCategory::VoiceControl,

            Self::BrailleConnected(_)
            | Self::BrailleDisconnected(_)
            | Self::BrailleTextUpdated(_)
            | Self::BrailleCursorMoved(_)
            | Self::BrailleSettingsChanged(_) => EventCategory::Braille,

            Self::SignLanguageStarted
            | Self::SignLanguageStopped
            | Self::SignLanguageTranslation(_)
            | Self::SignLanguageAvatarChanged(_)
            | Self::SignLanguageSettingsChanged(_) => EventCategory::SignLanguage,

            Self::TestSuiteStarted(_)
            | Self::TestSuiteCompleted(_)
            | Self::TestCaseStarted(_)
            | Self::TestCaseCompleted(_)
            | Self::AccessibilityViolation(_) => EventCategory::Testing,

            Self::WcagCheckStarted
            | Self::WcagCheckCompleted(_)
            | Self::WcagGuidelineStatusChanged(_, _) => EventCategory::Wcag,

            Self::ConfigChanged(_)
            | Self::ServiceRegistered(_)
            | Self::ServiceUnregistered(_)
            | Self::ServiceError(_, _)
            | Self::SessionStarted
            | Self::SessionEnded
            | Self::ShutdownRequested => EventCategory::System,

            Self::WorkspaceChanged(_)
            | Self::WindowFocused(_)
            | Self::WindowOpened(_)
            | Self::WindowClosed(_)
            | Self::OutputChanged(_)
            | Self::InputMethodChanged(_) => EventCategory::Wayland,
        }
    }

    /// Get event priority
    pub fn priority(&self) -> EventPriority {
        match self {
            Self::ShutdownRequested
            | Self::ServiceError(_, _)
            | Self::AccessibilityViolation(_) => EventPriority::Critical,

            Self::ScreenReaderFocusChanged(_)
            | Self::ScreenReaderCaretMoved(_)
            | Self::VoiceCommandRecognized(_)
            | Self::VoiceDictationText(_)
            | Self::VoiceWakeWordDetected
            | Self::WindowFocused(_)
            | Self::WindowOpened(_)
            | Self::WindowClosed(_) => EventPriority::High,

            Self::ScreenReaderStarted
            | Self::ScreenReaderStopped
            | Self::MagnifierStarted
            | Self::MagnifierStopped
            | Self::KeyboardShown
            | Self::KeyboardHidden
            | Self::VoiceControlStarted
            | Self::VoiceControlStopped
            | Self::SignLanguageStarted
            | Self::SignLanguageStopped
            | Self::BrailleConnected(_)
            | Self::BrailleDisconnected(_)
            | Self::ServiceRegistered(_)
            | Self::ServiceUnregistered(_)
            | Self::SessionStarted
            | Self::SessionEnded => EventPriority::Normal,

            _ => EventPriority::Low,
        }
    }
}

/// Event categories for filtering
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum EventCategory {
    ScreenReader,
    Magnifier,
    OnscreenKeyboard,
    HighContrast,
    Cursor,
    StickyKeys,
    VoiceControl,
    Braille,
    SignLanguage,
    Testing,
    Wcag,
    System,
    Wayland,
}

/// Event priority levels
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum EventPriority {
    Low,
    Normal,
    High,
    Critical,
}

/// Focus event data
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct FocusEvent {
    pub element_id: String,
    pub element_role: String,
    pub element_name: String,
    pub element_description: Option<String>,
    pub window_title: String,
    pub app_name: String,
    pub timestamp: u64,
}

/// Caret event data
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CaretEvent {
    pub offset: u32,
    pub text: String,
    pub line: u32,
    pub column: u32,
    pub timestamp: u64,
}

/// Progress event data
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ProgressEvent {
    pub value: f32,
    pub max_value: f32,
    pub label: Option<String>,
    pub timestamp: u64,
}

/// Screen reader settings snapshot
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ScreenReaderSettings {
    pub verbosity: VerbosityLevel,
    pub speak_typed_chars: bool,
    pub speak_typed_words: bool,
    pub braille_output: bool,
    pub cursor_tracking: CursorTrackingMode,
}

/// Magnifier mode
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub enum MagnifierMode {
    Fullscreen,
    Lens,
    Docked,
    FollowMouse,
}

/// Follow mode
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub enum FollowMode {
    Mouse,
    Focus,
    Caret,
    None,
}

/// Magnifier settings snapshot
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct MagnifierSettings {
    pub zoom: f32,
    pub mode: MagnifierMode,
    pub follow_mode: FollowMode,
    pub smoothing: bool,
}

/// Position
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Position {
    pub x: i32,
    pub y: i32,
}

/// Key event
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct KeyEvent {
    pub key: String,
    pub modifiers: Vec<String>,
    pub is_press: bool,
    pub repeat: bool,
    pub timestamp: u64,
}

/// Keyboard theme
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct KeyboardTheme {
    pub name: String,
    pub colors: HashMap<String, String>,
}

/// On-screen keyboard settings
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct OnscreenKeyboardSettings {
    pub layout: String,
    pub theme: String,
    pub size: KeyboardSize,
    pub position: KeyboardPosition,
}

/// High contrast settings
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct HighContrastSettings {
    pub enabled: bool,
    pub theme: HighContrastTheme,
    pub custom_colors: CustomColorConfig,
}

/// Cursor settings
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CursorSettings {
    pub theme: String,
    pub size: u32,
    pub large: bool,
    pub colors: CursorColors,
}

/// Sticky keys settings
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct StickyKeysSettings {
    pub sticky_keys: bool,
    pub slow_keys: bool,
    pub bounce_keys: bool,
    pub mouse_keys: bool,
    pub toggle_keys: bool,
}

/// Voice command event
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct VoiceCommandEvent {
    pub command: String,
    pub confidence: f32,
    pub action: VoiceAction,
    pub timestamp: u64,
}

/// Voice action (simplified for events)
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub enum VoiceAction {
    ExecuteCommand(String),
    KeyPress(String),
    MouseAction(String),
    Dictation,
    SystemControl(String),
    Custom(String),
}

/// Voice control settings
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct VoiceControlSettings {
    pub engine: String,
    pub language: String,
    pub wake_word: Option<String>,
    pub continuous: bool,
}

/// Braille settings
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct BrailleSettings {
    pub table: String,
    pub grade: BrailleGrade,
    pub cells: u32,
    pub show_cursor: bool,
}

/// Sign language settings
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SignLanguageSettings {
    pub engine: String,
    pub language: String,
    pub avatar: AvatarConfig,
}

/// Test result
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct TestResult {
    pub suite_name: String,
    pub passed: u32,
    pub failed: u32,
    pub skipped: u32,
    pub duration_ms: u64,
    pub timestamp: u64,
}

/// Test case result
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct TestCaseResult {
    pub test_name: String,
    pub suite_name: String,
    pub passed: bool,
    pub duration_ms: u64,
    pub error: Option<String>,
    pub timestamp: u64,
}

/// Accessibility violation
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Violation {
    pub id: String,
    pub guideline: String,
    pub level: WcagLevel,
    pub element: String,
    pub description: String,
    pub severity: ViolationSeverity,
    pub timestamp: u64,
}

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub enum ViolationSeverity {
    Low,
    Medium,
    High,
    Critical,
}

/// WCAG report
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct WcagReport {
    pub level: WcagLevel,
    pub total_guidelines: u32,
    pub passed: u32,
    pub failed: u32,
    pub not_applicable: u32,
    pub not_tested: u32,
    pub violations: Vec<Violation>,
    pub timestamp: u64,
}

/// Configuration snapshot
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct A11yConfigSnapshot {
    pub version: String,
    pub timestamp: u64,
    pub changed_keys: Vec<String>,
}

/// Workspace event
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct WorkspaceEvent {
    pub workspace_id: u32,
    pub workspace_name: String,
    pub action: WorkspaceAction,
    pub timestamp: u64,
}

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub enum WorkspaceAction {
    Created,
    Destroyed,
    Focused,
    Renamed,
    Moved,
}

/// Window event
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct WindowEvent {
    pub window_id: u64,
    pub app_id: String,
    pub title: String,
    pub role: String,
    pub states: Vec<String>,
    pub timestamp: u64,
}

/// Output event
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct OutputEvent {
    pub output_name: String,
    pub action: OutputAction,
    pub width: u32,
    pub height: u32,
    pub scale: f32,
    pub timestamp: u64,
}

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub enum OutputAction {
    Connected,
    Disconnected,
    ModeChanged,
    ScaleChanged,
    TransformChanged,
}

/// Input method event
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct InputMethodEvent {
    pub method: String,
    pub action: InputMethodAction,
    pub timestamp: u64,
}

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub enum InputMethodAction {
    Activated,
    Deactivated,
    Changed,
    PreeditChanged,
    CommitString,
}

/// Event filter for subscriptions
#[derive(Debug, Clone, Default)]
pub struct EventFilter {
    pub categories: Vec<EventCategory>,
    pub min_priority: Option<EventPriority>,
    pub event_ids: Vec<String>,
}

impl EventFilter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_category(mut self, category: EventCategory) -> Self {
        self.categories.push(category);
        self
    }

    pub fn with_categories(mut self, categories: Vec<EventCategory>) -> Self {
        self.categories = categories;
        self
    }

    pub fn with_min_priority(mut self, priority: EventPriority) -> Self {
        self.min_priority = Some(priority);
        self
    }

    pub fn matches(&self, event: &A11yEvent) -> bool {
        if !self.categories.is_empty() && !self.categories.contains(&event.category()) {
            return false;
        }

        if let Some(min_priority) = self.min_priority {
            if event.priority() < min_priority {
                return false;
            }
        }

        true
    }
}

/// Event handler trait
#[async_trait::async_trait]
pub trait EventHandler: Send + Sync {
    async fn handle(&self, event: &A11yEvent) -> Result<()>;
    fn filter(&self) -> EventFilter {
        EventFilter::new()
    }
    fn name(&self) -> &str;
}

/// Event dispatcher for routing events to handlers
pub struct EventDispatcher {
    handlers: Arc<RwLock<Vec<Arc<dyn EventHandler>>>>,
    event_bus: Arc<EventBus>,
}

impl EventDispatcher {
    pub fn new(event_bus: Arc<EventBus>) -> Self {
        Self {
            handlers: Arc::new(RwLock::new(Vec::new())),
            event_bus,
        }
    }

    pub async fn register_handler(&self, handler: Arc<dyn EventHandler>) {
        self.handlers.write().await.push(handler);
    }

    pub async fn unregister_handler(&self, name: &str) {
        self.handlers.write().await.retain(|h| h.name() != name);
    }

    pub async fn start(&self) -> Result<()> {
        let mut rx = self.event_bus.subscribe();
        let handlers = self.handlers.clone();

        tokio::spawn(async move {
            while let Ok(event) = rx.recv().await {
                let handlers = handlers.read().await;
                for handler in handlers.iter() {
                    if handler.filter().matches(&event) {
                        if let Err(e) = handler.handle(&event).await {
                            tracing::error!("Handler {} error: {}", handler.name(), e);
                        }
                    }
                }
            }
        });

        Ok(())
    }
}