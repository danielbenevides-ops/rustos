//! Screen Reader Service for RustOS
//!
//! Provides screen reader functionality using Orca and Speech Dispatcher

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{debug, info, warn};

use a11y_core::{A11yError, Result};
use a11y_core::config::ScreenReaderConfig;
use a11y_core::events::{EventBus, A11yEvent};
use a11y_core::registry::SharedServiceRegistry;
use a11y_core::traits::{A11yService, ScreenReader, ServiceHealth, VerbosityLevel};
use a11y_core::types::{AccessibleInfo, Role, State};

/// Screen reader service implementation
pub struct ScreenReaderService {
    config: ScreenReaderConfig,
    registry: Arc<SharedServiceRegistry>,
    event_bus: Arc<EventBus>,
    running: Arc<RwLock<bool>>,
    speech_manager: Option<Arc<a11y_core::speech::SpeechManager>>,
    atspi_bridge: Option<Arc<a11y_core::atspi_bridge::AtspiBridge>>,
    focus_cache: Arc<RwLock<HashMap<String, AccessibleInfo>>>,
    verbosity: Arc<RwLock<VerbosityLevel>>,
    say_all_active: Arc<RwLock<bool>>,
}

impl ScreenReaderService {
    /// Create a new screen reader service
    pub async fn new(
        config: serde_json::Value,
        registry: Arc<SharedServiceRegistry>,
        event_bus: Arc<EventBus>,
    ) -> Result<Self> {
        let screen_reader_config: ScreenReaderConfig = serde_json::from_value(config)?;

        // Get speech manager from registry
        let speech_manager = registry.get("speech-manager").await;

        // Get AT-SPI bridge from registry
        #[cfg(feature = "atspi")]
        let atspi_bridge = registry.get("atspi-bridge").await;
        #[cfg(not(feature = "atspi"))]
        let atspi_bridge = None;

        Ok(Self {
            config: screen_reader_config,
            registry,
            event_bus,
            running: Arc::new(RwLock::new(false)),
            speech_manager,
            atspi_bridge,
            focus_cache: Arc::new(RwLock::new(HashMap::new())),
            verbosity: Arc::new(RwLock::new(screen_reader_config.verbosity)),
            say_all_active: Arc::new(RwLock::new(false)),
        })
    }

    /// Start the screen reader
    pub async fn start(&self) -> Result<()> {
        if *self.running.read().await {
            return Ok(());
        }

        // Start Orca if enabled
        if self.config.engine == a11y_core::config::ScreenReaderEngine::Orca {
            self.start_orca().await?;
        }

        // Start speech dispatcher
        if let Some(speech) = &self.speech_manager {
            speech.start().await?;
        }

        *self.running.write().await = true;
        self.event_bus.emit_async(A11yEvent::ScreenReaderStarted).await;
        info!("Screen reader started");
        Ok(())
    }

    /// Stop the screen reader
    pub async fn stop(&self) -> Result<()> {
        if !*self.running.read().await {
            return Ok(());
        }

        // Stop Orca
        self.stop_orca().await?;

        // Stop speech
        if let Some(speech) = &self.speech_manager {
            speech.stop_speech().await?;
        }

        *self.running.write().await = false;
        self.event_bus.emit_async(A11yEvent::ScreenReaderStopped).await;
        info!("Screen reader stopped");
        Ok(())
    }

    /// Start Orca process
    async fn start_orca(&self) -> Result<()> {
        tokio::process::Command::new("orca")
            .arg("--replace")
            .spawn()
            .map_err(|e| A11yError::Internal(format!("Failed to start Orca: {}", e)))?;

        // Wait for Orca to initialize
        tokio::time::sleep(tokio::time::Duration::from_millis(500)).await;
        Ok(())
    }

    /// Stop Orca process
    async fn stop_orca(&self) -> Result<()> {
        tokio::process::Command::new("pkill")
            .arg("orca")
            .status()
            .await
            .map_err(|e| A11yError::Internal(format!("Failed to stop Orca: {}", e)))?;
        Ok(())
    }

    /// Get current focus
    async fn get_focus_internal(&self) -> Result<Option<AccessibleInfo>> {
        if let Some(bridge) = &self.atspi_bridge {
            // Get focused application
            let apps = bridge.get_applications().await?;
            for app in apps {
                if let Ok(root) = bridge.get_application_root(&app.id).await {
                    // Find focused element
                    if let Some(focused) = self.find_focused(&root).await? {
                        return Ok(Some(focused));
                    }
                }
            }
        }
        Ok(None)
    }

