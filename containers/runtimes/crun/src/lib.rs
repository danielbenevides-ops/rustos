//! crun OCI Runtime Integration
//! Fast, lightweight OCI runtime written in C

pub mod config;
pub mod runtime;
pub mod runit_integration;

use std::path::PathBuf;
use anyhow::Result;
use tracing::info;

/// crun configuration
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct CrunConfig {
    pub binary_path: String,
    pub root: String,
    pub systemd_cgroup: bool,
    pub no_new_keyring: bool,
    pub rootless: bool,
    pub cgroup_manager: String,
}

impl Default for CrunConfig {
    fn default() -> Self {
        Self {
            binary_path: "/usr/bin/crun".to_string(),
            root: "/run/user/1000/crun".to_string(),
            systemd_cgroup: false,
            no_new_keyring: true,
            rootless: true,
            cgroup_manager: "cgroupfs".to_string(),
        }
    }
}

/// crun runtime manager
pub struct CrunRuntime {
    config: CrunConfig,
}

impl CrunRuntime {
    pub fn new(config: CrunConfig) -> Result<Self> {
        // Verify crun binary exists
        if !PathBuf::from(&config.binary_path).exists() {
            return Err(anyhow::anyhow!("crun binary not found at {}", config.binary_path));
        }

        // Create root directory
        std::fs::create_dir_all(&config.root)
            .context("Failed to create crun root directory")?;

        Ok(Self { config })
    }

    /// Create a container
    pub async fn create(&self, container_id: &str, bundle_path: &PathBuf) -> Result<()> {
        info!("Creating container {} with crun", container_id);

        let mut cmd = tokio::process::Command::new(&self.config.binary_path);
        cmd.arg("create")
            .arg("--bundle")
            .arg(bundle_path)
            .arg("--pid-file")
            .arg(format!("/run/crun/{}.pid", container_id))
            .arg("--console-socket")
            .arg(format!("/run/crun/{}.console", container_id));

        if self.config.systemd_cgroup {
            cmd.arg("--systemd-cgroup");
        }

        if self.config.no_new_keyring {
            cmd.arg("--no-new-keyring");
        }

        if self.config.rootless {
            cmd.arg("--rootless");
        }

        cmd.arg(container_id);

        let output = cmd.output().await?;
        
        if !output.status.success() {
            return Err(anyhow::anyhow!(
                "crun create failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }

        info!("Container {} created", container_id);
        Ok(())
    }

    /// Start a container
    pub async fn start(&self, container_id: &str) -> Result<()> {
        info!("Starting container {} with crun", container_id);

        let mut cmd = tokio::process::Command::new(&self.config.binary_path);
        cmd.arg("start")
            .arg("--pid-file")
            .arg(format!("/run/crun/{}.pid", container_id))
            .arg(container_id);

        let output = cmd.output().await?;
        
        if !output.status.success() {
            return Err(anyhow::anyhow!(
                "crun start failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }

        info!("Container {} started", container_id);
        Ok(())
    }

    /// Run a container (create + start)
    pub async fn run(&self, container_id: &str, bundle_path: &PathBuf) -> Result<()> {
        info!("Running container {} with crun", container_id);

        let mut cmd = tokio::process::Command::new(&self.config.binary_path);
        cmd.arg("run")
            .arg("--bundle")
            .arg(bundle_path)
            .arg("--pid-file")
            .arg(format!("/run/crun/{}.pid", container_id))
            .arg("--console-socket")
            .arg(format!("/run/crun/{}.console", container_id));

        if self.config.systemd_cgroup {
            cmd.arg("--systemd-cgroup");
        }

        if self.config.no_new_keyring {
            cmd.arg("--no-new-keyring");
        }

        if self.config.rootless {
            cmd.arg("--rootless");
        }

        cmd.arg(container_id);

        let output = cmd.output().await?;
        
        if !output.status.success() {
            return Err(anyhow::anyhow!(
                "crun run failed: {}",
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
                "crun kill failed: {}",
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
                "crun delete failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }

        // Cleanup pid and console files
        let _ = std::fs::remove_file(format!("/run/crun/{}.pid", container_id));
        let _ = std::fs::remove_file(format!("/run/crun/{}.console", container_id));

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
                "crun list failed: {}",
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
                "crun state failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }

        let state: ContainerState = serde_json::from_slice(&output.stdout)?;
        Ok(state)
    }

    /// Generate runit service
    pub fn generate_runit_service(&self) -> runit_integration::RunitService {
        runit_integration::create_crun_service(&self.config)
    }
}

/// Container state from crun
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
        let config = CrunConfig::default();
        assert_eq!(config.binary_path, "/usr/bin/crun");
        assert!(config.rootless);
        assert!(!config.systemd_cgroup);
    }
}