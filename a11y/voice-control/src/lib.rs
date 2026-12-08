//! Voice Control Service for RustOS
//!
//! Provides voice control using Talon, Simon, Vosk, or Whisper

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{debug, info, warn};

use a11y_core::{A11yError, Result};
use a11y_core::config::{VoiceControlConfig, VoiceControlEngine, VoiceCommand, VoiceAction, DictationConfig, VoiceAudioConfig};
use a11y_core::events::{EventBus, A11yEvent};
use a11y_core::registry::SharedServiceRegistry;
use a11y_core::traits::{A11yService, VoiceControl, ServiceHealth};
use a11y_core::utils::run_command;

/// Voice control service implementation
pub struct VoiceControlService {
    config: VoiceControlConfig,
    registry: Arc<SharedServiceRegistry>,
    event_bus: Arc<EventBus>,
    running: Arc<RwLock<bool>>,
    listening: Arc<RwLock<bool>>,
    dictation_active: Arc<RwLock<bool>>,
    commands: Arc<RwLock<HashMap<String, VoiceCommand>>>,
}

impl VoiceControlService {
    /// Create a new voice control service
    pub async fn new(
        config: serde_json::Value,
        registry: Arc<SharedServiceRegistry>,
        event_bus: Arc<EventBus>,
    ) -> Result<Self> {
        let vc_config: VoiceControlConfig = serde_json::from_value(config)?;

        let mut commands = HashMap::new();
        for (name, cmd) in &vc_config.commands {
            commands.insert(name.clone(), cmd.clone());
        }

        Ok(Self {
            config: vc_config,
            registry,
            event_bus,
            running: Arc::new(RwLock::new(false)),
            listening: Arc::new(RwLock::new(false)),
            dictation_active: Arc::new(RwLock::new(false)),
            commands: Arc::new(RwLock::new(commands)),
        })
    }

    /// Start the voice control service
    pub async fn start(&self) -> Result<()> {
        if *self.running.read().await {
            return Ok(());
        }

        // Start voice engine
        match self.config.engine {
            VoiceControlEngine::Talon => self.start_talon().await?,
            VoiceControlEngine::Simon => self.start_simon().await?,
            VoiceControlEngine::Vosk => self.start_vosk().await?,
            VoiceControlEngine::Whisper => self.start_whisper().await?,
            VoiceControlEngine::Custom(_) => {},
        }

        *self.running.write().await = true;
        self.event_bus.emit_async(A11yEvent::VoiceControlStarted).await;
        info!("Voice control service started");
        Ok(())
    }

    /// Stop the voice control service
    pub async fn stop(&self) -> Result<()> {
        if !*self.running.read().await {
            return Ok(());
        }

        self.stop_listening().await?;

        match self.config.engine {
            VoiceControlEngine::Talon => self.stop_talon().await?,
            VoiceControlEngine::Simon => self.stop_simon().await?,
            VoiceControlEngine::Vosk => self.stop_vosk().await?,
            VoiceControlEngine::Whisper => self.stop_whisper().await?,
            VoiceControlEngine::Custom(_) => {},
        }

        *self.running.write().await = false;
        *self.listening.write().await = false;
        self.event_bus.emit_async(A11yEvent::VoiceControlStopped).await;
        info!("Voice control service stopped");
        Ok(())
    }

    /// Start Talon
    async fn start_talon(&self) -> Result<()> {
        tokio::process::Command::new("talon")
            .spawn()
            .map_err(|e| A11yError::Internal(format!("Failed to start Talon: {}", e)))?;
        Ok(())
    }

    /// Stop Talon
    async fn stop_talon(&self) -> Result<()> {
        tokio::process::Command::new("pkill")
            .arg("talon")
            .status()
            .await
            .map_err(|e| A11yError::Internal(format!("Failed to stop Talon: {}", e)))?;
        Ok(())
    }

    /// Start Simon
    async fn start_simon(&self) -> Result<()> {
        tokio::process::Command::new("simon")
            .spawn()
            .map_err(|e| A11yError::Internal(format!("Failed to start Simon: {}", e)))?;
        Ok(())
    }

    /// Stop Simon
    async fn stop_simon(&self) -> Result<()> {
        tokio::process::Command::new("pkill")
            .arg("simon")
            .status()
            .await
            .map_err(|e| A11yError::Internal(format!("Failed to stop Simon: {}", e)))?;
        Ok(())
    }

    /// Start Vosk
    async fn start_vosk(&self) -> Result<()> {
        // Vosk would run as a server
        Ok(())
    }

    /// Stop Vosk
    async fn stop_vosk(&self) -> Result<()> {
        Ok(())
    }

    /// Start Whisper
    async fn start_whisper(&self) -> Result<()> {
        // Whisper would run as a server
        Ok(())
    }

    /// Stop Whisper
    async fn stop_whisper(&self) -> Result<()> {
        Ok(())
    }

    /// Process voice command
    async fn process_command(&self, command: &str) -> Result<()> {
        let commands = self.commands.read().await;
        for (name, cmd) in commands.iter() {
            if !cmd.enabled {
                continue;
            }

            if command.to_lowercase().contains(&cmd.phrase.to_lowercase()) {
                self.execute_action(&cmd.action).await?;
                self.event_bus.emit_async(A11yEvent::VoiceCommandRecognized(a11y_core::events::VoiceCommandEvent {
                    command: name.clone(),
                    confidence: 0.9,
                    action: a11y_core::events::VoiceAction::Custom(cmd.phrase.clone()),
                    timestamp: a11y_core::utils::timestamp_ms(),
                })).await;
                return Ok(());
            }
        }
        Ok(())
    }

