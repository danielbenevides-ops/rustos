//! Musl-only distroless image specification

use crate::oci_builder::{ImageSpec, ConfigSpec, LayerSpec, RunitServiceSpec, RestartPolicy};
use std::collections::HashMap;

/// Create musl-only distroless image spec
pub fn create_musl_spec(name: &str, version: &str) -> ImageSpec {
    ImageSpec {
        name: name.to_string(),
        version: version.to_string(),
        base: None,
        packages: vec![
            "musl".to_string(),
            "ca-certificates".to_string(),
            "tzdata".to_string(),
        ],
        runit_services: None,
        layers: vec![
            LayerSpec {
                name: "musl".to_string(),
                paths: vec![
                    "/lib".to_string(),
                    "/usr/lib".to_string(),
                    "/etc/ssl".to_string(),
                    "/usr/share/zoneinfo".to_string(),
                ],
                exclude: vec![],
            },
        ],
        config: ConfigSpec {
            entrypoint: None,
            cmd: Some(vec!["/bin/sh".to_string()]),
            env: {
                let mut env = HashMap::new();
                env.insert("PATH".to_string(), "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin".to_string());
                env.insert("TERM".to_string(), "xterm".to_string());
                env.insert("SSL_CERT_FILE".to_string(), "/etc/ssl/certs/ca-certificates.crt".to_string());
                env
            },
            working_dir: Some("/".to_string()),
            user: None,
            exposed_ports: vec![],
            volumes: vec![],
            labels: {
                let mut labels = HashMap::new();
                labels.insert("org.opencontainers.image.title".to_string(), "RUSTOS Musl".to_string());
                labels.insert("org.opencontainers.image.description".to_string(), "Minimal musl libc image for static binaries".to_string());
                labels.insert("org.rust.variant".to_string(), "musl".to_string());
                labels
            },
        },
        annotations: HashMap::new(),
    }
}

/// Create musl + static binary spec
pub fn create_musl_binary_spec(name: &str, version: &str, binary_name: &str) -> ImageSpec {
    let mut spec = create_musl_spec(name, version);
    spec.config.entrypoint = Some(vec![format!("/usr/local/bin/{}", binary_name)]);
    spec.config.cmd = None;
    spec.config.labels.insert("org.rust.binary".to_string(), binary_name.to_string());
    spec
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_musl_spec() {
        let spec = create_musl_spec("test/musl", "1.0");
        assert_eq!(spec.name, "test/musl");
        assert!(spec.packages.contains(&"musl".to_string()));
        assert!(!spec.packages.contains(&"busybox".to_string()));
        assert_eq!(spec.config.cmd, Some(vec!["/bin/sh".to_string()]));
    }
}