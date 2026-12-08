//! Speech dispatcher integration

#[cfg(feature = "speech")]
use speech_dispatcher::{SsipClient, SynthesisVoice};
#[cfg(feature = "speech")]
use futures::StreamExt;
use std::sync::Arc;
use tokio::sync::RwLock;
use std::collections::HashMap;
use a11y_core::Result;
use crate::config::SpeechConfig;
use crate::text_analyzer::TextAnalyzerImpl;
use crate::types::ProcessedText;
use tracing::{debug, info, warn};

/// Speech dispatcher client
pub struct SpeechDispatcherClient {
    client: Option<SsipClient>,
    config: SpeechConfig,
    voices: Arc<RwLock<HashMap<String, SynthesisVoice>>>,
    current_voice: Arc<RwLock<Option<String>>>,
    rate: Arc<RwLock<f32>>,
    pitch: Arc<RwLock<f32>>,
    volume: Arc<RwLock<f32>>,
    text_analyzer: Arc<TextAnalyzerImpl>,
    connected: Arc<RwLock<bool>>,
}

impl SpeechDispatcherClient {
    /// Create a new speech dispatcher client
    pub async fn new(
        config: SpeechConfig,
        text_analyzer: Arc<TextAnalyzerImpl>,
    ) -> Result<Self> {
        let client = if config.enabled {
            Some(Self::connect(&config).await?)
        } else {
            None
        };

        Ok(Self {
            client,
            config,
            voices: Arc::new(RwLock::new(HashMap::new())),
            current_voice: Arc::new(RwLock::new(None)),
            rate: Arc::new(RwLock::new(1.0)),
            pitch: Arc::new(RwLock::new(1.0)),
            volume: Arc::new(RwLock::new(1.0)),
            text_analyzer,
            connected: Arc::new(RwLock::new(false)),
        })
    }

    async fn connect(config: &SpeechConfig) -> Result<SsipClient> {
        let client = SsipClient::connect(&config.host, config.port).await?;
        Ok(client)
    }

    /// Start the client
    pub async fn start(&self) -> Result<()> {
        if let Some(client) = &self.client {
            // List available voices
            let voices = client.list_synthesis_voices().await?;
            let mut vmap = self.voices.write().await;
            for voice in voices {
                vmap.insert(voice.name.clone(), voice);
            }
            
            // Set default voice
            if let Some(default) = &self.config.default_voice {
                if vmap.contains_key(default) {
                    *self.current_voice.write().await = Some(default.clone());
                    client.set_synthesis_voice(default).await?;
                }
            }
            
            *self.connected.write().await = true;
            info!("Speech dispatcher client started with {} voices", vmap.len());
        }
        Ok(())
    }

    /// Stop the client
    pub async fn stop(&self) -> Result<()> {
        if let Some(client) = &self.client {
            client.close().await?;
        }
        *self.connected.write().await = false;
        Ok(())
    }

    /// Speak text
    pub async fn speak(&self, text: &str, interrupt: bool) -> Result<()> {
        if let Some(client) = &self.client {
            if interrupt {
                client.cancel().await?;
            }
            
            let processed = self.text_analyzer.analyze(text, self.config.language.as_deref()).await?;
            let ssml = self.to_ssml(&processed)?;
            
            client.speak(&ssml).await?;
        }
        Ok(())
    }

    /// Convert processed text to SSML
    fn to_ssml(&self, processed: &ProcessedText) -> Result<String> {
        let mut ssml = String::from("<speak>");
        
        for segment in &processed.segments {
            let mut attrs = Vec::new();
            
            for attr in &segment.attributes {
                match attr {
                    crate::types::TextAttribute::Bold => attrs.push("font-weight=\"bold\""),
                    crate::types::TextAttribute::Italic => attrs.push("font-style=\"italic\""),
                    crate::types::TextAttribute::FontSize(size) => attrs.push(format!("font-size=\"{}pt\"", size)),
                    crate::types::TextAttribute::FontFamily(family) => attrs.push(format!("font-family=\"{}\"", family)),
                    _ => {}
                }
            }
            
            if attrs.is_empty() {
                ssml.push_str(&Self::escape_xml(&segment.text));
            } else {
                ssml.push_str(&format!("<span {}>{}</span>", attrs.join(" "), Self::escape_xml(&segment.text)));
            }
        }
        
        ssml.push_str("</speak>");
        Ok(ssml)
    }