    /// Execute voice action
    async fn execute_action(&self, action: &VoiceAction) -> Result<()> {
        match action {
            VoiceAction::ExecuteCommand(cmd) => {
                run_command("sh", &["-c", cmd]).ok();
            }
            VoiceAction::KeyPress(key) => {
                // Send key press via Wayland
            }
            VoiceAction::KeySequence(keys) => {
                for key in keys {
                    // Send key press
                }
            }
            VoiceAction::MouseMove(x, y) => {
                // Move mouse
            }
            VoiceAction::MouseClick(button) => {
                // Click mouse
            }
            VoiceAction::MouseDrag(x, y) => {
                // Drag mouse
            }
            VoiceAction::Scroll(x, y) => {
                // Scroll
            }
            VoiceAction::SwitchWindow(name) => {
                // Switch window
            }
            VoiceAction::LaunchApp(app) => {
                run_command("sh", &["-c", app]).ok();
            }
            VoiceAction::DictateText => {
                self.start_dictation().await?;
            }
            VoiceAction::ControlVolume(level) => {
                run_command("pactl", &["set-sink-volume", "@DEFAULT_SINK@", &format!("{}%", (level * 100.0) as u32)]).ok();
            }
            VoiceAction::ControlBrightness(level) => {
                // Control brightness
            }
            VoiceAction::ToggleA11y(feature) => {
                // Toggle accessibility feature
            }
            VoiceAction::Custom(cmd) => {
                run_command("sh", &["-c", cmd]).ok();
            }
        }
        Ok(())
    }

    /// Check if running
    pub fn is_running(&self) -> bool {
        *self.running.blocking_read()
    }
}

impl A11yService for VoiceControlService {
    fn name(&self) -> &str {
        "voice-control"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn description(&self) -> &str {
        "Voice control (Talon, Simon, Vosk, Whisper)"
    }

    async fn initialize(&mut self) -> Result<()> {
        Ok(())
    }

    async fn start(&mut self) -> Result<()> {
        self.start().await
    }

    async fn stop(&mut self) -> Result<()> {
        self.stop().await
    }

    fn is_running(&self) -> bool {
        self.is_running()
    }

    async fn health_check(&self) -> Result<ServiceHealth> {
        if self.is_running() {
            Ok(ServiceHealth::healthy("Voice control service running"))
        } else {
            Ok(ServiceHealth::unhealthy("Voice control service not running", HashMap::new()))
        }
    }

    fn config_schema(&self) -> serde_json::Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "enabled": {"type": "boolean"},
                "engine": {"type": "string", "enum": ["talon", "simon", "vosk", "whisper"]},
                "language": {"type": "string"},
                "wake_word": {"type": "string"},
                "continuous_listening": {"type": "boolean"},
                "push_to_talk_key": {"type": "string"},
                "commands": {"type": "object"},
                "dictation": {"type": "object"},
                "audio": {"type": "object"},
            }
        })
    }

    async fn update_config(&mut self, config: serde_json::Value) -> Result<()> {
        let new_config: VoiceControlConfig = serde_json::from_value(config)?;
        self.config = new_config;
        Ok(())
    }

    fn event_filter(&self) -> a11y_core::events::EventFilter {
        a11y_core::events::EventFilter::new()
            .with_category(a11y_core::events::EventCategory::VoiceControl)
    }

    async fn handle_event(&mut self, _event: &A11yEvent) -> Result<()> {
        Ok(())
    }
}

impl VoiceControl for VoiceControlService {
    async fn start_listening(&self) -> Result<()> {
        *self.listening.write().await = true;
        info!("Voice control listening started");
        Ok(())
    }

    async fn stop_listening(&self) -> Result<()> {
        *self.listening.write().await = false;
        info!("Voice control listening stopped");
        Ok(())
    }

    async fn toggle_listening(&self) -> Result<()> {
        let listening = *self.listening.read().await;
        if listening {
            self.stop_listening().await
        } else {
            self.start_listening().await
        }
    }

    async fn is_listening(&self) -> Result<bool> {
        Ok(*self.listening.read().await)
    }

    async fn add_command(&self, command: VoiceCommand) -> Result<()> {
        self.commands.write().await.insert(command.name.clone(), command);
        Ok(())
    }

    async fn remove_command(&self, name: &str) -> Result<()> {
        self.commands.write().await.remove(name);
        Ok(())
    }

    async fn get_commands(&self) -> Result<Vec<VoiceCommand>> {
        Ok(self.commands.read().await.values().cloned().collect())
    }

    async fn start_dictation(&self) -> Result<()> {
        *self.dictation_active.write().await = true;
        self.event_bus.emit_async(A11yEvent::VoiceDictationStarted).await;
        Ok(())
    }

    async fn stop_dictation(&self) -> Result<()> {
        *self.dictation_active.write().await = false;
        self.event_bus.emit_async(A11yEvent::VoiceDictationStopped).await;
        Ok(())
    }

    async fn set_wake_word(&self, wake_word: Option<&str>) -> Result<()> {
        self.config.wake_word = wake_word.map(|s| s.to_string());
        Ok(())
    }

    async fn set_language(&self, lang: &str) -> Result<()> {
        self.config.language = lang.to_string();
        Ok(())
    }
}