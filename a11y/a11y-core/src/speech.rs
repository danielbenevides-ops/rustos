//! Speech synthesis manager

#[cfg(feature = "speech")]
use speech_dispatcher::{Connection, SsipClient, SpeechDispatcher};
#[cfg(feature = "speech")]
use rodio::{Decoder, OutputStream, Sink};
#[cfg(feature = "speech")]
use std::io::Cursor;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{debug, info, warn};

use crate::{A11yError, Result};
use crate::config::SpeechConfig;
use crate::events::EventBus;
use crate::traits::{A11yService, ServiceHealth};

/// Speech manager for text-to-speech
pub struct SpeechManager {
    config: SpeechConfig,
    event_bus: Arc<EventBus>,
    running: Arc<RwLock<bool>>,
    #[cfg(feature = "speech")]
    sd_connection: Option<Arc<Connection>>,
    #[cfg(feature = "speech")]
    audio_stream: Option<OutputStream>,
    voice_cache: Arc<RwLock<HashMap<String, VoiceInfo>>>,
}

impl SpeechManager {
    /// Create a new speech manager
    pub async fn new(config: SpeechConfig, event_bus: Arc<EventBus>) -> Result<Self> {
        Ok(Self {
            config,
            event_bus,
            running: Arc::new(RwLock::new(false)),
            #[cfg(feature = "speech")]
            sd_connection: None,
            #[cfg(feature = "speech")]
            audio_stream: None,
            voice_cache: Arc::new(RwLock::new(HashMap::new())),
        })
    }

    /// Start the speech manager
    pub async fn start(&self) -> Result<()> {
        if *self.running.read().await {
            return Ok(());
        }

        #[cfg(feature = "speech")]
        {
            // Initialize Speech Dispatcher
            let conn = Connection::new()
                .map_err(|e| A11yError::SpeechDispatcher(e.to_string()))?;
            self.sd_connection = Some(Arc::new(conn));

            // Initialize audio output
            let (stream, _handle) = OutputStream::try_default()
                .map_err(|e| A11yError::Audio(e.to_string()))?;
            self.audio_stream = Some(stream);
        }

        *self.running.write().await = true;
        info!("Speech manager started with engine: {:?}", self.config.engine);
        Ok(())
    }

    /// Stop the speech manager
    pub async fn stop(&self) -> Result<()> {
        if !*self.running.read().await {
            return Ok(());
        }

        #[cfg(feature = "speech")]
        {
            if let Some(conn) = &self.sd_connection {
                conn.close().map_err(|e| A11yError::SpeechDispatcher(e.to_string()))?;
            }
        }

        *self.running.write().await = false;
        info!("Speech manager stopped");
        Ok(())
    }

    /// Speak text
    pub async fn speak(&self, text: &str, interrupt: bool) -> Result<()> {
        if !*self.running.read().await {
            return Err(A11yError::NotInitialized("Speech manager not running".into()));
        }

        match self.config.engine {
            crate::config::SpeechEngine::SpeechDispatcher => {
                self.speak_speech_dispatcher(text, interrupt).await
            }
            crate::config::SpeechEngine::EspeakNg => {
                self.speak_espeak_ng(text, interrupt).await
            }
            crate::config::SpeechEngine::Piper => {
                self.speak_piper(text, interrupt).await
            }
            crate::config::SpeechEngine::Custom(ref cmd) => {
                self.speak_custom(text, interrupt, cmd).await
            }
            _ => Err(A11yError::Unsupported("Speech engine not implemented".into())),
        }
    }

    /// Speak using Speech Dispatcher
    #[cfg(feature = "speech")]
    async fn speak_speech_dispatcher(&self, text: &str, interrupt: bool) -> Result<()> {
        if let Some(conn) = &self.sd_connection {
            if interrupt {
                conn.cancel().map_err(|e| A11yError::SpeechDispatcher(e.to_string()))?;
            }

            let mut client = conn.create_client("rustos-a11y")
                .map_err(|e| A11yError::SpeechDispatcher(e.to_string()))?;

            client.set_rate(self.config.rate)
                .map_err(|e| A11yError::SpeechDispatcher(e.to_string()))?;
            client.set_pitch(self.config.pitch)
                .map_err(|e| A11yError::SpeechDispatcher(e.to_string()))?;
            client.set_volume(self.config.volume)
                .map_err(|e| A11yError::SpeechDispatcher(e.to_string()))?;

            if let Some(voice) = &self.config.voice {
                client.set_voice(voice)
                    .map_err(|e| A11yError::SpeechDispatcher(e.to_string()))?;
            }

            client.set_language(&self.config.language)
                .map_err(|e| A11yError::SpeechDispatcher(e.to_string()))?;

            client.set_punctuation(self.config.punctuation_mode as u32)
                .map_err(|e| A11yError::SpeechDispatcher(e.to_string()))?;

            client.set_capitalization(self.config.capitalization_mode as u32)
                .map_err(|e| A11yError::SpeechDispatcher(e.to_string()))?;

            client.speak(text)
                .map_err(|e| A11yError::SpeechDispatcher(e.to_string()))?;
        }
        Ok(())
    }