    fn escape_xml(text: &str) -> String {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\'', "&apos;")
    }

    /// Set speech rate
    pub async fn set_rate(&self, rate: f32) -> Result<()> {
        let rate = rate.clamp(0.5, 2.0);
        *self.rate.write().await = rate;
        if let Some(client) = &self.client {
            client.set_rate(rate).await?;
        }
        Ok(())
    }

    /// Set speech pitch
    pub async fn set_pitch(&self, pitch: f32) -> Result<()> {
        let pitch = pitch.clamp(0.5, 2.0);
        *self.pitch.write().await = pitch;
        if let Some(client) = &self.client {
            client.set_pitch(pitch).await?;
        }
        Ok(())
    }

    /// Set speech volume
    pub async fn set_volume(&self, volume: f32) -> Result<()> {
        let volume = volume.clamp(0.0, 1.0);
        *self.volume.write().await = volume;
        if let Some(client) = &self.client {
            client.set_volume(volume).await?;
        }
        Ok(())
    }

    /// Set voice
    pub async fn set_voice(&self, voice: &str) -> Result<()> {
        if let Some(client) = &self.client {
            client.set_synthesis_voice(voice).await?;
            *self.current_voice.write().await = Some(voice.to_string());
        }
        Ok(())
    }

    /// Get available voices
    pub async fn voices(&self) -> Result<Vec<String>> {
        Ok(self.voices.read().await.keys().cloned().collect())
    }

    /// Get current voice
    pub async fn current_voice(&self) -> Result<Option<String>> {
        Ok(self.current_voice.read().await.clone())
    }

    /// Check if connected
    pub async fn is_connected(&self) -> bool {
        *self.connected.read().await
    }

    /// Get current rate
    pub async fn rate(&self) -> f32 {
        *self.rate.read().await
    }

    /// Get current pitch
    pub async fn pitch(&self) -> f32 {
        *self.pitch.read().await
    }

    /// Get current volume
    pub async fn volume(&self) -> f32 {
        *self.volume.read().await
    }
}

/// Stub for when speech-dispatcher is not enabled
#[cfg(not(feature = "speech"))]
pub struct SpeechDispatcherClient;

#[cfg(not(feature = "speech"))]
impl SpeechDispatcherClient {
    pub async fn new(
        _config: SpeechConfig,
        _text_analyzer: Arc<TextAnalyzerImpl>,
    ) -> Result<Self> {
        Err(a11y_core::A11yError::FeatureDisabled("speech".to_string()))
    }

    pub async fn start(&self) -> Result<()> { Ok(()) }
    pub async fn stop(&self) -> Result<()> { Ok(()) }
    pub async fn speak(&self, _text: &str, _interrupt: bool) -> Result<()> { Ok(()) }
    pub async fn set_rate(&self, _rate: f32) -> Result<()> { Ok(()) }
    pub async fn set_pitch(&self, _pitch: f32) -> Result<()> { Ok(()) }
    pub async fn set_volume(&self, _volume: f32) -> Result<()> { Ok(()) }
    pub async fn set_voice(&self, _voice: &str) -> Result<()> { Ok(()) }
    pub async fn voices(&self) -> Result<Vec<String>> { Ok(vec![]) }
    pub async fn current_voice(&self) -> Result<Option<String>> { Ok(None) }
    pub async fn is_connected(&self) -> bool { false }
    pub async fn rate(&self) -> f32 { 1.0 }
    pub async fn pitch(&self) -> f32 { 1.0 }
    pub async fn volume(&self) -> f32 { 1.0 }
}