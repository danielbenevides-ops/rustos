use anyhow::{Context, Result};
use std::fs;
use std::path::PathBuf;

pub struct RulesetManager;

impl RulesetManager {
    pub fn new() -> Self {
        Self
    }

    fn ruleset_dir(&self) -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("rustos-admin")
            .join("firewall")
            .join("rulesets")
    }

    pub fn save_ruleset(&self, file: &str) -> Result<()> {
        let ruleset_dir = self.ruleset_dir();
        fs::create_dir_all(&ruleset_dir)?;
        
        let file_path = ruleset_dir.join(file);
        
        // Get current ruleset
        let output = std::process::Command::new("nft")
            .args(["list", "ruleset"])
            .output()
            .context("Failed to run nft list ruleset")?;

        if !output.status.success() {
            anyhow::bail!("nft list ruleset failed: {}", String::from_utf8_lossy(&output.stderr));
        }

        let ruleset = String::from_utf8_lossy(&output.stdout);
        fs::write(&file_path, ruleset.to_string())
            .context("Failed to write ruleset file")?;

        println!("Ruleset saved to {}", file_path.display());
        Ok(())
    }

    pub fn load_ruleset(&self, file: &str) -> Result<()> {
        let ruleset_dir = self.ruleset_dir();
        let file_path = ruleset_dir.join(file);
        
        if !file_path.exists() {
            anyhow::bail!("Ruleset file not found: {}", file_path.display());
        }

        let content = fs::read_to_string(&file_path)
            .context("Failed to read ruleset file")?;

        // Apply ruleset
        let mut cmd = std::process::Command::new("nft")
            .args(["-f", "-"])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .context("Failed to run nft -f")?;

        if let Some(mut stdin) = cmd.stdin.take() {
            use std::io::Write;
            stdin.write_all(content.as_bytes())?;
        }

        let status = cmd.wait()?;
        if !status.success() {
            anyhow::bail!("nft -f failed to apply ruleset");
        }

        println!("Ruleset loaded from {}", file_path.display());
        Ok(())
    }

    pub fn list_rulesets(&self) -> Result<Vec<String>> {
        let ruleset_dir = self.ruleset_dir();
        
        if !ruleset_dir.exists() {
            return Ok(Vec::new());
        }

        let mut rulesets = Vec::new();
        for entry in fs::read_dir(&ruleset_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_file() {
                if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                    rulesets.push(name.to_string());
                }
            }
        }

        rulesets.sort();
        Ok(rulesets)
    }

    pub fn show_ruleset(&self, file: &str) -> Result<String> {
        let ruleset_dir = self.ruleset_dir();
        let file_path = ruleset_dir.join(file);
        
        if !file_path.exists() {
            anyhow::bail!("Ruleset file not found: {}", file_path.display());
        }

        let content = fs::read_to_string(&file_path)
            .context("Failed to read ruleset file")?;

        Ok(content)
    }

    pub fn delete_ruleset(&self, file: &str) -> Result<()> {
        let ruleset_dir = self.ruleset_dir();
        let file_path = ruleset_dir.join(file);
        
        if !file_path.exists() {
            anyhow::bail!("Ruleset file not found: {}", file_path.display());
        }

        fs::remove_file(&file_path)
            .context("Failed to delete ruleset file")?;

        println!("Ruleset deleted: {}", file_path.display());
        Ok(())
    }
}

use dirs;