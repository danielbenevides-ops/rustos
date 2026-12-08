//! Busybox distroless image specification

use crate::oci_builder::{ImageSpec, ConfigSpec, LayerSpec, RunitServiceSpec, RestartPolicy};
use std::collections::HashMap;

/// Create busybox distroless image spec
pub fn create_busybox_spec(name: &str, version: &str) -> ImageSpec {
    ImageSpec {
        name: name.to_string(),
        version: version.to_string(),
        base: None,
        packages: vec![
            "busybox".to_string(),
            "musl".to_string(),
            "ca-certificates".to_string(),
        ],
        runit_services: None,
        layers: vec![
            LayerSpec {
                name: "busybox".to_string(),
                paths: vec![
                    "/bin".to_string(),
                    "/sbin".to_string(),
                    "/usr/bin".to_string(),
                    "/usr/sbin".to_string(),
                    "/lib".to_string(),
                    "/usr/lib".to_string(),
                    "/etc/ssl".to_string(),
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
                labels.insert("org.opencontainers.image.title".to_string(), "RUSTOS Busybox".to_string());
                labels.insert("org.opencontainers.image.description".to_string(), "Busybox with musl libc".to_string());
                labels.insert("org.rust.variant".to_string(), "busybox".to_string());
                labels
            },
        },
        annotations: HashMap::new(),
    }
}

/// Create busybox with custom applets
pub fn create_busybox_custom_spec(name: &str, version: &str, applets: Vec<String>) -> ImageSpec {
    let mut spec = create_busybox_spec(name, version);
    spec.config.labels.insert("org.rust.busybox.applets".to_string(), applets.join(","));
    spec
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_busybox_spec() {
        let spec = create_busybox_spec("test/busybox", "1.0");
        assert_eq!(spec.name, "test/busybox");
        assert!(spec.packages.contains(&"busybox".to_string()));
        assert!(spec.packages.contains(&"musl".to_string()));
        assert_eq!(spec.config.cmd, Some(vec!["/bin/sh".to_string()]));
    }
}