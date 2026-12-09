//! Audio capture for voice control

use std::sync::Arc;
use tokio::sync::{RwLock, mpsc};
use a11y_core::Result;
use crate::types::AudioFrame;
use crate::config::AudioConfig;
use crate::traits::AudioCapture;
use cpal::{Device, Stream, StreamConfig, SampleFormat, SampleRate};
use rodio::{OutputStream, Sink};
use tracing::{debug, info, warn};

/// Audio capture implementation
pub struct AudioCaptureImpl {
    config: Arc<RwLock<AudioConfig>>,
    stream: Arc<RwLock<Option<Stream>>>,
    frame_tx: mpsc::UnboundedSender<AudioFrame>,
    frame_rx: Arc<tokio::sync::Mutex<Option<mpsc::UnboundedReceiver<AudioFrame>>>>,
    callbacks: Arc<RwLock<Vec<Box<dyn Fn(AudioFrame) + Send + Sync>>>>,
    running: Arc<RwLock<bool>>,
    audio_level: Arc<RwLock<f32>>,
}

impl AudioCaptureImpl {
    /// Create a new audio capture
    pub fn new() -> Self {
        let (frame_tx, frame_rx) = mpsc::unbounded_channel();
        Self {
            config: Arc::new(RwLock::new(AudioConfig::default())),
            stream: Arc::new(RwLock::new(None)),
            frame_tx,
            frame_rx: Arc::new(tokio::sync::Mutex::new(Some(frame_rx))),
            callbacks: Arc::new(RwLock::new(Vec::new())),
            running: Arc::new(RwLock::new(false)),
            audio_level: Arc::new(RwLock::new(0.0)),
        }
    }

    /// Get audio level
    pub async fn audio_level(&self) -> f32 {
        *self.audio_level.read().await
    }
}

#[async_trait::async_trait]
impl AudioCapture for AudioCaptureImpl {
    async fn initialize(&self, config: &AudioConfig) -> Result<()> {
        *self.config.write().await = config.clone();
        info!("Audio capture initialized");
        Ok(())
    }

    async fn start(&self) -> Result<()> {
        let config = self.config.read().await.clone();
        
        // Get default input device
        let host = cpal::default_host();
        let device = config.device.as_ref()
            .and_then(|name| host.input_devices().ok()?.find(|d| d.name().ok() == Some(name.to_string())))
            .or_else(|| host.default_input_device())
            .ok_or_else(|| a11y_core::A11yError::Internal("No input device found".to_string()))?;

        // Configure stream
        let stream_config = StreamConfig {
            channels: config.channels,
            sample_rate: SampleRate(config.sample_rate),
            buffer_size: cpal::BufferSize::Fixed(config.buffer_size),
        };

        let frame_tx = self.frame_tx.clone();
        let audio_level = self.audio_level.clone();
        let vad_threshold = config.vad_threshold;

        let stream = device.build_input_stream(
            &stream_config,
            move |data: &[f32], _: &cpal::InputCallbackInfo| {
                // Calculate audio level
                let level = data.iter().map(|s| s.abs()).fold(0.0f32, |a, b| a.max(b));
                let _ = audio_level.try_write().map(|mut l| *l = level);
                
                // Voice activity detection
                if level > vad_threshold {
                    let frame = AudioFrame {
                        samples: data.to_vec(),
                        sample_rate: config.sample_rate,
                        channels: config.channels,
                        timestamp: std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap()
                            .as_millis() as u64,
                    };
                    let _ = frame_tx.send(frame);
                }
            },
            |err| {
                warn!("Audio stream error: {}", err);
            },
            None,
        )?;

        stream.play()?;
        *self.stream.write().await = Some(stream);
        *self.running.write().await = true;
        
        // Start frame processor
        self.start_frame_processor().await;
        
        info!("Audio capture started");
        Ok(())
    }

    async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;
        
        if let Some(stream) = self.stream.write().await.take() {
            drop(stream);
        }
        
        info!("Audio capture stopped");
        Ok(())
    }

    async fn is_running(&self) -> bool {
        *self.running.read().await
    }

    async fn next_frame(&self) -> Result<AudioFrame> {
        let mut rx = self.frame_rx.lock().await;
        if let Some(rx) = rx.as_mut() {
            rx.recv().await.ok_or_else(|| a11y_core::A11yError::Internal("No audio frame available".to_string()))
        } else {
            Err(a11y_core::A11yError::Internal("Frame receiver not available".to_string()))
        }
    }

    async fn set_vad_threshold(&self, threshold: f32) -> Result<()> {
        self.config.write().await.vad_threshold = threshold;
        Ok(())
    }

    async fn on_frame(&self, callback: Box<dyn Fn(AudioFrame) + Send + Sync>) {
        self.callbacks.write().await.push(callback);
    }
}

impl AudioCaptureImpl {
    async fn start_frame_processor(&self) {
        let mut rx = self.frame_rx.lock().await.take();
        if let Some(mut rx) = rx {
            let callbacks = self.callbacks.clone();
            let running = self.running.clone();
            
            tokio::spawn(async move {
                while *running.read().await {
                    if let Some(frame) = rx.recv().await {
                        let callbacks = callbacks.read().await;
                        for callback in callbacks.iter() {
                            callback(frame.clone());
                        }
                    }
                }
            });
        }
    }
}

impl Default for AudioCaptureImpl {
    fn default() -> Self {
        Self::new()
    }
}