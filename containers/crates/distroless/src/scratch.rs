//! Scratch (empty) distroless image specification

use crate::oci_builder::{ImageSpec, ConfigSpec, LayerSpec};
use std::collections::HashMap;

/// Create scratch (empty) image spec
pub fn create_scratch_spec(name: &str, version: &str) -> ImageSpec {
    ImageSpec {
        name: name.to_string(),
        version: version.to_string(),
        base: None,
        packages: vec![],
        runit_services: None,
        layers: vec![],
        config: ConfigSpec {
            entrypoint: None,
            cmd: None,
            env: {
                let mut env = HashMap::new();
                env.insert("PATH".to_string(), "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin".to_string());
                env
            },
            working_dir: Some("/".to_string()),
            user: None,
            exposed_ports: vec![],
            volumes: vec![],
            labels: {
                let mut labels = HashMap::new();
                labels.insert("org.opencontainers.image.title".to_string(), "RUSTOS Scratch".to_string());
                labels.insert("org.opencontainers.image.description".to_string(), "Empty base image".to_string());
                labels.insert("org.rust.variant".to_string(), "scratch".to_string());
                labels
            },
        },
        annotations: HashMap::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scratch_spec() {
        let spec = create_scratch_spec("test/scratch", "1.0");
        assert_eq!(spec.name, "test/scratch");
        assert!(spec.packages.is_empty());
        assert!(spec.layers.is_empty());
        assert_eq!(spec.config.entrypoint, None);
        assert_eq!(spec.config.cmd, None);
    }
}