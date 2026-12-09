//! BRLTTY client for braille

use std::sync::Arc;
use tokio::sync::RwLock;
use a11y_core::Result;
use crate::config::BrlttyConfig;
use crate::types::{BrailleDisplayStatus, BrailleEvent};
use crate::traits::BrlttyClient;
use tokio::net::UnixStream;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tracing::{debug, info, warn};

/// BRLTTY client implementation
pub struct BrlttyClientImpl {
    config: Arc<RwLock<BrlttyConfig>>,
    stream: Arc<RwLock<Option<UnixStream>>>,
    status: Arc<RwLock<BrailleDisplayStatus>>,
    running: Arc<RwLock<bool>>,
    event_callbacks: Arc<RwLock<Vec<Box<dyn Fn(BrailleEvent) + Send + Sync>>>>,
}

impl BrlttyClientImpl {
    /// Create a new BRLTTY client
    pub async fn new(config: BrlttyConfig) -> Result<Self> {
        let status = BrailleDisplayStatus {
            connected: false,
            device: None,
            cells: 0,
            content: vec![],
            cursor_position: None,
            cursor_visible: true,
            table: config.table.clone(),
            contracted: config.contracted,
        };

        Ok(Self {
            config: Arc::new(RwLock::new(config)),
            stream: Arc::new(RwLock::new(None)),
            status: Arc::new(RwLock::new(status)),
            running: Arc::new(RwLock::new(false)),
            event_callbacks: Arc::new(RwLock::new(Vec::new())),
        })
    }

    /// Notify event
    async fn notify(&self, event: BrailleEvent) {
        let callbacks = self.event_callbacks.read().await;
        for callback in callbacks.iter() {
            callback(event.clone());
        }
    }
}

#[async_trait::async_trait]
impl BrlttyClient for BrlttyClientImpl {
    async fn connect(&self) -> Result<()> {
        let config = self.config.read().await;
        let socket_path = config.socket.as_deref().unwrap_or("/var/run/brlapi");
        
        let stream = UnixStream::connect(socket_path).await
            .map_err(|e| a11y_core::A11yError::Internal(format!("Failed to connect to BRLTTY: {}", e)))?;
        
        *self.stream.write().await = Some(stream);
        
        // Update status
        let mut status = self.status.write().await;
        status.connected = true;
        status.device = Some("BRLTTY".to_string());
        
        *self.running.write().await = true;
        
        // Start reading loop
        self.start_read_loop().await;
        
        info!("Connected to BRLTTY");
        Ok(())
    }

    async fn disconnect(&self) -> Result<()> {
        *self.running.write().await = false;
        
        if let Some(mut stream) = self.stream.write().await.take() {
            stream.shutdown().await.ok();
        }
        
        let mut status = self.status.write().await;
        status.connected = false;
        
        self.notify(BrailleEvent::Disconnected).await;
        
        info!("Disconnected from BRLTTY");
        Ok(())
    }

    async fn is_connected(&self) -> bool {
        self.status.read().await.connected
    }

    async fn write_text(&self, text: &str) -> Result<()> {
        if let Some(stream) = self.stream.read().await.as_ref() {
            // BRLTTY protocol: write text command
            let cmd = format!("write {}\n", text.len());
            stream.write_all(cmd.as_bytes()).await?;
            stream.write_all(text.as_bytes()).await?;
            stream.write_all(b"\n").await?;
        }
        Ok(())
    }

    async fn set_table(&self, table: &str) -> Result<()> {
        let mut config = self.config.write().await;
        config.table = table.to_string();
        
        if let Some(stream) = self.stream.read().await.as_ref() {
            let cmd = format!("table {}\n", table);
            stream.write_all(cmd.as_bytes()).await?;
        }
        
        let mut status = self.status.write().await;
        status.table = table.to_string();
        
        Ok(())
    }

    async fn status(&self) -> BrailleDisplayStatus {
        self.status.read().await.clone()
    }
}

impl BrlttyClientImpl {
    async fn start_read_loop(&self) {
        let stream = self.stream.read().await.clone();
        let running = self.running.clone();
        let status = self.status.clone();
        let callbacks = self.event_callbacks.clone();
        
        if let Some(mut stream) = stream {
            tokio::spawn(async move {
                let mut buffer = vec![0u8; 1024];
                
                while *running.read().await {
                    match stream.read(&mut buffer).await {
                        Ok(0) => {
                            // Connection closed
                            break;
                        }
                        Ok(n) => {
                            // Parse BRLTTY response
                            let response = String::from_utf8_lossy(&buffer[..n]);
                            debug!("BRLTTY response: {}", response);
                            
                            // Update status based on response
                            // This would parse BRLTTY protocol messages
                        }
                        Err(e) => {
                            warn!("BRLTTY read error: {}", e);
                            break;
                        }
                    }
                }
                
                // Connection lost
                let mut status = status.write().await;
                status.connected = false;
                
                let callbacks = callbacks.read().await;
                for callback in callbacks.iter() {
                    callback(BrailleEvent::Disconnected);
                }
            });
        }
    }
}