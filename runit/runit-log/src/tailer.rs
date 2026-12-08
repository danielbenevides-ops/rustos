//! Log tailer for real-time log following

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::fs;
use tokio::io::{AsyncBufReadExt, AsyncSeekExt, BufReader};
use tokio::sync::{mpsc, RwLock};
use tokio::time::interval;
use tracing::{debug, error, info, warn};
use runit_core::{Error, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Log entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEntry {
    /// Line number
    pub line: u64,
    /// Timestamp
    pub timestamp: DateTime<Utc>,
    /// Log level (if parsed)
    pub level: Option<String>,
    /// Service name
    pub service: String,
    /// Raw log line
    pub message: String,
    /// Parsed fields (if structured)
    pub fields: Option<serde_json::Value>,
}

/// Tail configuration
#[derive(Debug, Clone)]
pub struct TailConfig {
    /// Number of lines to show initially
    pub initial_lines: usize,
    /// Follow mode (wait for new lines)
    pub follow: bool,
    /// Poll interval for follow mode
    pub poll_interval: Duration,
    /// Read from end of file
    pub from_end: bool,
    /// Filter pattern
    pub filter: Option<String>,
    /// Include timestamps
    pub timestamps: bool,
    /// Maximum line length
    pub max_line_length: usize,
}

impl Default for TailConfig {
    fn default() -> Self {
        Self {
            initial_lines: 100,
            follow: true,
            poll_interval: Duration::from_millis(500),
            from_end: true,
            filter: None,
            timestamps: true,
            max_line_length: 1024 * 1024, // 1MB
        }
    }
}

/// Log tailer
pub struct LogTailer {
    path: PathBuf,
    config: TailConfig,
    position: Arc<RwLock<u64>>,
    line_count: Arc<RwLock<u64>>,
    running: Arc<RwLock<bool>>,
    shutdown_tx: Option<mpsc::Sender<()>>,
    event_tx: mpsc::Sender<LogEntry>,
}

impl LogTailer {
    /// Create a new log tailer
    pub fn new(path: PathBuf, config: TailConfig) -> Self {
        let (event_tx, _) = mpsc::channel(1000);
        Self {
            path,
            config,
            position: Arc::new(RwLock::new(0)),
            line_count: Arc::new(RwLock::new(0)),
            running: Arc::new(RwLock::new(false)),
            shutdown_tx: None,
            event_tx,
        }
    }

    /// Get event receiver
    pub fn events(&self) -> mpsc::Receiver<LogEntry> {
        self.event_tx.subscribe()
    }

    /// Start tailing
    pub async fn start(&mut self) -> Result<()> {
        let mut running = self.running.write().await;
        if *running {
            return Ok(());
        }
        *running = true;

        // Read initial lines
        self.read_initial().await?;

        let (shutdown_tx, mut shutdown_rx) = mpsc::channel(1);
        self.shutdown_tx = Some(shutdown_tx);

        if self.config.follow {
            let path = self.path.clone();
            let config = self.config.clone();
            let position = self.position.clone();
            let line_count = self.line_count.clone();
            let running = self.running.clone();
            let event_tx = self.event_tx.clone();

            tokio::spawn(async move {
                let mut poll_interval = interval(config.poll_interval);
                
                loop {
                    tokio::select! {
                        _ = poll_interval.tick() => {
                            if !*running.read().await {
                                break;
                            }
                            if let Err(e) = Self::read_new_lines(
                                &path,
                                &config,
                                &position,
                                &line_count,
                                &event_tx,
                            ).await {
                                error!("Tail read error: {}", e);
                            }
                        }
                        _ = shutdown_rx.recv() => {
                            break;
                        }
                    }
                }
            });
        }

        Ok(())
    }

    /// Stop tailing
    pub async fn stop(&mut self) -> Result<()> {
        let mut running = self.running.write().await;
        *running = false;
        
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(()).await;
        }
        Ok(())
    }

    /// Read initial lines
    async fn read_initial(&self) -> Result<()> {
        if !self.path.exists() {
            return Ok(());
        }

        let file = fs::File::open(&self.path).await?;
        let metadata = file.metadata().await?;
        let file_size = metadata.len();

        if self.config.from_end && file_size > 0 {
            // Seek to near end and read last N lines
            let mut reader = BufReader::new(file);
            let mut position = file_size;
            let mut lines = Vec::new();
            let mut buffer = Vec::new();

            // Read backwards to find lines
            const CHUNK_SIZE: u64 = 8192;
            while lines.len() < self.config.initial_lines && position > 0 {
                let read_size = CHUNK_SIZE.min(position);
                position -= read_size;
                
                reader.seek(std::io::SeekFrom::Start(position)).await?;
                buffer.clear();
                reader.read_buf(&mut buffer).await?;
                
                let text = String::from_utf8_lossy(&buffer);
                for line in text.lines().rev() {
                    if !line.is_empty() {
                        lines.push(line.to_string());
                        if lines.len() >= self.config.initial_lines {
                            break;
                        }
                    }
                }
            }

            lines.reverse();
            for line in lines {
                self.emit_line(line).await?;
            }

            *self.position.write().await = file_size;
        } else {
            // Read from beginning
            let mut reader = BufReader::new(file);
            let mut line = String::new();
            let mut count = 0;
            
            while count < self.config.initial_lines {
                line.clear();
                let bytes = reader.read_line(&mut line).await?;
                if bytes == 0 {
                    break;
                }
                self.emit_line(line.trim_end().to_string()).await?;
                count += 1;
            }

            *self.position.write().await = reader.stream_position().await?;
        }

        Ok(())
    }

    /// Read new lines from file
    async fn read_new_lines(
        path: &Path,
        config: &TailConfig,
        position: &Arc<RwLock<u64>>,
        line_count: &Arc<RwLock<u64>>,
        event_tx: &mpsc::Sender<LogEntry>,
    ) -> Result<()> {
        if !path.exists() {
            return Ok(());
        }

        let file = fs::File::open(path).await?;
        let metadata = file.metadata().await?;
        let file_size = metadata.len();

        let mut pos = *position.read().await;
        
        if file_size < pos {
            // File was rotated/truncated
            pos = 0;
        } else if file_size == pos {
            // No new data
            return Ok(());
        }

        let mut reader = BufReader::new(file);
        reader.seek(std::io::SeekFrom::Start(pos)).await?;

        let mut line = String::new();
        loop {
            line.clear();
            let bytes = reader.read_line(&mut line).await?;
            if bytes == 0 {
                break;
            }

            let trimmed = line.trim_end();
            if !trimmed.is_empty() || config.filter.is_none() {
                if config.filter.as_ref().map_or(true, |f| trimmed.contains(f)) {
                    let entry = LogEntry {
                        line: *line_count.read().await + 1,
                        timestamp: Utc::now(),
                        level: Self::detect_level(trimmed),
                        service: path.parent()
                            .and_then(|p| p.file_name())
                            .and_then(|n| n.to_str())
                            .unwrap_or("unknown")
                            .to_string(),
                        message: trimmed.to_string(),
                        fields: None,
                    };
                    
                    let _ = event_tx.send(entry).await;
                    *line_count.write().await += 1;
                }
            }
        }

        *position.write().await = reader.stream_position().await?;
        Ok(())
    }

    /// Emit a log line
    async fn emit_line(&self, line: String) -> Result<()> {
        if let Some(filter) = &self.config.filter {
            if !line.contains(filter) {
                return Ok(());
            }
        }

        let entry = LogEntry {
            line: *self.line_count.read().await + 1,
            timestamp: Utc::now(),
            level: Self::detect_level(&line),
            service: self.path.parent()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .unwrap_or("unknown")
                .to_string(),
            message: line,
            fields: None,
        };

        let _ = self.event_tx.send(entry).await;
        *self.line_count.write().await += 1;
        Ok(())
    }

    /// Detect log level from line
    fn detect_level(line: &str) -> Option<String> {
        let line_lower = line.to_lowercase();
        if line_lower.contains("error") || line_lower.contains("err ") || line_lower.contains("fatal") {
            Some("error".to_string())
        } else if line_lower.contains("warn") {
            Some("warn".to_string())
        } else if line_lower.contains("info") {
            Some("info".to_string())
        } else if line_lower.contains("debug") {
            Some("debug".to_string())
        } else if line_lower.contains("trace") {
            Some("trace".to_string())
        } else {
            None
        }
    }

    /// Get current position
    pub async fn position(&self) -> u64 {
        *self.position.read().await
    }

    /// Get line count
    pub async fn line_count(&self) -> u64 {
        *self.line_count.read().await
    }

    /// Seek to position
    pub async fn seek(&self, pos: u64) -> Result<()> {
        *self.position.write().await = pos;
        Ok(())
    }

    /// Get file size
    pub async fn file_size(&self) -> Result<u64> {
        if self.path.exists() {
            let metadata = fs::metadata(&self.path).await?;
            Ok(metadata.len())
        } else {
            Ok(0)
        }
    }
}

