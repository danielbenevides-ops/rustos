//! IPC (Inter-Process Communication) for runit control

use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::mpsc;
use tracing::{debug, error, info, warn};
use serde::{Serialize, Deserialize};
use bytes::{BytesMut, BufMut, Buf};
use crate::{Error, Result, ControlCommand, ServiceStatus, ServiceEvent};

#[cfg(unix)]
use tokio::net::{UnixListener, UnixStream};
#[cfg(unix)]
use tokio::io::{AsyncReadExt, AsyncWriteExt, BufReader, BufWriter};

/// Control message from client to supervisor
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ControlMessage {
    /// Command to execute
    pub command: ControlCommand,
    /// Service name (empty for global commands)
    pub service: String,
    /// Additional arguments
    #[serde(default)]
    pub args: Vec<String>,
    /// Request ID for response matching
    pub request_id: u64,
}

/// Control response from supervisor to client
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ControlResponse {
    /// Request ID this response corresponds to
    pub request_id: u64,
    /// Whether the command succeeded
    pub success: bool,
    /// Response data (JSON)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
    /// Error message if failed
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl ControlResponse {
    /// Create a success response
    pub fn success(request_id: u64, data: Option<serde_json::Value>) -> Self {
        Self {
            request_id,
            success: true,
            data,
            error: None,
        }
    }

    /// Create an error response
    pub fn error(request_id: u64, error: String) -> Self {
        Self {
            request_id,
            success: false,
            data: None,
            error: Some(error),
        }
    }
}

/// Control socket server
pub struct ControlSocket {
    /// Socket path
    path: PathBuf,
    /// Listener
    #[cfg(unix)]
    listener: Option<UnixListener>,
    /// Command sender
    cmd_tx: mpsc::Sender<(ControlMessage, tokio::sync::oneshot::Sender<ControlResponse>)>,
    /// Shutdown signal
    shutdown: Arc<tokio::sync::Notify>,
}

impl ControlSocket {
    /// Create a new control socket
    pub fn new(path: impl AsRef<Path>) -> Self {
        let (cmd_tx, _cmd_rx) = mpsc::channel(100);
        Self {
            path: path.as_ref().to_path_buf(),
            #[cfg(unix)]
            listener: None,
            cmd_tx,
            shutdown: Arc::new(tokio::sync::Notify::new()),
        }
    }

    /// Get command sender
    pub fn command_sender(&self) -> mpsc::Sender<(ControlMessage, tokio::sync::oneshot::Sender<ControlResponse>)> {
        self.cmd_tx.clone()
    }

    /// Start the control socket server
    #[cfg(unix)]
    pub async fn start(&mut self) -> Result<()> {
        // Remove existing socket
        if self.path.exists() {
            std::fs::remove_file(&self.path)?;
        }

        // Create parent directory
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let listener = UnixListener::bind(&self.path)?;
        info!("Control socket listening on {:?}", self.path);

        // Set permissions (user/group readable/writable)
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = std::fs::metadata(&self.path)?.permissions();
            perms.set_mode(0o660);
            std::fs::set_permissions(&self.path, perms)?;
        }

        self.listener = Some(listener);
        Ok(())
    }

    /// Start the control socket server (Windows stub)
    #[cfg(not(unix))]
    pub async fn start(&mut self) -> Result<()> {
        Err(Error::Ipc(crate::error::IpcError::Socket("Unix sockets not supported on Windows".to_string())))
    }

    /// Run the control socket server
    #[cfg(unix)]
    pub async fn run(&mut self, mut cmd_rx: mpsc::Receiver<(ControlMessage, tokio::sync::oneshot::Sender<ControlResponse>)>) -> Result<()> {
        let listener = self.listener.take().ok_or_else(|| Error::Ipc(crate::error::IpcError::Socket("Not started".to_string())))?;
        let shutdown = self.shutdown.clone();

        loop {
            tokio::select! {
                _ = shutdown.notified() => {
                    info!("Control socket shutting down");
                    break;
                }
                accept_result = listener.accept() => {
                    match accept_result {
                        Ok((stream, _addr)) => {
                            let cmd_tx = self.cmd_tx.clone();
                            tokio::spawn(async move {
                                if let Err(e) = Self::handle_connection(stream, cmd_tx).await {
                                    error!("Connection error: {}", e);
                                }
                            });
                        }
                        Err(e) => {
                            error!("Accept error: {}", e);
                        }
                    }
                }
                cmd_result = cmd_rx.recv() => {
                    // Handle internal commands if needed
                    if cmd_result.is_none() {
                        break;
                    }
                }
            }
        }

        Ok(())
    }

    /// Run the control socket server (Windows stub)
    #[cfg(not(unix))]
    pub async fn run(&mut self, _cmd_rx: mpsc::Receiver<(ControlMessage, tokio::sync::oneshot::Sender<ControlResponse>)>) -> Result<()> {
        Err(Error::Ipc(crate::error::IpcError::Socket("Unix sockets not supported on Windows".to_string())))
    }

    /// Handle a client connection
    #[cfg(unix)]
    async fn handle_connection(
        mut stream: UnixStream,
        cmd_tx: mpsc::Sender<(ControlMessage, tokio::sync::oneshot::Sender<ControlResponse>)>,
    ) -> Result<()> {
        let (rd, wr) = stream.split();
        let mut reader = BufReader::new(rd);
        let mut writer = BufWriter::new(wr);

        loop {
            // Read message length (4 bytes, big-endian)
            let mut len_buf = [0u8; 4];
            match reader.read_exact(&mut len_buf).await {
                Ok(0) => break, // Connection closed
                Ok(_) => {}
                Err(e) => {
                    debug!("Read error: {}", e);
                    break;
                }
            }

            let len = u32::from_be_bytes(len_buf) as usize;
            if len > 1024 * 1024 { // 1MB max message
                return Err(Error::Ipc(crate::error::IpcError::MessageTooLarge(len)));
            }

            // Read message body
            let mut buf = vec![0u8; len];
            reader.read_exact(&mut buf).await?;

            // Parse message
            let msg: ControlMessage = serde_json::from_slice(&buf)?;

            // Create response channel
            let (resp_tx, resp_rx) = tokio::sync::oneshot::channel();

            // Send to command handler
            if cmd_tx.send((msg, resp_tx)).await.is_err() {
                return Err(Error::Ipc(crate::error::IpcError::ConnectionReset));
            }

            // Wait for response
            let response = resp_rx.await?;

            // Serialize response
            let resp_data = serde_json::to_vec(&response)?;
            let resp_len = resp_data.len() as u32;

            // Write length
            writer.write_all(&resp_len.to_be_bytes()).await?;
            // Write body
            writer.write_all(&resp_data).await?;
            writer.flush().await?;
        }

        Ok(())
    }

    /// Shutdown the control socket
    pub fn shutdown(&self) {
        self.shutdown.notify_one();
    }

    /// Get socket path
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Control client for sending commands to supervisor
pub struct ControlClient {
    /// Socket path
    path: PathBuf,
    /// Request ID counter
    request_id: u64,
}

impl ControlClient {
    /// Create a new control client
    pub fn new(path: impl AsRef<Path>) -> Self {
        Self {
            path: path.as_ref().to_path_buf(),
            request_id: 0,
        }
    }

    /// Send a command and wait for response
    #[cfg(unix)]
    pub async fn send(&mut self, command: ControlCommand, service: impl Into<String>, args: Vec<String>) -> Result<ControlResponse> {
        let mut stream = UnixStream::connect(&self.path).await?;
        
        self.request_id += 1;
        let request_id = self.request_id;

        let msg = ControlMessage {
            command,
            service: service.into(),
            args,
            request_id,
        };

        // Serialize message
        let msg_data = serde_json::to_vec(&msg)?;
        let msg_len = msg_data.len() as u32;

        // Write length
        stream.write_all(&msg_len.to_be_bytes()).await?;
        // Write body
        stream.write_all(&msg_data).await?;
        stream.flush().await?;

        // Read response length
        let mut len_buf = [0u8; 4];
        stream.read_exact(&mut len_buf).await?;
        let len = u32::from_be_bytes(len_buf) as usize;

        if len > 1024 * 1024 {
            return Err(Error::Ipc(crate::error::IpcError::MessageTooLarge(len)));
        }

        // Read response body
        let mut buf = vec![0u8; len];
        stream.read_exact(&mut buf).await?;

        // Parse response
        let response: ControlResponse = serde_json::from_slice(&buf)?;
        Ok(response)
    }

    /// Send a command and wait for response (Windows stub)
    #[cfg(not(unix))]
    pub async fn send(&mut self, _command: ControlCommand, _service: impl Into<String>, _args: Vec<String>) -> Result<ControlResponse> {
        Err(Error::Ipc(crate::error::IpcError::Socket("Unix sockets not supported on Windows".to_string())))
    }

    /// Convenience method: start service
    pub async fn start(&mut self, service: impl Into<String>) -> Result<ControlResponse> {
        self.send(ControlCommand::Start, service, vec![]).await
    }

    /// Convenience method: stop service
    pub async fn stop(&mut self, service: impl Into<String>, force: bool) -> Result<ControlResponse> {
        let args = if force { vec!["--force".to_string()] } else { vec![] };
        self.send(ControlCommand::Stop, service, args).await
    }

    /// Convenience method: restart service
    pub async fn restart(&mut self, service: impl Into<String>) -> Result<ControlResponse> {
        self.send(ControlCommand::Restart, service, vec![]).await
    }

    /// Convenience method: get status
    pub async fn status(&mut self, service: impl Into<String>) -> Result<ServiceStatus> {
        let resp = self.send(ControlCommand::Status, service, vec![]).await?;
        if resp.success {
            if let Some(data) = resp.data {
                Ok(serde_json::from_value(data)?)
            } else {
                Err(Error::Ipc(crate::error::IpcError::Protocol("No status data".to_string())))
            }
        } else {
            Err(Error::Ipc(crate::error::IpcError::Protocol(
                resp.error.unwrap_or_else(|| "Unknown error".to_string())
            )))
        }
    }

    /// Convenience method: enable service
    pub async fn enable(&mut self, service: impl Into<String>) -> Result<ControlResponse> {
        self.send(ControlCommand::Enable, service, vec![]).await
    }

    /// Convenience method: disable service
    pub async fn disable(&mut self, service: impl Into<String>) -> Result<ControlResponse> {
        self.send(ControlCommand::Disable, service, vec![]).await
    }

    /// Convenience method: reload service
    pub async fn reload(&mut self, service: impl Into<String>) -> Result<ControlResponse> {
        self.send(ControlCommand::Reload, service, vec![]).await
    }

    /// Convenience method: signal service
    pub async fn signal(&mut self, service: impl Into<String>, signal: ControlCommand) -> Result<ControlResponse> {
        self.send(signal, service, vec![]).await
    }

    /// List all services
    pub async fn list(&mut self) -> Result<Vec<String>> {
        let resp = self.send(ControlCommand::Status, "", vec!["list".to_string()]).await?;
        if resp.success {
            if let Some(data) = resp.data {
                Ok(serde_json::from_value(data)?)
            } else {
                Ok(vec![])
            }
        } else {
            Err(Error::Ipc(crate::error::IpcError::Protocol(
                resp.error.unwrap_or_else(|| "Unknown error".to_string())
            )))
        }
    }
}

/// Notification socket for service readiness
pub struct NotificationSocket {
    /// Socket path
    path: PathBuf,
    /// Listener
    #[cfg(unix)]
    listener: Option<UnixListener>,
    /// Event sender
    event_tx: mpsc::Sender<ServiceEvent>,
}

impl NotificationSocket {
    /// Create a new notification socket
    pub fn new(path: impl AsRef<Path>, event_tx: mpsc::Sender<ServiceEvent>) -> Self {
        Self {
            path: path.as_ref().to_path_buf(),
            #[cfg(unix)]
            listener: None,
            event_tx,
        }
    }

    /// Start the notification socket
    #[cfg(unix)]
    pub async fn start(&mut self) -> Result<()> {
        if self.path.exists() {
            std::fs::remove_file(&self.path)?;
        }

        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let listener = UnixListener::bind(&self.path)?;
        self.listener = Some(listener);
        Ok(())
    }

    /// Start the notification socket (Windows stub)
    #[cfg(not(unix))]
    pub async fn start(&mut self) -> Result<()> {
        Err(Error::Ipc(crate::error::IpcError::Socket("Unix sockets not supported on Windows".to_string())))
    }

    /// Run the notification socket
    #[cfg(unix)]
    pub async fn run(&mut self) -> Result<()> {
        let listener = self.listener.take().ok_or_else(|| Error::Ipc(crate::error::IpcError::Socket("Not started".to_string())))?;

        loop {
            match listener.accept().await {
                Ok((stream, _)) => {
                    let event_tx = self.event_tx.clone();
                    tokio::spawn(async move {
                        Self::handle_notification(stream, event_tx).await;
                    });
                }
                Err(e) => {
                    error!("Notification accept error: {}", e);
                }
            }
        }
    }

    /// Run the notification socket (Windows stub)
    #[cfg(not(unix))]
    pub async fn run(&mut self) -> Result<()> {
        Err(Error::Ipc(crate::error::IpcError::Socket("Unix sockets not supported on Windows".to_string())))
    }

    #[cfg(unix)]
    async fn handle_notification(mut stream: UnixStream, event_tx: mpsc::Sender<ServiceEvent>) {
        let mut buf = vec![0u8; 1024];
        loop {
            match stream.read(&mut buf).await {
                Ok(0) => break,
                Ok(n) => {
                    let data = &buf[..n];
                    // Parse sd_notify format: KEY=VALUE\n
                    for line in data.split(|b| *b == b'\n') {
                        if let Some(eq_pos) = line.iter().position(|b| *b == b'=') {
                            let key = &line[..eq_pos];
                            let value = &line[eq_pos+1..];
                            
                            if key == b"READY" && value == b"1" {
                                // Service is ready
                                // Extract service name from socket path or env
                                let _ = event_tx.send(ServiceEvent::Started {
                                    name: "unknown".to_string(), // Would need better tracking
                                    pid: 0,
                                    timestamp: chrono::Utc::now(),
                                }).await;
                            }
                            if key == b"STATUS" {
                                // Status update
                            }
                            if key == b"ERRNO" {
                                // Error
                            }
                        }
                    }
                }
                Err(e) => {
                    debug!("Notification read error: {}", e);
                    break;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_control_message_serialization() {
        let msg = ControlMessage {
            command: ControlCommand::Start,
            service: "test".to_string(),
            args: vec![],
            request_id: 1,
        };
        
        let data = serde_json::to_vec(&msg).unwrap();
        let parsed: ControlMessage = serde_json::from_slice(&data).unwrap();
        assert_eq!(parsed.command, ControlCommand::Start);
        assert_eq!(parsed.service, "test");
    }

    #[tokio::test]
    async fn test_control_response() {
        let resp = ControlResponse::success(1, Some(serde_json::json!({"pid": 123})));
        assert!(resp.success);
        assert_eq!(resp.request_id, 1);
        
        let err_resp = ControlResponse::error(2, "Not found".to_string());
        assert!(!err_resp.success);
        assert_eq!(err_resp.error, Some("Not found".to_string()));
    }
}