    /// Find focused element recursively
    async fn find_focused(&self, info: &AccessibleInfo) -> Result<Option<AccessibleInfo>> {
        if info.states.contains(&State::Focused) {
            return Ok(Some(info.clone()));
        }

        for child_id in &info.children {
            if let Some(bridge) = &self.atspi_bridge {
                if let Ok(child) = bridge.get_accessible(child_id).await {
                    if let Some(found) = self.find_focused(&child).await? {
                        return Ok(Some(found));
                    }
                }
            }
        }

        Ok(None)
    }

    /// Announce focus change
    async fn announce_focus(&self, info: &AccessibleInfo) -> Result<()> {
        let verbosity = *self.verbosity.read().await;

        let mut announcement = String::new();

        match verbosity {
            VerbosityLevel::Minimal => {
                announcement = info.name.clone().unwrap_or_default();
            }
            VerbosityLevel::Low => {
                announcement = format!("{} {}", info.role, info.name.unwrap_or_default());
            }
            VerbosityLevel::Medium => {
                announcement = format!(
                    "{}, {}",
                    info.role,
                    info.name.unwrap_or_default()
                );
                if let Some(desc) = &info.description {
                    if !desc.is_empty() {
                        announcement.push_str(&format!(", {}", desc));
                    }
                }
            }
            VerbosityLevel::High => {
                announcement = format!(
                    "{}, {}, states: {}",
                    info.role,
                    info.name.unwrap_or_default(),
                    info.states.iter().map(|s| s.to_string()).collect::<Vec<_>>().join(", ")
                );
                if let Some(desc) = &info.description {
                    announcement.push_str(&format!(", {}", desc));
                }
            }
            VerbosityLevel::Verbose => {
                announcement = format!(
                    "{} {}, description: {:?}, bounds: {:?}, relations: {:?}",
                    info.role,
                    info.name.unwrap_or_default(),
                    info.description,
                    info.bounds,
                    info.relations
                );
            }
        }

        if let Some(speech) = &self.speech_manager {
            speech.speak(&announcement, true).await?;
        }

        Ok(())
    }

    /// Check if running
    pub fn is_running(&self) -> bool {
        *self.running.blocking_read()
    }
}

impl A11yService for ScreenReaderService {
    fn name(&self) -> &str {
        "screen-reader"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn description(&self) -> &str {
        "Screen reader (Orca, Speech Dispatcher)"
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
            Ok(ServiceHealth::healthy("Screen reader running"))
        } else {
            Ok(ServiceHealth::unhealthy("Screen reader not running", HashMap::new()))
        }
    }