/// Multi-file tailer
pub struct MultiTailer {
    tailers: Arc<RwLock<std::collections::HashMap<String, Arc<LogTailer>>>>,
    event_tx: mpsc::Sender<LogEntry>,
}

impl MultiTailer {
    /// Create a new multi-tailer
    pub fn new() -> Self {
        let (event_tx, _) = mpsc::channel(10000);
        Self {
            tailers: Arc::new(RwLock::new(std::collections::HashMap::new())),
            event_tx,
        }
    }

    /// Get event receiver
    pub fn events(&self) -> mpsc::Receiver<LogEntry> {
        self.event_tx.subscribe()
    }

    /// Add a log file to tail
    pub async fn add(&self, name: String, path: PathBuf, config: TailConfig) -> Result<()> {
        let mut tailers = self.tailers.write().await;
        if tailers.contains_key(&name) {
            return Err(Error::Other(format!("Tailer {} already exists", name)));
        }

        let mut tailer = LogTailer::new(path, config);
        tailer.start().await?;
        
        let tailer = Arc::new(tailer);
        tailers.insert(name, tailer);
        Ok(())
    }

    /// Remove a tailer
    pub async fn remove(&self, name: &str) -> Result<()> {
        let mut tailers = self.tailers.write().await;
        if let Some(tailer) = tailers.remove(name) {
            // Would need interior mutability to stop
        }
        Ok(())
    }

