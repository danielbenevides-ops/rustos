use anyhow::{Context, Result};
use std::process::Command;
use tokio::process::Command as AsyncCommand;
use tokio::io::{AsyncBufReadExt, BufReader};

pub struct DmesgManager;

impl DmesgManager {
    pub fn new() -> Self {
        Self
    }

    pub fn show_logs(&self, follow: bool, level: Option<&str>, lines: usize) -> Result<String> {
        let mut args = vec!["dmesg"];
        
        if follow {
            args.push("-w");
        }
        
        if let Some(lvl) = level {
            args.extend(["-l", lvl]);
        }
        
        if lines > 0 {
            args.extend(["-n", &lines.to_string()]);
        }

        let output = Command::new(args[0])
            .args(&args[1..])
            .output()
            .context("Failed to run dmesg")?;

        if !output.status.success() && !follow {
            anyhow::bail!("dmesg failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }

    pub async fn follow_logs(&self, level: Option<&str>) -> Result<()> {
        let mut cmd = AsyncCommand::new("dmesg");
        cmd.arg("-w");
        
        if let Some(lvl) = level {
            cmd.args(["-l", lvl]);
        }

        let mut child = cmd
            .stdout(std::process::Stdio::piped())
            .spawn()
            .context("Failed to run dmesg -w")?;

        if let Some(stdout) = child.stdout.take() {
            let reader = BufReader::new(stdout);
            let mut lines = reader.lines();

            while let Some(line) = lines.next_line().await? {
                println!("{}", line);
            }
        }

        Ok(())
    }

    pub fn clear(&self) -> Result<()> {
        let output = Command::new("dmesg")
            .args(["-c"])
            .output()
            .context("Failed to run dmesg -c")?;

        if !output.status.success() {
            anyhow::bail!("dmesg -c failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        println!("dmesg cleared");
        Ok(())
    }

    pub fn get_facilities(&self) -> Result<Vec<String>> {
        // Standard dmesg facilities
        Ok(vec![
            "kern".to_string(),
            "user".to_string(),
            "mail".to_string(),
            "daemon".to_string(),
            "auth".to_string(),
            "syslog".to_string(),
            "lpr".to_string(),
            "news".to_string(),
        ])
    }

    pub fn search(&self, pattern: &str) -> Result<Vec<String>> {
        let output = Command::new("dmesg")
            .output()
            .context("Failed to run dmesg")?;

        if !output.status.success() {
            anyhow::bail!("dmesg failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let regex = regex::Regex::new(pattern)?;
        let mut results = Vec::new();

        for line in stdout.lines() {
            if regex.is_match(line) {
                results.push(line.to_string());
            }
        }

        Ok(results)
    }
}

use regex;