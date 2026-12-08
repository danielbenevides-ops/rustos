//! Speech output for screen reader

use std::sync::Arc;
use tokio::sync::{RwLock, mpsc};
use a11y_core::Result;
use crate::types::{SpeechUtterance, SpeechPriority, ProcessedText};
use crate::traits::SpeechOutput;
use tracing::{debug, info, warn};

/// Speech output manager
pub struct SpeechOutputManager {
    queue: Arc<RwLock<Vec<SpeechUtterance>>>,
    current: Arc<RwLock<Option<SpeechUtterance>>>,
    running: Arc<RwLock<bool>>,
    tx: mpsc::UnboundedSender<SpeechUtterance>,
    rx: Arc<tokio::sync::Mutex<Option<mpsc::UnboundedReceiver<SpeechUtterance>>>>,
    rate: Arc<RwLock<f32>>,
    pitch: Arc<RwLock<f32>>,
    volume: Arc<RwLock<f32>>,
    voice: Arc<RwLock<Option<String>>>,
}

impl SpeechOutputManager {
    /// Create a new speech output manager
    pub fn new() -> Self {
        let (tx, rx) = mpsc::unbounded_channel();
        Self {
            queue: Arc::new(RwLock::new(Vec::new())),
            current: Arc::new(RwLock::new(None)),
            running: Arc::new(RwLock::new(false)),
            tx,
            rx: Arc::new(tokio::sync::Mutex::new(Some(rx))),
            rate: Arc::new(RwLock::new(1.0)),
            pitch: Arc::new(RwLock::new(1.0)),
            volume: Arc::new(RwLock::new(1.0)),
            voice: Arc::new(RwLock::new(None)),
        }
    }

    /// Start the speech processor
    pub async fn start_processor(&self) {
        *self.running.write().await = true;
        let mut rx = self.rx.lock().await.take();
        
        if let Some(mut rx) = rx {
            let queue = self.queue.clone();
            let current = self.current.clone();
            let running = self.running.clone();
            let rate = self.rate.clone();
            let pitch = self.pitch.clone();
            let volume = self.volume.clone();
            let voice = self.voice.clone();
            
            tokio::spawn(async move {
                while *running.read().await {
                    if let Some(utterance) = rx.recv().await {
                        // Add to queue
                        let mut q = queue.write().await;
                        q.push(utterance);
                        q.sort_by(|a, b| b.priority.cmp(&a.priority));
                        
                        // Process queue
                        Self::process_queue(&queue, &current, &rate, &pitch, &volume, &voice).await;
                    }
                }
            });
        }
        
        info!("Speech output processor started");
    }

    async fn process_queue(
        queue: &Arc<RwLock<Vec<SpeechUtterance>>>,
        current: &Arc<RwLock<Option<SpeechUtterance>>>,
        rate: &Arc<RwLock<f32>>,
        pitch: &Arc<RwLock<f32>>,
        volume: &Arc<RwLock<f32>>,
        voice: &Arc<RwLock<Option<String>>>,
    ) {
        let mut q = queue.write().await;
        if let Some(utterance) = q.first().cloned() {
            if utterance.interrupt {
                // Stop current if interrupting
                *current.write().await = None;
            }
            
            if current.read().await.is_none() {
                q.remove(0);
                *current.write().await = Some(utterance.clone());
                
                // Actually speak (would call backend here)
                let _rate = *rate.read().await;
                let _pitch = *pitch.read().await;
                let _volume = *volume.read().await;
                let _voice = voice.read().await.clone();
                
                debug!("Speaking: {} (priority: {:?})", utterance.text, utterance.priority);
                
                // Simulate speech duration
                let duration = std::time::Duration::from_millis(
                    (utterance.text.len() as u64 * 50).min(5000)
                );
                tokio::time::sleep(duration).await;
                
                *current.write().await = None;
                
                // Call callback if present
                if let Some(callback) = utterance.callback {
                    callback(Ok(()));
                }
            }
        }
    }
}

#[async_trait::async_trait]
impl SpeechOutput for SpeechOutputManager {
    async fn speak(&self, utterance: SpeechUtterance) -> Result<()> {
        self.tx.send(utterance).map_err(|e| {
            a11y_core::A11yError::Internal(format!("Failed to queue utterance: {}", e))
        })?;
        Ok(())
    }

