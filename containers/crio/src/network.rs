//! CRI-O Network Manager

use std::path::PathBuf;
use anyhow::{Result, Context};
use tracing::{info, warn, debug};

/// Network manager for CRI-O
pub struct NetworkManager {
    config: crate::config::NetworkConfig,
    cni_config: crate::rootless::network::NetworkConfig,
}

impl NetworkManager {
    pub fn new(config: &crate::config::NetworkConfig) -> Result<Self> {
        // Convert CRI-O network config to rootless network config
        let cni_config = crate::rootless::network::NetworkConfig {
            backend: crate::rootless::network::NetworkBackend::Cni,
            cni_config_dir: PathBuf::from(&config.config_dir),
            cni_bin_dir: PathBuf::from(config.plugin_dirs.first().unwrap_or(&"/opt/cni/bin".to_string())),
            enable_ipv6: true,
            default_network: config.default_network.clone(),
        };

        Ok(Self {
            config: config.clone(),
            cni_config,
        })
    }

    /// Setup network
    pub async fn setup(&self) -> Result<()> {
        info!("Setting up CRI-O network");

        // Ensure CNI directories exist
        std::fs::create_dir_all(&self.cni_config.cni_config_dir)
            .context("Failed to create CNI config directory")?;
        std::fs::create_dir_all(&self.cni_config.cni_bin_dir)
            .context("Failed to create CNI bin directory")?;

        // Create default network config if not exists
        self.create_default_network_config()?;

        info!("CRI-O network configured");
        Ok(())
    }

    fn create_default_network_config(&self) -> Result<()> {
        let network_config = self.cni_config.cni_config_dir.join(format!("{}.conflist", self.config.default_network));
        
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
        ]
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
}}"#, self.config.default_network)
    }

    /// Create network namespace
    pub fn create_network_namespace(&self, sandbox_id: &str) -> Result<String> {
        let netns_name = format!("crio-{}", sandbox_id);
        let netns_path = format!("/var/run/netns/{}", netns_name);
        
        // Create network namespace
        std::process::Command::new("ip")
            .args(["netns", "add", &netns_name])
            .status()
            .context("Failed to create network namespace")?;
        
        debug!("Created network namespace: {}", netns_name);
        Ok(netns_path)
    }

    /// Remove network namespace
    pub fn remove_network_namespace(&self, sandbox_id: &str) -> Result<()> {
        let netns_name = format!("crio-{}", sandbox_id);
        
        std::process::Command::new("ip")
            .args(["netns", "del", &netns_name])
            .status()
            .context("Failed to remove network namespace")?;
        
        debug!("Removed network namespace: {}", netns_name);
        Ok(())
    }

    /// Setup pod network
    pub fn setup_pod_network(&self, sandbox_id: &str, netns_path: &str) -> Result<crate::rootless::network::NetworkInfo> {
        // Use CNI to setup network
        // This is a simplified version - real implementation would call CNI plugins
        info!("Setting up pod network for sandbox: {}", sandbox_id);
        
        Ok(crate::rootless::network::NetworkInfo {
            interface: "eth0".to_string(),
            ipv4: "10.88.0.2/16".to_string(),
            ipv6: None,
            gateway: "10.88.0.1".to_string(),
            dns: vec!["1.1.1.1".to_string(), "8.8.8.8".to_string()],
        })
    }

    /// Teardown pod network
    pub fn teardown_pod_network(&self, sandbox_id: &str) -> Result<()> {
        info!("Tearing down pod network for sandbox: {}", sandbox_id);
        // Would call CNI DEL
        Ok(())
    }

    /// Get CNI configuration
    pub fn get_cni_config(&self) -> &crate::rootless::network::NetworkConfig {
        &self.cni_config
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_network_manager() {
        let config = crate::config::NetworkConfig::default();
        let manager = NetworkManager::new(&config).unwrap();
        
        assert_eq!(manager.cni_config.default_network, "podman");
    }
}