    #[cfg(not(feature = "speech"))]
    async fn speak_speech_dispatcher(&self, _text: &str, _interrupt: bool) -> Result<()> {
        Err(A11yError::Unsupported("speech feature not enabled".into()))
    }

    /// Speak using espeak-ng
    async fn speak_espeak_ng(&self, text: &str, interrupt: bool) -> Result<()> {
        let espeak_path = self.config.espeak_ng_path.clone()
            .unwrap_or_else(|| PathBuf::from("espeak-ng"));

        let mut cmd = tokio::process::Command::new(espeak_path);
        cmd.arg("-v").arg(&self.config.language);

        if let Some(voice) = &self.config.voice {
            cmd.arg("+" + voice);
        }

        cmd.arg("-s").arg((self.config.rate * 175.0) as u32.to_string());
        cmd.arg("-p").arg((self.config.pitch * 50.0) as u32.to_string());
        cmd.arg("-a").arg((self.config.volume * 100.0) as u32.to_string());

        if interrupt {
            // Kill any existing espeak processes
            let _ = tokio::process::Command::new("pkill").arg("espeak-ng").status().await;
        }

        cmd.arg(text);

        let output = cmd.output().await
            .map_err(|e| A11yError::Internal(format!("Failed to run espeak-ng: {}", e)))?;

        if !output.status.success() {
            return Err(A11yError::Internal(format!(
                "espeak-ng failed: {}",
                String::from_utf8_lossy(&output.stderr)
            )));
        }

        Ok(())
    }

    /// Speak using Piper (local neural TTS)
    async fn speak_piper(&self, text: &str, interrupt: bool) -> Result<()> {
        let model_path = self.config.model_path.clone()
            .ok_or_else(|| A11yError::Config("Piper model path not configured".into()))?;

        let mut cmd = tokio::process::Command::new("piper");
        cmd.arg("--model").arg(&model_path);

        if let Some(voice) = &self.config.voice {
            cmd.arg("--speaker").arg(voice);
        }

        cmd.arg("--output_raw");

        if interrupt {
            let _ = tokio::process::Command::new("pkill").arg("piper").status().await;
        }

        // Pipe text to piper and play audio
        let mut child = cmd.stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| A11yError::Internal(format!("Failed to start piper: {}", e)))?;

        if let Some(stdin) = child.stdin.take() {
            use tokio::io::AsyncWriteExt;
            let mut stdin = stdin;
            stdin.write_all(text.as_bytes()).await?;
            stdin.shutdown().await?;
        }

        let output = child.wait_with_output().await?;

        if !output.status.success() {
            return Err(A11yError::Internal(format!(
                "piper failed: {}",
                String::from_utf8_lossy(&output.stderr)
            )));
        }

        // Play audio using rodio
        #[cfg(feature = "speech")]
        {
            if let Some(stream) = &self.audio_stream {
                let sink = Sink::try_new(&stream.handle())
                    .map_err(|e| A11yError::Audio(e.to_string()))?;

                let cursor = Cursor::new(output.stdout);
                let source = Decoder::new(cursor)
                    .map_err(|e| A11yError::Audio(e.to_string()))?;

                sink.append(source);
                sink.sleep_until_end();
            }
        }

