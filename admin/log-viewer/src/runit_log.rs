use anyhow::{Context, Result};
use std::fs;
use std::path::Path;
use tokio::fs as async_fs;
use tokio::io::{AsyncBufReadExt, BufReader};

pub struct RunitLogManager;

impl RunitLogManager {
    pub fn new() -> Self {
        Self
    }

    pub fn list_services(&self) -> Result<Vec<String>> {
        let run_dir = Path::new("/run/runit");
        if !run_dir.exists() {
            return Ok(Vec::new());
        }

        let mut services = Vec::new();
        for entry in fs::read_dir(run_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_dir() {
                let log_dir = path.join("log");
                if log_dir.exists() {
                    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                        services.push(name.to_string());
                    }
                }
            }
        }

        services.sort();
        Ok(services)
    }

    pub fn show_logs(&self, service: &str, lines: usize) -> Result<String> {
        let log_path = Path::new("/run/runit").join(service).join("log").join("current");
        
        if !log_path.exists() {
            anyhow::bail!("Log file not found for service '{}'", service);
        }

        let content = fs::read_to_string(&log_path)?;
        let log_lines: Vec<&str> = content.lines().collect();
        
        let start = if log_lines.len() > lines {
            log_lines.len() - lines
        } else {
            0
        };

        Ok(log_lines[start..].join("\n"))
    }

    pub async fn follow_logs(&self, service: &str) -> Result<()> {
        let log_path = Path::new("/run/runit").join(service).join("log").join("current");
        
        if !log_path.exists() {
            anyhow::bail!("Log file not found for service '{}'", service);
        }

        let file = async_fs::File::open(&log_path).await?;
        let reader = BufReader::new(file);
        let mut lines = reader.lines();

        // Print existing lines
        while let Some(line) = lines.next_line().await? {
            println!("{}", line);
        }

        // Follow new lines
        loop {
            if let Some(line) = lines.next_line().await? {
                println!("{}", line);
            }
            tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
        }
    }

    pub fn search_logs(&self, service: &str, pattern: &str) -> Result<Vec<String>> {
        let log_path = Path::new("/run/runit").join(service).join("log").join("current");
        
        if !log_path.exists() {
            anyhow::bail!("Log file not found for service '{}'", service);
        }

        let content = fs::read_to_string(&log_path)?;
        let regex = regex::Regex::new(pattern)?;
        let mut results = Vec::new();

        for line in content.lines() {
            if regex.is_match(line) {
                results.push(line.to_string());
            }
        }

        Ok(results)
    }
}

use regex;