    fn config_schema(&self) -> serde_json::Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "enabled": {"type": "boolean"},
                "engine": {"type": "string", "enum": ["orca", "speech-dispatcher"]},
                "auto_start": {"type": "boolean"},
                "announce_focus": {"type": "boolean"},
                "announce_caret": {"type": "boolean"},
                "verbosity": {"type": "string", "enum": ["minimal", "low", "medium", "high", "verbose"]},
                "speak_typed_chars": {"type": "boolean"},
                "speak_typed_words": {"type": "boolean"},
                "braille_output": {"type": "boolean"},
            }
        })
    }

    async fn update_config(&mut self, config: serde_json::Value) -> Result<()> {
        let new_config: ScreenReaderConfig = serde_json::from_value(config)?;
        self.config = new_config;
        *self.verbosity.write().await = self.config.verbosity;
        Ok(())
    }

    fn event_filter(&self) -> a11y_core::events::EventFilter {
        a11y_core::events::EventFilter::new()
            .with_category(a11y_core::events::EventCategory::ScreenReader)
            .with_category(a11y_core::events::EventCategory::Wayland)
    }

    async fn handle_event(&mut self, event: &A11yEvent) -> Result<()> {
        match event {
            A11yEvent::WorkspaceChanged(e) => {
                if self.config.announce_focus {
                    // Announce workspace change
                    if let Some(speech) = &self.speech_manager {
                        speech.speak(&format!("Workspace {}", e.workspace_name), true).await?;
                    }
                }
            }
            A11yEvent::WindowFocused(e) => {
                if self.config.announce_focus {
                    let text = format!("{} {}", e.role, e.title);
                    if let Some(speech) = &self.speech_manager {
                        speech.speak(&text, true).await?;
                    }
                }
            }
            A11yEvent::ScreenReaderFocusChanged(e) => {
                if let Some(info) = self.focus_cache.read().await.get(&e.element_id) {
                    self.announce_focus(info).await?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

impl ScreenReader for ScreenReaderService {
    async fn speak(&self, text: &str, interrupt: bool) -> Result<()> {
        if let Some(speech) = &self.speech_manager {
            speech.speak(text, interrupt).await
        } else {
            Err(A11yError::NotInitialized("Speech manager not available".into()))
        }
    }

    async fn stop_speech(&self) -> Result<()> {
        if let Some(speech) = &self.speech_manager {
            speech.stop_speech().await
        } else {
            Ok(())
        }
    }

    async fn set_rate(&self, rate: f32) -> Result<()> {
        if let Some(speech) = &self.speech_manager {
            speech.set_rate(rate).await
        } else {
            Err(A11yError::NotInitialized("Speech manager not available".into()))
        }
    }

    async fn set_pitch(&self, pitch: f32) -> Result<()> {
        if let Some(speech) = &self.speech_manager {
            speech.set_pitch(pitch).await
        } else {
            Err(A11yError::NotInitialized("Speech manager not available".into()))
        }
    }

    async fn set_volume(&self, volume: f32) -> Result<()> {
        if let Some(speech) = &self.speech_manager {
            speech.set_volume(volume).await
        } else {
            Err(A11yError::NotInitialized("Speech manager not available".into()))
        }
    }

    async fn set_voice(&self, voice: &str) -> Result<()> {
        if let Some(speech) = &self.speech_manager {
            speech.set_voice(voice).await
        } else {
            Err(A11yError::NotInitialized("Speech manager not available".into()))
        }
    }

    async fn set_language(&self, lang: &str) -> Result<()> {
        if let Some(speech) = &self.speech_manager {
            speech.set_language(lang).await
        } else {
            Err(A11yError::NotInitialized("Speech manager not available".into()))
        }
    }

    async fn get_voices(&self) -> Result<Vec<a11y_core::speech::VoiceInfo>> {
        if let Some(speech) = &self.speech_manager {
            speech.get_voices().await
        } else {
            Ok(Vec::new())
        }
    }

    async fn announce_focus(&self, event: &a11y_core::events::FocusEvent) -> Result<()> {
        if let Some(bridge) = &self.atspi_bridge {
            if let Ok(info) = bridge.get_accessible(&event.element_id).await {
                self.announce_focus(&info).await?;
            }
        }
        Ok(())
    }

    async fn announce_caret(&self, event: &a11y_core::events::CaretEvent) -> Result<()> {
        if self.config.speak_typed_chars && !event.text.is_empty() {
            self.speak(&event.text, true).await?;
        } else if self.config.speak_typed_words {
            // Speak word at caret
        }
        Ok(())
    }

    async fn say_all(&self, root_id: &str) -> Result<()> {
        *self.say_all_active.write().await = true;
        self.event_bus.emit_async(A11yEvent::ScreenReaderSayAllStarted).await;

        if let Some(bridge) = &self.atspi_bridge {
            if let Ok(root) = bridge.get_accessible(root_id).await {
                self.say_all_recursive(&root).await?;
            }
        }

        *self.say_all_active.write().await = false;
        self.event_bus.emit_async(A11yEvent::ScreenReaderSayAllStopped).await;
        Ok(())
    }

    async fn stop_say_all(&self) -> Result<()> {
        *self.say_all_active.write().await = false;
        self.stop_speech().await?;
        self.event_bus.emit_async(A11yEvent::ScreenReaderSayAllStopped).await;
        Ok(())
    }

    async fn set_braille_output(&self, enabled: bool) -> Result<()> {
        // Would integrate with braille service
        Ok(())
    }

    async fn set_verbosity(&self, verbosity: VerbosityLevel) -> Result<()> {
        *self.verbosity.write().await = verbosity;
        self.config.verbosity = verbosity;
        Ok(())
    }

    async fn get_focus(&self) -> Result<Option<AccessibleInfo>> {
        self.get_focus_internal().await
    }
}

impl ScreenReaderService {
    async fn say_all_recursive(&self, info: &AccessibleInfo) -> Result<()> {
        if !*self.say_all_active.read().await {
            return Ok(());
        }

        if info.role.is_widget() || info.role == Role::Heading || info.role == Role::Paragraph {
            self.announce_focus(info).await?;
            // Small delay between announcements
            tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
        }

        for child_id in &info.children {
            if let Some(bridge) = &self.atspi_bridge {
                if let Ok(child) = bridge.get_accessible(child_id).await {
                    self.say_all_recursive(&child).await?;
                }
            }
        }

        Ok(())
    }
}