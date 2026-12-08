//! Rust-native Audit Daemon
//!
//! Provides a modern, Rust-based alternative to auditd with structured logging,
//! better performance, and easier configuration.

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use alloc::format;
use alloc::collections::BTreeMap;
use alloc::collections::VecDeque;
use thiserror::Error;

#[cfg(feature = "std")]
use std::path::{Path, PathBuf};
#[cfg(feature = "std")]
use std::fs;
#[cfg(feature = "std")]
use std::sync::{Arc, Mutex};
#[cfg(feature = "std")]
use std::thread;
#[cfg(feature = "std")]
use std::time::Duration;

use super::{AuditConfig, AuditRecord, AuditEventType, AuditResult, LogFormat, LogLevel, AuditError};

/// Audit daemon errors
#[derive(Error, Debug)]
pub enum DaemonError {
    #[error("Failed to create socket: {0}")]
    SocketCreationFailed(String),
    #[error("Failed to bind socket: {0}")]
    SocketBindFailed(String),
    #[error("Failed to listen on socket: {0}")]
    SocketListenFailed(String),
    #[error("Failed to accept connection: {0}")]
    AcceptFailed(String),
    #[error("Failed to read from socket: {0}")]
    ReadFailed(String),
    #[error("Failed to write to log: {0}")]
    WriteFailed(String),
    #[error("Log rotation failed: {0}")]
    RotationFailed(String),
    #[error("Configuration error: {0}")]
    ConfigError(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

/// Audit daemon
pub struct AuditDaemon {
    config: super::DaemonConfig,
    running: bool,
    log_writer: Option<LogWriter>,
    event_buffer: Arc<Mutex<VecDeque<AuditRecord>>>,
}

impl AuditDaemon {
    /// Create a new audit daemon
    pub fn new(config: super::DaemonConfig) -> Result<Self, DaemonError> {
        let log_writer = if let Some(log_file) = &config.log_file {
            Some(LogWriter::new(log_file, config.log_format, config.max_log_size, config.max_log_files)?)
        } else {
            None
        };

        Ok(Self {
            config,
            running: false,
            log_writer,
            event_buffer: Arc::new(Mutex::new(VecDeque::new())),
        })
    }

    /// Start the daemon
    #[cfg(feature = "std")]
    pub fn start(&mut self) -> Result<(), DaemonError> {
        if self.running {
            return Ok(());
        }

        // Create socket directory
        if let Some(parent) = Path::new(&self.config.socket_path).parent() {
            fs::create_dir_all(parent)?;
        }

        // Remove existing socket
        let _ = fs::remove_file(&self.config.socket_path);

        // Create Unix domain socket
        let listener = std::os::unix::net::UnixListener::bind(&self.config.socket_path)?;
        listener.set_nonblocking(true)?;

        self.running = true;

        // Start event processing thread
        let buffer = self.event_buffer.clone();
        let config = self.config.clone();
        let log_writer = self.log_writer.clone();
        
        thread::spawn(move || {
            Self::process_events(buffer, config, log_writer);
        });

        // Start accept loop
        thread::spawn(move || {
            Self::accept_loop(listener, buffer, config);
        });

        Ok(())
    }

    /// Stop the daemon
    pub fn stop(&mut self) {
        self.running = false;
        
        // Clean up socket
        let _ = fs::remove_file(&self.config.socket_path);
        
        // Flush remaining events
        if let Some(mut writer) = self.log_writer.take() {
            let _ = writer.flush();
        }
    }

    /// Check if running
    pub fn is_running(&self) -> bool {
        self.running
    }

    /// Get buffered event count
    pub fn buffer_len(&self) -> usize {
        self.event_buffer.lock().unwrap().len()
    }

    /// Accept loop for incoming connections
    #[cfg(feature = "std")]
    fn accept_loop(
        listener: std::os::unix::net::UnixListener,
        buffer: Arc<Mutex<VecDeque<AuditRecord>>>,
        config: super::DaemonConfig,
    ) {
        while config.enabled {
            match listener.accept() {
                Ok((stream, _)) => {
                    let buffer = buffer.clone();
                    let config = config.clone();
                    thread::spawn(move || {
                        Self::handle_connection(stream, buffer, config);
                    });
                }
                Err(e) => {
                    if e.kind() == std::io::ErrorKind::WouldBlock {
                        thread::sleep(Duration::from_millis(10));
                        continue;
                    }
                    tracing::error!("Accept error: {}", e);
                    break;
                }
            }
        }
    }

    /// Handle a client connection
    #[cfg(feature = "std")]
    fn handle_connection(
        mut stream: std::os::unix::net::UnixStream,
        buffer: Arc<Mutex<VecDeque<AuditRecord>>>,
        config: super::DaemonConfig,
    ) {
        use std::io::{Read, Write};
        
        let mut buf = vec![0u8; config.buffer_size];
        
        loop {
            match stream.read(&mut buf) {
                Ok(0) => break, // Connection closed
                Ok(n) => {
                    // Parse audit record
                    if let Ok(record) = Self::parse_record(&buf[..n]) {
                        // Check rate limiting
                        if let Some(limit) = config.rate_limit {
                            let len = buffer.lock().unwrap().len();
                            if len >= limit as usize {
                                // Drop event or block
                                continue;
                            }
                        }
                        
                        // Check exclusions
                        if config.exclude_users.contains(&record.uid) ||
                           config.exclude_groups.contains(&record.gid) {
                            continue;
                        }
                        
                        buffer.lock().unwrap().push_back(record);
                    }
                }
                Err(e) => {
                    if e.kind() == std::io::ErrorKind::WouldBlock {
                        thread::sleep(Duration::from_millis(1));
                        continue;
                    }
                    tracing::error!("Read error: {}", e);
                    break;
                }
            }
        }
    }

    /// Process events from buffer
    fn process_events(
        buffer: Arc<Mutex<VecDeque<AuditRecord>>>,
        config: super::DaemonConfig,
        mut log_writer: Option<LogWriter>,
    ) {
        let mut flush_timer = std::time::Instant::now();
        
        while config.enabled {
            let events: Vec<AuditRecord> = {
                let mut buf = buffer.lock().unwrap();
                buf.drain(..).collect()
            };

            for event in events {
                // Log event
                if let Some(writer) = &mut log_writer {
                    let _ = writer.write_event(&event);
                }

                // Also log to syslog for critical events
                if event.result == AuditResult::Failure || event.result == AuditResult::Error(-13) {
                    tracing::warn!("Security event: {:?} - {}", event.event_type, event.comm);
                }
            }

            // Periodic flush
            if flush_timer.elapsed().as_millis() >= config.flush_interval as u128 {
                if let Some(writer) = &mut log_writer {
                    let _ = writer.flush();
                }
                flush_timer = std::time::Instant::now();
            }

            thread::sleep(Duration::from_millis(10));
        }
    }

    /// Parse audit record from bytes
    fn parse_record(data: &[u8]) -> Result<AuditRecord, DaemonError> {
        // This would parse the kernel audit message format
        // Simplified implementation
        let json_str = std::str::from_utf8(data).map_err(|_| DaemonError::ConfigError("invalid UTF-8".to_string()))?;
        serde_json::from_str(json_str).map_err(|e| DaemonError::ConfigError(format!("JSON parse error: {}", e)))
    }
}

/// Log writer with rotation support
struct LogWriter {
    file: std::fs::File,
    path: PathBuf,
    format: LogFormat,
    max_size: u64,
    max_files: u32,
    current_size: u64,
}

impl LogWriter {
    fn new(path: &str, format: LogFormat, max_size: u64, max_files: u32) -> Result<Self, DaemonError> {
        let path = PathBuf::from(path);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        
        let file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)?;
        
        let current_size = file.metadata()?.len();
        
        Ok(Self {
            file,
            path,
            format,
            max_size,
            max_files,
            current_size,
        })
    }

    fn write_event(&mut self, event: &AuditRecord) -> Result<(), DaemonError> {
        use std::io::Write;
        
        let line = match self.format {
            LogFormat::Json => serde_json::to_string(event).unwrap(),
            LogFormat::Text => Self::format_text(event),
            LogFormat::KeyValue => Self::format_keyvalue(event),
            LogFormat::Raw => format!("{:?}", event),
        };
        
        let line = line + "\n";
        let bytes = line.as_bytes();
        
        self.file.write_all(bytes)?;
        self.current_size += bytes.len() as u64;
        
        if self.current_size >= self.max_size {
            self.rotate()?;
        }
        
        Ok(())
    }

    fn format_text(event: &AuditRecord) -> String {
        format!(
            "{} type={} pid={} uid={} comm={} exe={} result={}",
            event.timestamp,
            event.event_type as u16,
            event.pid,
            event.uid,
            event.comm,
            event.exe,
            match event.result {
                AuditResult::Success => "success",
                AuditResult::Failure => "failure",
                AuditResult::Error(e) => &format!("error({})", e),
            }
        )
    }

    fn format_keyvalue(event: &AuditRecord) -> String {
        let mut parts = Vec::new();
        parts.push(format!("timestamp={}", event.timestamp));
        parts.push(format!("type={}", event.event_type as u16));
        parts.push(format!("pid={}", event.pid));
        parts.push(format!("uid={}", event.uid));
        parts.push(format!("comm={}", event.comm));
        parts.push(format!("exe={}", event.exe));
        parts.push(format!("result={:?}", event.result));
        for (k, v) in &event.fields {
            parts.push(format!("{}={}", k, v));
        }
        parts.join(" ")
    }

    fn flush(&mut self) -> Result<(), DaemonError> {
        use std::io::Write;
        self.file.flush()?;
        Ok(())
    }

    fn rotate(&mut self) -> Result<(), DaemonError> {
        // Rotate log files
        for i in (1..self.max_files).rev() {
            let old = self.path.with_extension(format!("log.{}", i));
            let new = self.path.with_extension(format!("log.{}", i + 1));
            if old.exists() {
                if new.exists() {
                    fs::remove_file(&new)?;
                }
                fs::rename(&old, &new)?;
            }
        }
        
        // Rotate current
        let rotated = self.path.with_extension("log.1");
        if rotated.exists() {
            fs::remove_file(&rotated)?;
        }
        fs::rename(&self.path, &rotated)?;
        
        // Reopen
        self.file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        self.current_size = 0;
        
        Ok(())
    }
}

/// Async audit daemon (requires async feature)
#[cfg(all(feature = "std", feature = "async"))]
pub mod async_daemon {
    use super::*;
    use tokio::net::UnixListener;
    use tokio::sync::mpsc;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// Async audit daemon
    pub struct AsyncAuditDaemon {
        config: super::DaemonConfig,
        running: bool,
        event_sender: Option<mpsc::Sender<AuditRecord>>,
    }

