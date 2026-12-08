//! OCI image configuration

use std::path::Path;
use anyhow::Result;
use oci_spec::image::{ImageConfiguration, ImageOS, ImageArch, Platform};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tokio::fs;

/// Config specification from user
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ConfigSpec {
    pub entrypoint: Option<Vec<String>>,
    pub cmd: Option<Vec<String>>,
    pub env: HashMap<String, String>,
    pub working_dir: Option<String>,
    pub user: Option<String>,
    pub exposed_ports: Vec<String>,
    pub volumes: Vec<String>,
    pub labels: HashMap<String, String>,
}

/// Create OCI image configuration
pub async fn create_config(spec: &crate::ImageSpec, rootfs: &Path) -> Result<ImageConfiguration> {
    let mut config = ImageConfiguration::default();

    // Set architecture and OS
    config.architecture = Some(ImageArch::Amd64);
    config.os = Some(ImageOS::Linux);

    // Set entrypoint
    if let Some(entrypoint) = &spec.config.entrypoint {
        config.entrypoint = Some(entrypoint.clone());
    }

    // Set default command
    if let Some(cmd) = &spec.config.cmd {
        config.cmd = Some(cmd.clone());
    } else if spec.config.entrypoint.is_none() {
        // Default to runit init
        config.cmd = Some(vec!["/sbin/runit-init".to_string()]);
    }

    // Set environment variables
    let mut env = vec![
        "PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin".to_string(),
        "TERM=xterm".to_string(),
    ];
    
    for (k, v) in &spec.config.env {
        env.push(format!("{}={}", k, v));
    }
    config.env = Some(env);

    // Set working directory
    if let Some(wd) = &spec.config.working_dir {
        config.working_dir = Some(wd.clone());
    } else {
        config.working_dir = Some("/".to_string());
    }

    // Set user
    if let Some(user) = &spec.config.user {
        config.user = Some(user.clone());
    }

    // Set exposed ports
    if !spec.config.exposed_ports.is_empty() {
        let mut ports = oci_spec::image::ExposedPorts::new();
        for port in &spec.config.exposed_ports {
            if let Ok(parsed) = port.parse::<oci_spec::image::Port>() {
                ports.insert(parsed);
            }
        }
        config.exposed_ports = Some(ports);
    }

    // Set volumes
    if !spec.config.volumes.is_empty() {
        let mut vols = HashMap::new();
        for vol in &spec.config.volumes {
            vols.insert(vol.clone(), serde_json::Value::Object(serde_json::Map::new()));
        }
        config.volumes = Some(vols);
    }

    // Set labels
    let mut labels = HashMap::new();
    labels.insert("org.opencontainers.image.title".to_string(), spec.name.clone());
    labels.insert("org.opencontainers.image.version".to_string(), spec.version.clone());
    labels.insert("org.opencontainers.image.created".to_string(), chrono::Utc::now().to_rfc3339());
    labels.insert("org.rust.os".to_string(), "rustos".to_string());
    labels.insert("org.rust.init".to_string(), "runit".to_string());
    
    for (k, v) in &spec.config.labels {
        labels.insert(k.clone(), v.clone());
    }
    config.labels = Some(labels);

    // Save config to rootfs for reference
    let config_path = rootfs.join(".oci-config.json");
    let config_json = serde_json::to_vec_pretty(&config)?;
    fs::write(&config_path, config_json).await?;

    Ok(config)
}

/// Create platform specification
pub fn create_platform() -> Platform {
    Platform {
        architecture: ImageArch::Amd64,
        os: ImageOS::Linux,
        os_version: None,
        os_features: None,
        variant: None,
        features: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_create_config() {
        let spec = crate::ImageSpec {
            name: "test".to_string(),
            version: "1.0".to_string(),
            base: None,
            packages: vec![],
            runit_services: None,
            layers: vec![],
            config: ConfigSpec {
                entrypoint: None,
                cmd: None,
                env: HashMap::new(),
                working_dir: None,
                user: None,
                exposed_ports: vec![],
                volumes: vec![],
                labels: HashMap::new(),
            },
            annotations: HashMap::new(),
        };

        let temp = tempfile::tempdir().unwrap();
        let config = create_config(&spec, temp.path()).await.unwrap();
        assert_eq!(config.os, Some(ImageOS::Linux));
        assert_eq!(config.architecture, Some(ImageArch::Amd64));
    }
}