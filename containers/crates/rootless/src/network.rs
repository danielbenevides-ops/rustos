//! Rootless Network Management for Containers

use std::path::PathBuf;
use anyhow::{Result, Context};
use tracing::{info, warn, debug};
use serde::{Deserialize, Serialize};

/// Network configuration
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct NetworkConfig {
    pub backend: NetworkBackend,
    pub cni_config_dir: PathBuf,
    pub cni_bin_dir: PathBuf,
    pub enable_ipv6: bool,
    pub default_network: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub enum NetworkBackend {
    Cni,
    Netavark,
    Pasta,
    Slirp4netns,
}

/// Network manager for rootless containers
pub struct NetworkManager {
    config: NetworkConfig,
}

impl NetworkManager {
    pub fn new(config: &NetworkConfig) -> Result<Self> {
        Ok(Self {
            config: config.clone(),
        })
    }

    /// Setup rootless networking
    pub async fn setup(&self) -> Result<()> {
        info!("Setting up rootless networking with backend: {:?}", self.config.backend);

        // Ensure CNI directories exist
        self.ensure_cni_directories()?;

        // Setup default network
        self.setup_default_network().await?;

        // Configure backend-specific settings
        match self.config.backend {
            NetworkBackend::Cni => self.setup_cni().await?,
            NetworkBackend::Netavark => self.setup_netavark().await?,
            NetworkBackend::Pasta => self.setup_pasta().await?,
            NetworkBackend::Slirp4netns => self.setup_slirp4netns().await?,
        }

        info!("Rootless networking configured");
        Ok(())
    }

    fn ensure_cni_directories(&self) -> Result<()> {
        std::fs::create_dir_all(&self.config.cni_config_dir)
            .context("Failed to create CNI config directory")?;
        std::fs::create_dir_all(&self.config.cni_bin_dir)
            .context("Failed to create CNI bin directory")?;

        debug!("CNI directories ensured: {:?}, {:?}", 
            self.config.cni_config_dir, self.config.cni_bin_dir);
        Ok(())
    }

    async fn setup_default_network(&self) -> Result<()> {
        let network_config = self.config.cni_config_dir.join(format!("{}.conflist", self.config.default_network));
        
        if !network_config.exists() {
            let config_content = self.generate_bridge_network_config();
            std::fs::write(&network_config, config_content)
                .context("Failed to write default network config")?;
            info!("Created default network config: {:?}", network_config);
        }

        Ok(())
    }

    fn generate_bridge_network_config(&self) -> String {
        format!(r#"{{
  "cniVersion": "0.4.0",
  "name": "{}",
  "plugins": [
    {{
      "type": "bridge",
      "bridge": "cni0",
      "isGateway": true,
      "ipMasq": true,
      "ipam": {{
        "type": "host-local",
        "subnet": "10.88.0.0/16",
        "routes": [
          {{ "dst": "0.0.0.0/0" }}
        ]{}
      }}
    }},
    {{
      "type": "portmap",
      "capabilities": {{ "portMappings": true }}
    }},
    {{
      "type": "firewall"
    }},
    {{
      "type": "tuning"
    }}
  ]
}}"#,
            self.config.default_network,
            if self.config.enable_ipv6 {
                r#",
        "ipam": {{
          "type": "host-local",
          "subnet": "fd00:88::/64",
          "routes": [
            {{ "dst": "::/0" }}
          ]
        }}"#
            } else {
                ""
            }
        )
    }

    async fn setup_cni(&self) -> Result<()> {
        info!("Configuring CNI backend");
        
        // Ensure CNI plugins are available
        self.check_cni_plugins().await?;
        
        // CNI is configured via config files
        Ok(())
    }

    async fn check_cni_plugins(&self) -> Result<()> {
        let plugins = ["bridge", "host-local", "portmap", "firewall", "tuning", "loopback"];
        
        for plugin in plugins {
            let plugin_path = self.config.cni_bin_dir.join(plugin);
            if !plugin_path.exists() {
                warn!("CNI plugin not found: {:?}", plugin_path);
            } else {
                debug!("CNI plugin found: {:?}", plugin_path);
            }
        }
        
        Ok(())
    }

    async fn setup_netavark(&self) -> Result<()> {
        info!("Configuring Netavark backend");
        
        // Netavark configuration would go here
        // It uses its own config file typically at /etc/netavark.toml
        
        Ok(())
    }

    async fn setup_pasta(&self) -> Result<()> {
        info!("Configuring Pasta backend");
        
        // Pasta (Podman's rootless networking) configuration
        // Typically auto-configured by Podman
        
        Ok(())
    }

    async fn setup_slirp4netns(&self) -> Result<()> {
        info!("Configuring slirp4netns backend");
        
        // slirp4netns is typically used automatically by Podman/Buildah
        // when running rootless
        
        Ok(())
    }

    /// Create network namespace for a container
    pub fn create_network_namespace(&self, container_id: &str) -> Result<String> {
        let netns_name = format!("netns-{}", container_id);
        let netns_path = format!("/var/run/netns/{}", netns_name);
        
        // Create network namespace using ip netns
        std::process::Command::new("ip")
            .args(["netns", "add", &netns_name])
            .status()
            .context("Failed to create network namespace")?;
        
        debug!("Created network namespace: {}", netns_name);
        Ok(netns_path)
    }

    /// Remove network namespace
    pub fn remove_network_namespace(&self, container_id: &str) -> Result<()> {
        let netns_name = format!("netns-{}", container_id);
        
        std::process::Command::new("ip")
            .args(["netns", "del", &netns_name])
            .status()
            .context("Failed to remove network namespace")?;
        
        debug!("Removed network namespace: {}", netns_name);
        Ok(())
    }

    /// Setup container network using CNI
    pub fn setup_container_network(
        &self,
        container_id: &str,
        netns_path: &str,
    ) -> Result<NetworkInfo> {
        // This would typically call the CNI plugin
        // For now, return a mock network info
        info!("Setting up container network for {}", container_id);
        
        Ok(NetworkInfo {
            interface: "eth0".to_string(),
            ipv4: "10.88.0.2/16".to_string(),
            ipv6: if self.config.enable_ipv6 {
                Some("fd00:88::2/64".to_string())
            } else {
                None
            },
            gateway: "10.88.0.1".to_string(),
            dns: vec!["1.1.1.1".to_string(), "8.8.8.8".to_string()],
        })
    }

    /// Teardown container network
    pub fn teardown_container_network(&self, container_id: &str) -> Result<()> {
        info!("Tearing down container network for {}", container_id);
        // Would call CNI DEL
        Ok(())
    }
}

/// Network information for a container
#[derive(Debug, Clone)]
pub struct NetworkInfo {
    pub interface: String,
    pub ipv4: String,
    pub ipv6: Option<String>,
    pub gateway: String,
    pub dns: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_network_config() {
        let config = NetworkConfig {
            backend: NetworkBackend::Cni,
            cni_config_dir: "/etc/cni/net.d".into(),
            cni_bin_dir: "/opt/cni/bin".into(),
            enable_ipv6: true,
            default_network: "podman".to_string(),
        };

        assert_eq!(config.backend, NetworkBackend::Cni);
        assert!(config.enable_ipv6);
    }
}