    /// Get a tailer
    pub async fn get(&self, name: &str) -> Option<Arc<LogTailer>> {
        self.tailers.read().await.get(name).cloned()
    }

    /// List all tailers
    pub async fn list(&self) -> Vec<String> {
        self.tailers.read().await.keys().cloned().collect()
    }
}

/// Structured log parser
pub mod parser {
    use super::*;
    use serde_json::Value;

    /// Parse structured log line
    pub fn parse_json(line: &str) -> Result<(String, Option<Value>)> {
        if let Ok(value) = serde_json::from_str::<Value>(line) {
            let message = value.get("message")
                .or_else(|| value.get("msg"))
                .or_else(|| value.get("text"))
                .and_then(|v| v.as_str())
                .unwrap_or(line)
                .to_string();
            Ok((message, Some(value)))
        } else {
            Ok((line.to_string(), None))
        }
    }

    /// Parse syslog format
    pub fn parse_syslog(line: &str) -> Result<(String, Option<Value>)> {
        // <priority>timestamp hostname tag[pid]: message
        if let Some(start) = line.find('>') {
            let priority = &line[1..start];
            let rest = &line[start+1..].trim_start();
            
            // Try to parse timestamp
            let parts: Vec<&str> = rest.splitn(3, ' ').collect();
            if parts.len() >= 3 {
                let timestamp = parts[0];
                let hostname = parts[1];
                let message = parts[2];
                
                let mut fields = serde_json::Map::new();
                fields.insert("priority".to_string(), Value::String(priority.to_string()));
                fields.insert("timestamp".to_string(), Value::String(timestamp.to_string()));
                fields.insert("hostname".to_string(), Value::String(hostname.to_string()));
                
                return Ok((message.to_string(), Some(Value::Object(fields))));
            }
        }
        Ok((line.to_string(), None))
    }

    /// Parse common log format
    pub fn parse_common(line: &str) -> Result<(String, Option<Value>)> {
        // Try JSON first
        if line.starts_with('{') {
            return parse_json(line);
        }
        // Try syslog
        if line.starts_with('<') {
            return parse_syslog(line);
        }
        Ok((line.to_string(), None))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_log_tailer() {
        let dir = tempdir().unwrap();
        let log_path = dir.path().join("test.log");
        
        // Write initial content
        tokio::fs::write(&log_path, "line 1\nline 2\nline 3\n").await.unwrap();
        
        let config = TailConfig {
            initial_lines: 2,
            follow: false,
            ..Default::default()
        };
        
        let mut tailer = LogTailer::new(log_path.clone(), config);
        tailer.start().await.unwrap();
        
        let mut events = tailer.events();
        let mut count = 0;
        while let Some(event) = events.recv().await {
            count += 1;
            assert!(event.message.starts_with("line"));
        }
        
        assert_eq!(count, 2); // Only initial_lines
    }

    #[tokio::test]
    async fn test_log_tailer_follow() {
        let dir = tempdir().unwrap();
        let log_path = dir.path().join("test.log");
        
        tokio::fs::write(&log_path, "initial\n").await.unwrap();
        
        let config = TailConfig {
            initial_lines: 1,
            follow: true,
            poll_interval: std::time::Duration::from_millis(100),
            ..Default::default()
        };
        
        let mut tailer = LogTailer::new(log_path.clone(), config);
        tailer.start().await.unwrap();
        
        let mut events = tailer.events();
        
        // Read initial
        let _ = events.recv().await;
        
        // Write more
        tokio::fs::write(&log_path, "initial\nnew line\n").await.unwrap();
        
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        
        // Should receive new line
        let event = tokio::time::timeout(
            std::time::Duration::from_secs(1),
            events.recv()
        ).await.unwrap().unwrap();
        
        assert_eq!(event.message, "new line");
        
        tailer.stop().await.unwrap();
    }

    #[tokio::test]
    async fn test_parser() {
        let (msg, fields) = parser::parse_json(r#"{"message":"hello","level":"info"}"#).unwrap();
        assert_eq!(msg, "hello");
        assert!(fields.is_some());
        
        let (msg, fields) = parser::parse_json("plain text").unwrap();
        assert_eq!(msg, "plain text");
        assert!(fields.is_none());
    }
}