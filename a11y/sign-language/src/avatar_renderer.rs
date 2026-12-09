//! Avatar renderer for sign language

use std::sync::Arc;
use tokio::sync::RwLock;
use a11y_core::Result;
use crate::types::{Sign, SignLanguageStatus, SignLanguageEvent};
use crate::config::AvatarConfig;
use crate::traits::AvatarRenderer;
use tracing::{debug, info};

/// Avatar renderer implementation
pub struct AvatarRendererImpl {
    config: Arc<RwLock<AvatarConfig>>,
    current_sign: Arc<RwLock<Option<Sign>>>,
    sign_queue: Arc<RwLock<Vec<Sign>>>,
    running: Arc<RwLock<bool>>,
    animation_speed: Arc<RwLock<f32>>,
    event_callbacks: Arc<RwLock<Vec<Box<dyn Fn(SignLanguageEvent) + Send + Sync>>>>,
}

impl AvatarRendererImpl {
    /// Create a new avatar renderer
    pub fn new() -> Self {
        Self {
            config: Arc::new(RwLock::new(AvatarConfig::default())),
            current_sign: Arc::new(RwLock::new(None)),
            sign_queue: Arc::new(RwLock::new(Vec::new())),
            running: Arc::new(RwLock::new(false)),
            animation_speed: Arc::new(RwLock::new(1.0)),
            event_callbacks: Arc::new(RwLock::new(Vec::new())),
        }
    }

    /// Notify event
    async fn notify(&self, event: SignLanguageEvent) {
        let callbacks = self.event_callbacks.read().await;
        for callback in callbacks.iter() {
            callback(event.clone());
        }
    }
}

#[async_trait::async_trait]
impl AvatarRenderer for AvatarRendererImpl {
    async fn initialize(&self, config: &AvatarConfig) -> Result<()> {
        *self.config.write().await = config.clone();
        info!("Avatar renderer initialized");
        Ok(())
    }

    async fn start(&self) -> Result<()> {
        *self.running.write().await = true;
        
        // Start animation loop
        self.start_animation_loop().await;
        
        info!("Avatar renderer started");
        Ok(())
    }

    async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;
        self.sign_queue.write().await.clear();
        self.current_sign.write().await.take();
        info!("Avatar renderer stopped");
        Ok(())
    }

    async fn render_sign(&self, sign: &Sign) -> Result<()> {
        *self.current_sign.write().await = Some(sign.clone());
        self.notify(SignLanguageEvent::SignStarted { sign: sign.clone() }).await;
        
        // Simulate sign animation
        let duration = sign.duration as u64;
        tokio::time::sleep(std::time::Duration::from_millis(duration)).await;
        
        self.notify(SignLanguageEvent::SignCompleted { sign: sign.clone() }).await;
        *self.current_sign.write().await = None;
        
        Ok(())
    }

    async fn set_model(&self, model: &str) -> Result<()> {
        let mut config = self.config.write().await;
        config.model = match model {
            "default" => crate::config::AvatarModel::Default,
            "minimal" => crate::config::AvatarModel::Minimal,
            "detailed" => crate::config::AvatarModel::Detailed,
            _ => crate::config::AvatarModel::Custom,
        };
        Ok(())
    }

    async fn set_position(&self, position: &crate::config::AvatarPosition) -> Result<()> {
        self.config.write().await.position = *position;
        Ok(())
    }

    async fn set_scale(&self, scale: f32) -> Result<()> {
        self.config.write().await.scale = scale;
        Ok(())
    }

    async fn set_skin_tone(&self, tone: &crate::config::SkinTone) -> Result<()> {
        self.config.write().await.skin_tone = *tone;
        Ok(())
    }
}

impl AvatarRendererImpl {
    async fn start_animation_loop(&self) {
        let running = self.running.clone();
        let sign_queue = self.sign_queue.clone();
        let current_sign = self.current_sign.clone();
        let animation_speed = self.animation_speed.clone();
        let renderer = self.clone_for_animation();
        
        tokio::spawn(async move {
            while *running.read().await {
                let mut queue = sign_queue.write().await;
                if let Some(sign) = queue.pop() {
                    if current_sign.read().await.is_none() {
                        drop(queue);
                        let _ = renderer.render_sign(&sign).await;
                    } else {
                        queue.push(sign);
                    }
                }
                
                let speed = *animation_speed.read().await;
                tokio::time::sleep(std::time::Duration::from_millis((16.0 / speed) as u64)).await;
            }
        });
    }

    fn clone_for_animation(&self) -> Self {
        Self {
            config: self.config.clone(),
            current_sign: self.current_sign.clone(),
            sign_queue: self.sign_queue.clone(),
            running: self.running.clone(),
            animation_speed: self.animation_speed.clone(),
            event_callbacks: self.event_callbacks.clone(),
        }
    }
}

impl Default for AvatarRendererImpl {
    fn default() -> Self {
        Self::new()
    }
}