    async fn stop(&self) -> Result<()> {
        self.queue.write().await.clear();
        *self.current.write().await = None;
        Ok(())
    }

    async fn pause(&self) -> Result<()> {
        // Implementation would pause current speech
        Ok(())
    }

    async fn resume(&self) -> Result<()> {
        // Implementation would resume paused speech
        Ok(())
    }

    async fn set_rate(&self, rate: f32) -> Result<()> {
        *self.rate.write().await = rate.clamp(0.5, 2.0);
        Ok(())
    }

    async fn set_pitch(&self, pitch: f32) -> Result<()> {
        *self.pitch.write().await = pitch.clamp(0.5, 2.0);
        Ok(())
    }

    async fn set_volume(&self, volume: f32) -> Result<()> {
        *self.volume.write().await = volume.clamp(0.0, 1.0);
        Ok(())
    }

    async fn set_voice(&self, voice: &str) -> Result<()> {
        *self.voice.write().await = Some(voice.to_string());
        Ok(())
    }

    async fn voices(&self) -> Result<Vec<String>> {
        // Would return available voices from backend
        Ok(vec!["default".to_string()])
    }

    async fn current_voice(&self) -> Result<Option<String>> {
        Ok(self.voice.read().await.clone())
    }

    async fn is_speaking(&self) -> bool {
        self.current.read().await.is_some()
    }
}

impl Default for SpeechOutputManager {
    fn default() -> Self {
        Self::new()
    }
}

/// Speech dispatcher client (when speech-dispatcher feature is enabled)
#[cfg(feature = "speech")]
pub mod speech_dispatcher {
    use super::*;
    use speech_dispatcher::{SpeechDispatcher, SsipClient};
    use std::collections::HashMap;

    /// Speech dispatcher client
    pub struct SpeechDispatcherClient {
        client: Option<SsipClient>,
        config: crate::config::SpeechConfig,
        voices: Arc<RwLock<HashMap<String, String>>>,
        current_voice: Arc<RwLock<Option<String>>>,
        rate: Arc<RwLock<f32>>,
        pitch: Arc<RwLock<f32>>,
        volume: Arc<RwLock<f32>>,
        text_analyzer: Arc<crate::text_analyzer::TextAnalyzerImpl>,
    }

    impl SpeechDispatcherClient {
        /// Create a new speech dispatcher client
        pub async fn new(
            config: crate::config::SpeechConfig,
            text_analyzer: Arc<crate::text_analyzer::TextAnalyzerImpl>,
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
            })
        }

        async fn connect(config: &crate::config::SpeechConfig) -> Result<SsipClient> {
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
                    vmap.insert(voice.name.clone(), voice.language);
                }
                
                // Set default voice
                if let Some(default) = &self.config.default_voice {
                    if vmap.contains_key(default) {
                        *self.current_voice.write().await = Some(default.clone());
                        client.set_synthesis_voice(default).await?;
                    }
                }
                
                info!("Speech dispatcher client started with {} voices", vmap.len());
            }
            Ok(())
        }

        /// Stop the client
        pub async fn stop(&self) -> Result<()> {
            if let Some(client) = &self.client {
                client.close().await?;
            }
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
                    ssml.push_str(&segment.text);
                } else {
                    ssml.push_str(&format!("<span {}>{}</span>", attrs.join(" "), segment.text));
                }
            }
            
            ssml.push_str("</speak>");
            Ok(ssml)
        }

        /// Set speech rate
        pub async fn set_rate(&self, rate: f32) -> Result<()> {
            *self.rate.write().await = rate.clamp(0.5, 2.0);
            if let Some(client) = &self.client {
                client.set_rate(rate).await?;
            }
            Ok(())
        }

        /// Set speech pitch
        pub async fn set_pitch(&self, pitch: f32) -> Result<()> {
            *self.pitch.write().await = pitch.clamp(0.5, 2.0);
            if let Some(client) = &self.client {
                client.set_pitch(pitch).await?;
            }
            Ok(())
        }

        /// Set speech volume
        pub async fn set_volume(&self, volume: f32) -> Result<()> {
            *self.volume.write().await = volume.clamp(0.0, 1.0);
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
    }
}