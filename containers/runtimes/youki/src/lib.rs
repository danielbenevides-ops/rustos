//! youki OCI Runtime Integration
//! Modern OCI runtime written in Rust

pub mod config;
pub mod runtime;
pub mod runit_integration;

use std::path::PathBuf;
use anyhow::Result;
use tracing::info;

/// youki configuration
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct YoukiConfig {
    pub binary_path: String,
    pub root: String,
    pub systemd_cgroup: bool,
    pub rootless: bool,
    pub cgroup_manager: String,
}

impl Default for YoukiConfig {
    fn default() -> Self {
        Self {
            binary_path: "/usr/bin/youki".to_string(),
            root: "/run/user/1000/youki".to_string(),
            systemd_cgroup: false,
            rootless: true,
            cgroup_manager: "cgroupfs".to_string(),
        }
    }
}

/// youki runtime manager
pub struct YoukiRuntime {
    config: YoukiConfig,
}

impl YoukiRuntime {
    pub fn new(config: YoukiConfig) -> Result<Self> {
        // Verify youki binary exists
        if !PathBuf::from(&config.binary_path).exists() {
            return Err(anyhow::anyhow!("youki binary not found at {}", config.binary_path));
        }

        // Create root directory
        std::fs::create_dir_all(&config.root)
            .context("Failed to create youki root directory")?;

        Ok(Self { config })
    }

    /// Create a container
    pub async fn create(&self, container_id: &str, bundle_path: &PathBuf) -> Result<()> {
        info!("Creating container {} with youki", container_id);

        let mut cmd = tokio::process::Command::new(&self.config.binary_path);
        cmd.arg("create")
            .arg("--bundle")
            .arg(bundle_path)
            .arg("--pid-file")
            .arg(format!("/run/youki/{}.pid", container_id))
            .arg("--console-socket")
            .arg(format!("/run/youki/{}.console", container_id));

        if self.config.systemd_cgroup {
            cmd.arg("--systemd-cgroup");
        }

        if self.config.rootless {
            cmd.arg("--rootless");
        }

        cmd.arg(container_id);

        let output = cmd.output().await?;
        
        if !output.status.success() {
            return Err(anyhow::anyhow!(
                "youki create failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }

        info!("Container {} created", container_id);
        Ok(())
    }

    /// Start a container
    pub async fn start(&self, container_id: &str) -> Result<()> {
        info!("Starting container {} with youki", container_id);

        let mut cmd = tokio::process::Command::new(&self.config.binary_path);
        cmd.arg("start")
            .arg("--pid-file")
            .arg(format!("/run/youki/{}.pid", container_id))
            .arg(container_id);

        let output = cmd.output().await?;
        
        if !output.status.success() {
            return Err(anyhow::anyhow!(
                "youki start failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }

        info!("Container {} started", container_id);
        Ok(())
    }

    /// Run a container (create + start)
    pub async fn run(&self, container_id: &str, bundle_path: &PathBuf) -> Result<()> {
        info!("Running container {} with youki", container_id);

        let mut cmd = tokio::process::Command::new(&self.config.binary_path);
        cmd.arg("run")
            .arg("--bundle")
            .arg(bundle_path)
            .arg("--pid-file")
            .arg(format!("/run/youki/{}.pid", container_id))
            .arg("--console-socket")
            .arg(format!("/run/youki/{}.console", container_id));

        if self.config.systemd_cgroup {
            cmd.arg("--systemd-cgroup");
        }

        if self.config.rootless {
            cmd.arg("--rootless");
        }

        cmd.arg(container_id);

        let output = cmd.output().await?;
        
        if !output.status.success() {
            return Err(anyhow::anyhow!(
                "youki run failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }

        info!("Container {} finished", container_id);
        Ok(())
    }

    /// Kill a container
    pub async fn kill(&self, container_id: &str, signal: i32) -> Result<()> {
        info!("Killing container {} with signal {}", container_id, signal);

        let mut cmd = tokio::process::Command::new(&self.config.binary_path);
        cmd.arg("kill")
            .arg(container_id)
            .arg(signal.to_string());

        let output = cmd.output().await?;
        
        if !output.status.success() {
            return Err(anyhow::anyhow!(
                "youki kill failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }

        Ok(())
    }

    /// Delete a container
    pub async fn delete(&self, container_id: &str, force: bool) -> Result<()> {
        info!("Deleting container {} (force: {})", container_id, force);

        let mut cmd = tokio::process::Command::new(&self.config.binary_path);
        cmd.arg("delete");

        if force {
            cmd.arg("--force");
        }

        cmd.arg(container_id);

        let output = cmd.output().await?;
        
        if !output.status.success() {
            return Err(anyhow::anyhow!(
                "youki delete failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }

        // Cleanup pid and console files
        let _ = std::fs::remove_file(format!("/run/youki/{}.pid", container_id));
        let _ = std::fs::remove_file(format!("/run/youki/{}.console", container_id));

        info!("Container {} deleted", container_id);
        Ok(())
    }

    /// List containers
    pub async fn list(&self) -> Result<Vec<String>> {
        let output = tokio::process::Command::new(&self.config.binary_path)
            .arg("list")
            .arg("--quiet")
            .output()
            .await?;

        if !output.status.success() {
            return Err(anyhow::anyhow!(
                "youki list failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }

        let containers = String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(|s| s.to_string())
            .collect();

        Ok(containers)
    }

    /// Get container state
    pub async fn state(&self, container_id: &str) -> Result<ContainerState> {
        let output = tokio::process::Command::new(&self.config.binary_path)
            .arg("state")
            .arg(container_id)
            .output()
            .await?;

        if !output.status.success() {
            return Err(anyhow::anyhow!(
                "youki state failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }

        let state: ContainerState = serde_json::from_slice(&output.stdout)?;
        Ok(state)
    }

    /// Generate runit service
    pub fn generate_runit_service(&self) -> runit_integration::RunitService {
        runit_integration::create_youki_service(&self.config)
    }
}

/// Container state from youki
#[derive(Debug, Clone, serde::Deserialize)]
pub struct ContainerState {
    pub id: String,
    pub status: String,
    pub pid: Option<u32>,
    pub bundle: String,
    pub rootfs: String,
    pub created: String,
    pub owner: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = YoukiConfig::default();
        assert_eq!(config.binary_path, "/usr/bin/youki");
        assert!(config.rootless);
        assert!(!config.systemd_cgroup);
    }
}