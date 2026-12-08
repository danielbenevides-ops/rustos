//! Static binary distroless image specification

use std::path::PathBuf;
use crate::oci_builder::{ImageSpec, ConfigSpec, LayerSpec};
use std::collections::HashMap;

/// Create static binary image spec (from scratch + single binary)
pub fn create_static_binary_spec(
    name: &str,
    version: &str,
    binary_path: &PathBuf,
    entrypoint: Vec<String>,
) -> ImageSpec {
    let binary_name = binary_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("app");

    ImageSpec {
        name: name.to_string(),
        version: version.to_string(),
        base: Some("rustos/scratch:latest".to_string()),
        packages: vec![],
        runit_services: None,
        layers: vec![
            LayerSpec {
                name: "application".to_string(),
                paths: vec![format!("/usr/local/bin/{}", binary_name)],
                exclude: vec![],
            },
        ],
        config: ConfigSpec {
            entrypoint: Some(entrypoint),
            cmd: None,
            env: {
                let mut env = HashMap::new();
                env.insert("PATH".to_string(), "/usr/local/bin:/usr/bin:/bin".to_string());
                env
            },
            working_dir: Some("/".to_string()),
            user: Some("nobody".to_string()),
            exposed_ports: vec![],
            volumes: vec![],
            labels: {
                let mut labels = HashMap::new();
                labels.insert("org.opencontainers.image.title".to_string(), format!("RUSTOS Static: {}", binary_name));
                labels.insert("org.opencontainers.image.description".to_string(), format!("Static binary: {}", binary_name));
                labels.insert("org.rust.variant".to_string(), "static-binary".to_string());
                labels.insert("org.rust.binary".to_string(), binary_name.to_string());
                labels
            },
        },
        annotations: HashMap::new(),
    }
}

/// Create static binary with config
pub fn create_static_binary_with_config(
    name: &str,
    version: &str,
    binary_path: &PathBuf,
    entrypoint: Vec<String>,
    env: HashMap<String, String>,
    exposed_ports: Vec<String>,
    user: Option<String>,
) -> ImageSpec {
    let mut spec = create_static_binary_spec(name, version, binary_path, entrypoint);
    spec.config.env.extend(env);
    spec.config.exposed_ports = exposed_ports;
    if let Some(u) = user {
        spec.config.user = Some(u);
    }
    spec
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_static_binary_spec() {
        let spec = create_static_binary_spec(
            "test/app",
            "1.0",
            &PathBuf::from("/build/myapp"),
            vec!["/usr/local/bin/myapp".to_string()],
        );
        assert_eq!(spec.name, "test/app");
        assert_eq!(spec.base, Some("rustos/scratch:latest".to_string()));
        assert_eq!(spec.config.user, Some("nobody".to_string()));
    }
}