    impl AsyncAuditDaemon {
        pub fn new(config: super::DaemonConfig) -> Result<Self, DaemonError> {
            Ok(Self {
                config,
                running: false,
                event_sender: None,
            })
        }

        pub async fn start(&mut self) -> Result<(), DaemonError> {
            if self.running {
                return Ok(());
            }

            // Create socket directory
            if let Some(parent) = Path::new(&self.config.socket_path).parent() {
                tokio::fs::create_dir_all(parent).await?;
            }

            // Remove existing socket
            let _ = tokio::fs::remove_file(&self.config.socket_path).await;

            // Create Unix domain socket
            let listener = UnixListener::bind(&self.config.socket_path)?;

            let (tx, mut rx) = mpsc::channel(1000);
            self.event_sender = Some(tx);

            // Start event processor
            let config = self.config.clone();
            tokio::spawn(async move {
                Self::process_events(&mut rx, config).await;
            });

            // Start accept loop
            tokio::spawn(async move {
                Self::accept_loop(listener, tx).await;
            });

            self.running = true;
            Ok(())
        }

        pub async fn stop(&mut self) {
            self.running = false;
            let _ = tokio::fs::remove_file(&self.config.socket_path).await;
        }

        async fn accept_loop(listener: UnixListener, sender: mpsc::Sender<AuditRecord>) {
            while let Ok((stream, _)) = listener.accept().await {
                let sender = sender.clone();
                tokio::spawn(async move {
                    Self::handle_connection(stream, sender).await;
                });
            }
        }

