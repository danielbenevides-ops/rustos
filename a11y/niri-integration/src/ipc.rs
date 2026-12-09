//! Niri IPC client

use std::sync::Arc;
use tokio::sync::{RwLock, mpsc};
use a11y_core::Result;
use crate::types::{NiriAction, NiriResult, NiriEvent, NiriMessage};
use crate::config::IpcConfig;
use crate::traits::IpcClient;
use tokio::net::UnixStream;
use tokio::io::{AsyncReadExt, AsyncWriteExt, BufReader};
use serde_json;
use uuid::Uuid;
use tracing::{debug, info, warn};

/// Niri IPC client implementation
pub struct NiriIpcClientImpl {
    config: Arc<RwLock<IpcConfig>>,
    stream: Arc<RwLock<Option<UnixStream>>>,
    pending_requests: Arc<RwLock<HashMap<u64, tokio::sync::oneshot::Sender<NiriResult>>>>,
    event_callbacks: Arc<RwLock<Vec<Box<dyn Fn(NiriEvent) + Send + Sync>>>>,
    running: Arc<RwLock<bool>>,
    request_id: Arc<RwLock<u64>>,
}

use std::collections::HashMap;

impl NiriIpcClientImpl {
    /// Create a new Niri IPC client
    pub fn new() -> Self {
        Self {
            config: Arc::new(RwLock::new(IpcConfig::default())),
            stream: Arc::new(RwLock::new(None)),
            pending_requests: Arc::new(RwLock::new(HashMap::new())),
            event_callbacks: Arc::new(RwLock::new(Vec::new())),
            running: Arc::new(RwLock::new(false)),
            request_id: Arc::new(RwLock::new(0)),
        }
    }

    /// Get next request ID
    async fn next_request_id(&self) -> u64 {
        let mut id = self.request_id.write().await;
        *id += 1;
        *id
    }
}

#[async_trait::async_trait]
impl IpcClient for NiriIpcClientImpl {
    async fn initialize(&self, config: &IpcConfig) -> Result<()> {
        *self.config.write().await = config.clone();
        info!("Niri IPC client initialized");
        Ok(())
    }

    async fn start(&self) -> Result<()> {
        *self.running.write().await = true;
        
        // Connect to Niri socket
        self.connect().await?;
        
        // Start message reader
        self.start_reader().await;
        
        info!("Niri IPC client started");
        Ok(())
    }

    async fn stop(&self) -> Result<()> {
        *self.running.write().await = false;
        
        if let Some(mut stream) = self.stream.write().await.take() {
            stream.shutdown().await.ok();
        }
        
        info!("Niri IPC client stopped");
        Ok(())
    }

    async fn is_connected(&self) -> bool {
        self.stream.read().await.is_some()
    }

    async fn send(&self, action: NiriAction) -> Result<NiriResult> {
        let request_id = self.next_request_id().await;
        
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.pending_requests.write().await.insert(request_id, tx);
        
        let message = NiriMessage::Request { id: request_id, action };
        let json = serde_json::to_string(&message)?;
        
        if let Some(stream) = self.stream.read().await.as_ref() {
            stream.write_all(json.as_bytes()).await?;
            stream.write_all(b"\n").await?;
        } else {
            return Err(a11y_core::A11yError::Internal("Not connected to Niri".to_string()));
        }
        
        // Wait for response with timeout
        let timeout = self.config.read().await.command_timeout;
        let result = tokio::time::timeout(
            std::time::Duration::from_millis(timeout as u64),
            rx
        ).await;
        
        match result {
            Ok(Ok(result)) => Ok(result),
            Ok(Err(_)) => Err(a11y_core::A11yError::Internal("Response channel closed".to_string())),
            Err(_) => Err(a11y_core::A11yError::Internal("Request timeout".to_string())),
        }
    }

    async fn on_event(&self, listener: Box<dyn Fn(NiriEvent) + Send + Sync>) {
        self.event_callbacks.write().await.push(listener);
    }
}

impl NiriIpcClientImpl {
    /// Connect to Niri socket
    async fn connect(&self) -> Result<()> {
        let config = self.config.read().await;
        let socket_path = config.socket_path.as_deref().unwrap_or("/tmp/niri.sock");
        
        let stream = UnixStream::connect(socket_path).await
            .map_err(|e| a11y_core::A11yError::Internal(format!("Failed to connect to Niri: {}", e)))?;
        
        *self.stream.write().await = Some(stream);
        
        // Start reconnection loop if enabled
        if config.auto_connect {
            self.start_reconnect_loop().await;
        }
        
        info!("Connected to Niri at {}", socket_path);
        Ok(())
    }

    /// Start reconnection loop
    async fn start_reconnect_loop(&self) {
        let running = self.running.clone();
        let config = self.config.clone();
        let client = self.clone_for_reconnect();
        
        tokio::spawn(async move {
            while *running.read().await {
                if !client.is_connected().await {
                    let interval = config.read().await.reconnect_interval;
                    tokio::time::sleep(std::time::Duration::from_millis(interval as u64)).await;
                    
                    if *running.read().await {
                        let _ = client.connect().await;
                    }
                }
                
                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            }
        });
    }

    fn clone_for_reconnect(&self) -> Self {
        Self {
            config: self.config.clone(),
            stream: self.stream.clone(),
            pending_requests: self.pending_requests.clone(),
            event_callbacks: self.event_callbacks.clone(),
            running: self.running.clone(),
            request_id: self.request_id.clone(),
        }
    }

    /// Start message reader
    async fn start_reader(&self) {
        let stream = self.stream.read().await.clone();
        let running = self.running.clone();
        let pending = self.pending_requests.clone();
        let callbacks = self.event_callbacks.clone();
        
        if let Some(mut stream) = stream {
            tokio::spawn(async move {
                let mut reader = BufReader::new(stream);
                let mut line = String::new();
                
                while *running.read().await {
                    line.clear();
                    match reader.read_line(&mut line).await {
                        Ok(0) => {
                            // Connection closed
                            break;
                        }
                        Ok(_) => {
                            // Parse message
                            if let Ok(message) = serde_json::from_str::<NiriMessage>(&line) {
                                match message {
                                    NiriMessage::Response { id, result } => {
                                        if let Some(tx) = pending.write().await.remove(&id) {
                                            let _ = tx.send(result);
                                        }
                                    }
                                    NiriMessage::Event { event } => {
                                        let callbacks = callbacks.read().await;
                                        for callback in callbacks.iter() {
                                            callback(event.clone());
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        }
                        Err(e) => {
                            warn!("Error reading from Niri: {}", e);
                            break;
                        }
                    }
                }
            });
        }
    }
}

impl Default for NiriIpcClientImpl {
    fn default() -> Self {
        Self::new()
    }
}