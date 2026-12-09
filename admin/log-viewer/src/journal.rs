use anyhow::{Context, Result};
use std::process::Command;
use tokio::process::Command as AsyncCommand;
use tokio::io::{AsyncBufReadExt, BufReader};

pub struct JournalManager;

impl JournalManager {
    pub fn new() -> Self {
        Self
    }

    pub fn show_logs(&self, unit: Option<&str>, since: Option<&str>, until: Option<&str>, priority: Option<&str>, lines: usize) -> Result<String> {
        let mut args = vec!["journalctl", "--no-pager"];
        
        if let Some(u) = unit {
            args.extend(["-u", u]);
        }
        
        if let Some(s) = since {
            args.extend(["--since", s]);
        }
        
        if let Some(u) = until {
            args.extend(["--until", u]);
        }
        
        if let Some(p) = priority {
            args.extend(["-p", p]);
        }
        
        if lines > 0 {
            args.extend(["-n", &lines.to_string()]);
        }

        let output = Command::new(args[0])
            .args(&args[1..])
            .output()
            .context("Failed to run journalctl")?;

        if !output.status.success() {
            anyhow::bail!("journalctl failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }

    pub async fn follow_logs(&self, unit: Option<&str>) -> Result<()> {
        let mut cmd = AsyncCommand::new("journalctl");
        cmd.arg("-f").arg("--no-pager");
        
        if let Some(u) = unit {
            cmd.args(["-u", u]);
        }

        let mut child = cmd
            .stdout(std::process::Stdio::piped())
            .spawn()
            .context("Failed to run journalctl -f")?;

        if let Some(stdout) = child.stdout.take() {
            let reader = BufReader::new(stdout);
            let mut lines = reader.lines();

            while let Some(line) = lines.next_line().await? {
                println!("{}", line);
            }
        }

        Ok(())
    }

    pub fn list_units(&self) -> Result<Vec<String>> {
        let output = Command::new("journalctl")
            .args(["--list-units", "--no-pager"])
            .output()
            .context("Failed to run journalctl --list-units")?;

        if !output.status.success() {
            anyhow::bail!("journalctl --list-units failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut units = Vec::new();

        for line in stdout.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 1 && !parts[0].starts_with("UNIT") {
                units.push(parts[0].to_string());
            }
        }

        units.sort();
        units.dedup();
        Ok(units)
    }

    pub fn get_disk_usage(&self) -> Result<String> {
        let output = Command::new("journalctl")
            .args(["--disk-usage"])
            .output()
            .context("Failed to run journalctl --disk-usage")?;

        if !output.status.success() {
            anyhow::bail!("journalctl --disk-usage failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }

    pub fn vacuum(&self, size: Option<&str>, time: Option<&str>) -> Result<()> {
        let mut args = vec!["journalctl", "--vacuum"];
        
        if let Some(s) = size {
            args.extend(["--size", s]);
        }
        
        if let Some(t) = time {
            args.extend(["--time", t]);
        }

        let output = Command::new(args[0])
            .args(&args[1..])
            .output()
            .context("Failed to run journalctl --vacuum")?;

        if !output.status.success() {
            anyhow::bail!("journalctl --vacuum failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        println!("Journal vacuumed");
        Ok(())
    }
}