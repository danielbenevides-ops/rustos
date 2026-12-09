//! RustOS Voice Control
//!
//! Talon/Simon compatible voice control for Wayland/niri compositor.

pub mod config;
pub mod audio_capture;
pub mod speech_recognition;
pub mod command_processor;
pub mod talon_compat;
pub mod simon_compat;
pub mod traits;
pub mod types;
pub mod wayland_integration;

#[cfg(feature = "whisper")]
pub mod whisper_engine;

#[cfg(feature = "vosk")]
pub mod vosk_engine;

pub use config::VoiceControlConfig;
pub use traits::{VoiceControl, VoiceControlEvent};
pub use types::*;

use std::sync::Arc;
use tokio::sync::RwLock;
use a11y_core::{A11yContext, Result};
use tracing::{info, error};

/// Main voice control service
pub struct VoiceControlService {
    config: Arc<RwLock<VoiceControlConfig>>,
    context: Option<Arc<A11yContext>>,
    audio_capture: Arc<audio_capture::AudioCapture>,
    speech_recognition: Arc<speech_recognition::SpeechRecognition>,
    command_processor: Arc<command_processor::CommandProcessor>,
    #[cfg(feature = "wayland")]
    wayland: Option<Arc<wayland_integration::WaylandVoiceControl>>,
    #[cfg(feature = "talon")]
    talon: Option<Arc<talon_compat::TalonCompat>>,
    #[cfg(feature = "simon")]
    simon: Option<Arc<simon_compat::SimonCompat>>,
    running: Arc<RwLock<bool>>,
}

impl VoiceControlService {
    /// Create a new voice control service
    pub async fn new(config: VoiceControlConfig, context: Option<Arc<A11yContext>>) -> Result<Self> {
        let config = Arc::new(RwLock::new(config));
        let audio_capture = Arc::new(audio_capture::AudioCapture::new());
        let speech_recognition = Arc::new(speech_recognition::SpeechRecognition::new());
        let command_processor = Arc::new(command_processor::CommandProcessor::new());

        Ok(Self {
            config,
            context,
            audio_capture,
            speech_recognition,
            command_processor,
            #[cfg(feature = "wayland")]
            wayland: None,
            #[cfg(feature = "talon")]
            talon: None,
            #[cfg(feature = "simon")]
            simon: None,
            running: Arc::new(RwLock::new(false)),
        })
    }

    /// Initialize all components
    pub async fn initialize(&mut self) -> Result<()> {
        let cfg = self.config.read().await.clone();

        // Initialize audio capture
        self.audio_capture.initialize(&cfg.audio).await?;

        // Initialize speech recognition
        self.speech_recognition.initialize(&cfg.recognition).await?;

        // Initialize command processor
        self.command_processor.initialize(&cfg.commands).await?;

        #[cfg(feature = "wayland")]
        if cfg.wayland.enabled {
            if let Some(ctx) = &self.context {
                if let Some(wayland_mgr) = ctx.wayland() {
                    let wayland = wayland_integration::WaylandVoiceControl::new(
                        cfg.wayland.clone(),
                        wayland_mgr,
                        self.command_processor.clone(),
                    ).await?;
                    self.wayland = Some(Arc::new(wayland));
                    info!("Wayland voice control initialized");
                }
            }
        }

        #[cfg(feature = "talon")]
        if cfg.talon.enabled {
            let talon = talon_compat::TalonCompat::new(
                cfg.talon.clone(),
                self.command_processor.clone(),
            ).await?;
            self.talon = Some(Arc::new(talon));
            info!("Talon compatibility initialized");
        }

        #[cfg(feature = "simon")]
        if cfg.simon.enabled {
            let simon = simon_compat::SimonCompat::new(
                cfg.simon.clone(),
                self.command_processor.clone(),
            ).await?;
            self.simon = Some(Arc::new(simon));
            info!("Simon compatibility initialized");
        }

        Ok(())
    }

    /// Start the voice control service
    pub async fn start(&self) -> Result<()> {
        *self.running.write().await = true;

        self.audio_capture.start().await?;
        self.speech_recognition.start().await?;
        self.command_processor.start().await?;

        #[cfg(feature = "wayland")]
        if let Some(wayland) = &self.wayland {
            wayland.start().await?;
        }

        #[cfg(feature = "talon")]
        if let Some(talon) = &self.talon {
            talon.start().await?;
        }

        #[cfg(feature = "simon")]
        if let Some(simon) = &self.simon {
            simon.start().await?;
        }

        info!("Voice control service started");
        Ok(())
    }

    /// Stop the voice control service
    pub async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;

        #[cfg(feature = "simon")]
        if let Some(simon) = &self.simon {
            simon.stop().await?;
        }

        #[cfg(feature = "talon")]
        if let Some(talon) = &self.talon {
            talon.stop().await?;
        }

        #[cfg(feature = "wayland")]
        if let Some(wayland) = &self.wayland {
            wayland.stop().await?;
        }

        self.command_processor.stop().await?;
        self.speech_recognition.stop().await?;
        self.audio_capture.stop().await?;

        info!("Voice control service stopped");
        Ok(())
    }

    /// Check if running
    pub async fn is_running(&self) -> bool {
        *self.running.read().await
    }

    /// Get audio capture
    pub fn audio_capture(&self) -> Arc<audio_capture::AudioCapture> {
        self.audio_capture.clone()
    }

    /// Get speech recognition
    pub fn speech_recognition(&self) -> Arc<speech_recognition::SpeechRecognition> {
        self.speech_recognition.clone()
    }

    /// Get command processor
    pub fn command_processor(&self) -> Arc<command_processor::CommandProcessor> {
        self.command_processor.clone()
    }
}

impl Drop for VoiceControlService {
    fn drop(&mut self) {
        // Note: stop() must be called explicitly
    }
}