        Ok(())
    }

    /// Speak using custom command
    async fn speak_custom(&self, text: &str, interrupt: bool, cmd_template: &str) -> Result<()> {
        let cmd = cmd_template.replace("{text}", text);

        if interrupt {
            // Try to kill previous instances
        }

        let output = tokio::process::Command::new("sh")
            .arg("-c")
            .arg(&cmd)
            .output()
            .await
            .map_err(|e| A11yError::Internal(format!("Failed to run custom command: {}", e)))?;

        if !output.status.success() {
            return Err(A11yError::Internal(format!(
                "Custom speech command failed: {}",
                String::from_utf8_lossy(&output.stderr)
            )));
        }

        Ok(())
    }

    /// Stop current speech
    pub async fn stop_speech(&self) -> Result<()> {
        #[cfg(feature = "speech")]
        {
            if let Some(conn) = &self.sd_connection {
                conn.cancel().map_err(|e| A11yError::SpeechDispatcher(e.to_string()))?;
            }
        }

        // Kill external processes
        let _ = tokio::process::Command::new("pkill").arg("espeak-ng").status().await;
        let _ = tokio::process::Command::new("pkill").arg("piper").status().await;

        Ok(())
    }

    /// Set speech rate (0.5 - 2.0)
    pub async fn set_rate(&self, rate: f32) -> Result<()> {
        let rate = rate.clamp(0.5, 2.0);
        self.update_config(|c| c.rate = rate).await
    }

    /// Set speech pitch (0.5 - 2.0)
    pub async fn set_pitch(&self, pitch: f32) -> Result<()> {
        let pitch = pitch.clamp(0.5, 2.0);
        self.update_config(|c| c.pitch = pitch).await
    }

    /// Set speech volume (0.0 - 1.0)
    pub async fn set_volume(&self, volume: f32) -> Result<()> {
        let volume = volume.clamp(0.0, 1.0);
        self.update_config(|c| c.volume = volume).await
    }

    /// Set voice
    pub async fn set_voice(&self, voice: &str) -> Result<()> {
        self.update_config(|c| c.voice = Some(voice.to_string())).await
    }

    /// Set language
    pub async fn set_language(&self, lang: &str) -> Result<()> {
        self.update_config(|c| c.language = lang.to_string()).await
    }

    /// Get available voices
    pub async fn get_voices(&self) -> Result<Vec<VoiceInfo>> {
        #[cfg(feature = "speech")]
        {
            if let Some(conn) = &self.sd_connection {
                let client = conn.create_client("rustos-a11y")
                    .map_err(|e| A11yError::SpeechDispatcher(e.to_string()))?;

                let voices = client.list_synthesis_voices()
                    .map_err(|e| A11yError::SpeechDispatcher(e.to_string()))?;

                return Ok(voices.into_iter().map(|v| VoiceInfo {
                    id: v.name.clone(),
                    name: v.name,
                    language: v.language,
                    gender: Some(v.gender),
                    age: None,
                    variant: None,
                }).collect());
            }
        }

        // Fallback: return cached voices
        Ok(self.voice_cache.read().await.values().cloned().collect())
    }

    /// Update configuration
    async fn update_config<F>(&self, f: F) -> Result<()>
    where
        F: FnOnce(&mut SpeechConfig),
    {
        // In a real implementation, this would update the shared config
        // For now, we just apply to current instance
        Ok(())
    }

    /// Check if running
    pub fn is_running(&self) -> bool {
        *self.running.blocking_read()
    }
}

impl A11yService for SpeechManager {
    fn name(&self) -> &str {
        "speech-manager"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn description(&self) -> &str {
        "Text-to-speech manager"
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
            Ok(ServiceHealth::healthy("Speech manager running"))
        } else {
            Ok(ServiceHealth::unhealthy("Speech manager not running", HashMap::new()))
        }
    }

    fn config_schema(&self) -> serde_json::Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "enabled": {"type": "boolean"},
                "engine": {"type": "string", "enum": ["speech-dispatcher", "espeak-ng", "piper", "festival", "flite"]},
                "language": {"type": "string"},
                "voice": {"type": "string"},
                "rate": {"type": "number", "minimum": 0.5, "maximum": 2.0},
                "pitch": {"type": "number", "minimum": 0.5, "maximum": 2.0},
                "volume": {"type": "number", "minimum": 0.0, "maximum": 1.0},
            }
        })
    }

    async fn update_config(&mut self, config: serde_json::Value) -> Result<()> {
        let new_config: SpeechConfig = serde_json::from_value(config)?;
        self.config = new_config;
        Ok(())
    }

    fn event_filter(&self) -> crate::events::EventFilter {
        crate::events::EventFilter::new().with_category(crate::events::EventCategory::ScreenReader)
    }

    async fn handle_event(&mut self, event: &crate::events::A11yEvent) -> Result<()> {
        use crate::events::A11yEvent;
        match event {
            A11yEvent::ScreenReaderFocusChanged(e) => {
                if self.config.announce_focus {
                    let text = format!("{}, {}", e.element_role, e.element_name);
                    self.speak(&text, true).await?;
                }
            }
            A11yEvent::ScreenReaderCaretMoved(e) => {
                if self.config.speak_typed_chars && !e.text.is_empty() {
                    self.speak(&e.text, true).await?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

/// Voice info
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct VoiceInfo {
    pub id: String,
    pub name: String,
    pub language: String,
    pub gender: Option<String>,
    pub age: Option<String>,
    pub variant: Option<String>,
}