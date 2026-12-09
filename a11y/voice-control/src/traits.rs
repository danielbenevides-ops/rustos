//! Voice control traits

use async_trait::async_trait;
use a11y_core::Result;
use crate::types::{VoiceControlEvent, VoiceControlStatus, VoiceControlKeybinding, KeyCombination, RecognitionResult, AudioFrame, VoiceCommand, CommandAction};

/// Voice control trait
#[async_trait]
pub trait VoiceControl: Send + Sync {
    /// Start the voice control
    async fn start(&self) -> Result<()>;

    /// Stop the voice control
    async fn stop(&self) -> Result<()>;

    /// Check if running
    async fn is_running(&self) -> bool;

    /// Get status
    async fn status(&self) -> VoiceControlStatus;

    /// Start listening
    async fn start_listening(&self) -> Result<()>;

    /// Stop listening
    async fn stop_listening(&self) -> Result<()>;

    /// Check if listening
    async fn is_listening(&self) -> bool;

    /// Set engine
    async fn set_engine(&self, engine: &str) -> Result<()>;

    /// Get current engine
    async fn current_engine(&self) -> String;

    /// Get available engines
    async fn available_engines(&self) -> Vec<String>;

    /// Set language
    async fn set_language(&self, language: &str) -> Result<()>;

    /// Get current language
    async fn current_language(&self) -> String;

    /// Add command
    async fn add_command(&self, command: VoiceCommand) -> Result<()>;

    /// Remove command
    async fn remove_command(&self, id: &str) -> Result<()>;

    /// Get commands
    async fn commands(&self) -> Vec<VoiceCommand>;

    /// Register event listener
    async fn on_event(&self, listener: Box<dyn Fn(VoiceControlEvent) + Send + Sync>);

    /// Trigger keybinding action
    async fn trigger_action(&self, action_id: &str) -> Result<()>;
}

/// Audio capture trait
#[async_trait]
pub trait AudioCapture: Send + Sync {
    /// Initialize
    async fn initialize(&self, config: &crate::config::AudioConfig) -> Result<()>;

    /// Start capture
    async fn start(&self) -> Result<()>;

    /// Stop capture
    async fn stop(&self) -> Result<()>;

    /// Check if running
    async fn is_running(&self) -> bool;

    /// Get audio frame
    async fn next_frame(&self) -> Result<AudioFrame>;

    /// Set voice activation threshold
    async fn set_vad_threshold(&self, threshold: f32) -> Result<()>;

    /// Get audio level
    async fn audio_level(&self) -> f32;

    /// Register frame callback
    async fn on_frame(&self, callback: Box<dyn Fn(AudioFrame) + Send + Sync>);
}

/// Speech recognition trait
#[async_trait]
pub trait SpeechRecognition: Send + Sync {
    /// Initialize
    async fn initialize(&self, config: &crate::config::RecognitionConfig) -> Result<()>;

    /// Start recognition
    async fn start(&self) -> Result<()>;

    /// Stop recognition
    async fn stop(&self) -> Result<()>;

    /// Check if running
    async fn is_running(&self) -> bool;

    /// Process audio frame
    async fn process(&self, frame: AudioFrame) -> Result<Option<RecognitionResult>>;

    /// Set confidence threshold
    async fn set_confidence_threshold(&self, threshold: f32) -> Result<()>;

    /// Add vocabulary
    async fn add_vocabulary(&self, words: Vec<String>) -> Result<()>;

    /// Register result callback
    async fn on_result(&self, callback: Box<dyn Fn(RecognitionResult) + Send + Sync>);
}

/// Command processor trait
#[async_trait]
pub trait CommandProcessor: Send + Sync {
    /// Initialize
    async fn initialize(&self, config: &crate::config::CommandsConfig) -> Result<()>;

    /// Start processing
    async fn start(&self) -> Result<()>;

    /// Stop processing
    async fn stop(&self) -> Result<()>;

    /// Check if running
    async fn is_running(&self) -> bool;

    /// Process recognized text
    async fn process_text(&self, text: &str) -> Result<Option<CommandAction>>;

    /// Add command
    async fn add_command(&self, command: VoiceCommand) -> Result<()>;

    /// Remove command
    async fn remove_command(&self, id: &str) -> Result<()>;

    /// Get commands
    async fn commands(&self) -> Vec<VoiceCommand>;

    /// Execute action
    async fn execute_action(&self, action: CommandAction) -> Result<bool>;
}