        async fn handle_connection(mut stream: tokio::net::UnixStream, sender: mpsc::Sender<AuditRecord>) {
            let mut buf = vec![0u8; 8192];
            loop {
                match stream.read(&mut buf).await {
                    Ok(0) => break,
                    Ok(n) => {
                        if let Ok(record) = Self::parse_record(&buf[..n]) {
                            let _ = sender.send(record).await;
                        }
                    }
                    Err(e) => {
                        tracing::error!("Read error: {}", e);
                        break;
                    }
                }
            }
        }

        async fn process_events(rx: &mut mpsc::Receiver<AuditRecord>, config: super::DaemonConfig) {
            let mut log_file = if let Some(path) = config.log_file {
                Some(tokio::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&path)
                    .await
                    .ok())
            } else {
                None
            };

            while let Some(event) = rx.recv().await {
                if let Some(file) = &mut log_file {
                    let line = match config.log_format {
                        LogFormat::Json => serde_json::to_string(&event).unwrap(),
                        LogFormat::Text => format!("{} type={} pid={} uid={} comm={} exe={}\n",
                            event.timestamp, event.event_type as u16, event.pid, event.uid, event.comm, event.exe),
                        _ => format!("{:?}\n", event),
                    };
                    let _ = file.write_all(line.as_bytes()).await;
                }
            }
        }

