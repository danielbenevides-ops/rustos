use anyhow::{Context, Result};
use std::fs;
use std::process::Command;
use tokio::fs as async_fs;
use tokio::io::{AsyncBufReadExt, BufReader};

pub struct AuditManager;

impl AuditManager {
    pub fn new() -> Self {
        Self
    }

    pub fn show_logs(&self, lines: usize) -> Result<String> {
        let log_path = Path::new("/var/log/audit/audit.log");
        
        if !log_path.exists() {
            anyhow::bail!("Audit log not found at {}", log_path.display());
        }

        let content = fs::read_to_string(log_path)?;
        let log_lines: Vec<&str> = content.lines().collect();
        
        let start = if log_lines.len() > lines {
            log_lines.len() - lines
        } else {
            0
        };

        Ok(log_lines[start..].join("\n"))
    }

    pub async fn follow_logs(&self) -> Result<()> {
        let log_path = Path::new("/var/log/audit/audit.log");
        
        if !log_path.exists() {
            anyhow::bail!("Audit log not found at {}", log_path.display());
        }

        let file = async_fs::File::open(log_path).await?;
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

    pub fn search(&self, pattern: &str) -> Result<Vec<String>> {
        let log_path = Path::new("/var/log/audit/audit.log");
        
        if !log_path.exists() {
            anyhow::bail!("Audit log not found at {}", log_path.display());
        }

        let content = fs::read_to_string(log_path)?;
        let regex = regex::Regex::new(pattern)?;
        let mut results = Vec::new();

        for line in content.lines() {
            if regex.is_match(line) {
                results.push(line.to_string());
            }
        }

        Ok(results)
    }

    pub fn get_rules(&self) -> Result<String> {
        let output = Command::new("auditctl")
            .args(["-l"])
            .output()
            .context("Failed to run auditctl -l")?;

        if !output.status.success() {
            anyhow::bail!("auditctl -l failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }

    pub fn get_status(&self) -> Result<String> {
        let output = Command::new("auditctl")
            .args(["-s"])
            .output()
            .context("Failed to run auditctl -s")?;

        if !output.status.success() {
            anyhow::bail!("auditctl -s failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }
}

use std::path::Path;
use regex;