//! Screen reader traits

use async_trait::async_trait;
use a11y_core::Result;
use crate::types::{FocusEvent, CursorEvent, SpeechUtterance, SpeechPriority, KeybindingAction, KeyCombination, ScreenReaderStatus};

/// Screen reader event
#[derive(Debug, Clone)]
pub enum ScreenReaderEvent {
    /// Focus changed
    FocusChanged(FocusEvent),
    /// Cursor moved
    CursorMoved(CursorEvent),
    /// Speech started
    SpeechStarted(String),
    /// Speech finished
    SpeechFinished(String),
    /// Speech interrupted
    SpeechInterrupted(String),
    /// Keybinding triggered
    KeybindingTriggered(String),
    /// Status changed
    StatusChanged(ScreenReaderStatus),
    /// Error occurred
    Error(String),
}

/// Screen reader trait
#[async_trait]
pub trait ScreenReader: Send + Sync {
    /// Start the screen reader
    async fn start(&self) -> Result<()>;

    /// Stop the screen reader
    async fn stop(&self) -> Result<()>;

    /// Check if running
    async fn is_running(&self) -> bool;

    /// Speak text
    async fn speak(&self, utterance: SpeechUtterance) -> Result<()>;

    /// Stop current speech
    async fn stop_speech(&self) -> Result<()>;

    /// Get current status
    async fn status(&self) -> ScreenReaderStatus;

    /// Register event listener
    async fn on_event(&self, listener: Box<dyn Fn(ScreenReaderEvent) + Send + Sync>);

    /// Trigger keybinding action
    async fn trigger_action(&self, action_id: &str) -> Result<()>;
}

/// Speech output trait
#[async_trait]
pub trait SpeechOutput: Send + Sync {
    /// Speak an utterance
    async fn speak(&self, utterance: SpeechUtterance) -> Result<()>;

    /// Stop current speech
    async fn stop(&self) -> Result<()>;

    /// Pause speech
    async fn pause(&self) -> Result<()>;

    /// Resume speech
    async fn resume(&self) -> Result<()>;

    /// Set speech rate
    async fn set_rate(&self, rate: f32) -> Result<()>;

    /// Set speech pitch
    async fn set_pitch(&self, pitch: f32) -> Result<()>;

    /// Set speech volume
    async fn set_volume(&self, volume: f32) -> Result<()>;

    /// Set voice
    async fn set_voice(&self, voice: &str) -> Result<()>;

    /// Get available voices
    async fn voices(&self) -> Result<Vec<String>>;

    /// Get current voice
    async fn current_voice(&self) -> Result<Option<String>>;

    /// Check if speaking
    async fn is_speaking(&self) -> bool;
}

/// Focus tracker trait
#[async_trait]
pub trait FocusTracker: Send + Sync {
    /// Start tracking
    async fn start(&self) -> Result<()>;

    /// Stop tracking
    async fn stop(&self) -> Result<()>;

    /// Get current focus
    async fn current_focus(&self) -> Option<FocusEvent>;

    /// Subscribe to focus changes
    async fn subscribe(&self, callback: Box<dyn Fn(FocusEvent) + Send + Sync>);
}

/// Cursor tracker trait
#[async_trait]
pub trait CursorTracker: Send + Sync {
    /// Start tracking
    async fn start(&self) -> Result<()>;

    /// Stop tracking
    async fn stop(&self) -> Result<()>;

    /// Get current cursor position
    async fn current_position(&self) -> Option<CursorEvent>;

    /// Subscribe to cursor changes
    async fn subscribe(&self, callback: Box<dyn Fn(CursorEvent) + Send + Sync>);
}

/// Keybinding manager trait
#[async_trait]
pub trait KeybindingManager: Send + Sync {
    /// Initialize keybindings
    async fn initialize(&self, config: &crate::config::KeybindingConfig) -> Result<()>;

    /// Start listening
    async fn start(&self) -> Result<()>;

    /// Stop listening
    async fn stop(&self) -> Result<()>;

    /// Register keybinding
    async fn register(&self, action: KeybindingAction) -> Result<()>;

    /// Unregister keybinding
    async fn unregister(&self, action_id: &str) -> Result<()>;

    /// Get all keybindings
    async fn keybindings(&self) -> Vec<KeybindingAction>;

    /// Handle key press
    async fn handle_key(&self, combination: KeyCombination) -> Result<bool>;
}

/// Text analyzer trait
#[async_trait]
pub trait TextAnalyzer: Send + Sync {
    /// Analyze and process text for speech
    async fn analyze(&self, text: &str, language: Option<&str>) -> Result<crate::types::ProcessedText>;

    /// Normalize text
    async fn normalize(&self, text: &str) -> Result<String>;

    /// Expand abbreviations
    async fn expand_abbreviations(&self, text: &str, language: Option<&str>) -> Result<String>;

    /// Process numbers
    async fn process_numbers(&self, text: &str, language: Option<&str>) -> Result<String>;
}