        fn parse_record(data: &[u8]) -> Result<AuditRecord, DaemonError> {
            let json_str = std::str::from_utf8(data).map_err(|_| DaemonError::ConfigError("invalid UTF-8".to_string()))?;
            serde_json::from_str(json_str).map_err(|e| DaemonError::ConfigError(format!("JSON parse error: {}", e)))
        }
    }
}

/// Client for sending audit events to daemon
#[cfg(feature = "std")]
pub struct AuditClient {
    socket_path: String,
}

#[cfg(feature = "std")]
impl AuditClient {
    pub fn new(socket_path: &str) -> Self {
        Self {
            socket_path: socket_path.to_string(),
        }
    }

    pub fn send(&self, record: &AuditRecord) -> Result<(), DaemonError> {
        use std::os::unix::net::UnixStream;
        use std::io::Write;
        
        let mut stream = UnixStream::connect(&self.socket_path)?;
        let data = serde_json::to_vec(record)?;
        stream.write_all(&data)?;
        Ok(())
    }

    pub fn send_event(
        &self,
        event_type: AuditEventType,
        comm: &str,
        exe: &str,
        result: AuditResult,
        fields: BTreeMap<String, String>,
    ) -> Result<(), DaemonError> {
        let record = AuditRecord {
            event_type,
            timestamp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
            hostname: None,
            pid: std::process::id(),
            ppid: 0,
            uid: 0,
            euid: 0,
            suid: 0,
            fsuid: 0,
            gid: 0,
            egid: 0,
            sgid: 0,
            fsgid: 0,
            loginuid: 0,
            sessionid: 0,
            comm: comm.to_string(),
            exe: exe.to_string(),
            args: Vec::new(),
            env: Vec::new(),
            cwd: "/".to_string(),
            terminal: None,
            tty: None,
            result,
            syscall: None,
            exit_code: None,
            fields,
        };
        self.send(&record)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_daemon_config() {
        let config = super::DaemonConfig::default();
        assert!(config.enabled);
        assert_eq!(config.log_format, LogFormat::Json);
        assert_eq!(config.max_log_size, 100 * 1024 * 1024);
    }

    #[test]
    fn test_log_writer() {
        // Test would require temp directory
    }

    #[test]
    fn test_audit_client() {
        // Test would require running daemon
    }
}